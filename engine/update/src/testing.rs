//! Keys, a server and copies of the app for tests. None of it is in the app.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signer as _, SigningKey};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
use sha2::{Digest, Sha256};

use crate::channel::{self, Envelope, Notes, SCHEMA, Written, WrittenPackage};
use crate::home::Home;
pub use crate::home::PROGRAM;
use crate::journal::{Build, Journal, State};
use crate::known::Seal;
use crate::memory::Memory;
use crate::offer::{self, Me, Verdict};
use crate::trust::{PublicKey, Trust};
use crate::{App, SYSTEM, hex};

pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Folder {
        let path = std::env::temp_dir().join(format!("aim-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn names(&self) -> Vec<String> {
        let all = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap());
        let mut all: Vec<String> = all.collect();
        all.sort();
        all
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Windows keeps the one a program stood in for a moment after that has ended.
        let _ = crate::disk::patiently(|| std::fs::remove_dir_all(&self.0));
    }
}

/// What a player would have after unpacking a package called `name` here: the program's place.
pub fn install(folder: &Path, name: &str, program: &[u8]) -> PathBuf {
    let name = if cfg!(target_os = "macos") { format!("{name}.app") } else { name.into() };
    let (place, beside) = (
        folder.join(&name).join(PROGRAM),
        if cfg!(target_os = "macos") { "Contents/Info.plist" } else { "Licences.txt" },
    );
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(folder.join(&name).join(beside), "x").unwrap();
    std::fs::write(&place, program).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&place, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    place
}

/// Where the updater keeps what is for this copy of the app alone.
pub fn own_folder(program: &Path, updates: &Path) -> PathBuf {
    Home::of(program, updates).unwrap().own().into()
}

/// A journal as we would have written it, from a version that lies in this folder to one that does not run.
/// `more`: what else it says.
pub fn failed(staging: &Path, from: [&str; 2], to: [&str; 2], before: &Path, more: serde_json::Value) {
    std::fs::create_dir_all(staging).unwrap();
    crate::disk::private_folder(staging).unwrap();
    let [from, to] = [from, to].map(|[version, build]| Build::new(version.parse().unwrap(), build));
    let (seal, more) = (Seal::of(before).unwrap(), more.as_object().unwrap().clone());
    let (files, added) = Default::default();
    let journal =
        Journal { from, to, seal, files, added, state: State::Failed, starts: 0, shown: false, undos: 0, more };
    journal.write(staging).unwrap();
    assert!(journal.note(staging));
}

/// A package for this system with these files.
pub fn package(files: &[(&str, &[u8])]) -> Vec<u8> {
    let top = if cfg!(target_os = "macos") { "Instagib Arena.app" } else { "Instagib Arena" };
    let mut to = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let beside = if cfg!(target_os = "macos") { "Contents/Info.plist" } else { "Licences.txt" };
    for (name, bytes) in files.iter().copied().chain([(beside, &b"y"[..])]) {
        let mode = if name == PROGRAM { 0o755 } else { 0o644 };
        let how = zip::write::SimpleFileOptions::default().unix_permissions(mode);
        to.start_file(format!("{top}/{name}"), how).unwrap();
        to.write_all(bytes).unwrap();
    }
    to.finish().unwrap().into_inner()
}

/// An app of this version whose player's folder this is.
pub fn app(player: &Path, version: &str) -> App {
    let trust = Signer::new(1).trust("http://none");
    let documents = &["settings.json", "choices.json", "history.json"];
    let (version, build) = (version.parse().unwrap(), "abcdef0".into());
    App { version, build, system: "linux-x64", trust, player: player.into(), documents }
}

/// A key of either kind.
pub enum Signer {
    Seed(SigningKey),
    /// As the chip of a Mac makes one, only that this one lies in the memory of a test.
    Chip(EcdsaKeyPair),
}

impl Signer {
    /// Always the same one for a seed.
    pub fn new(seed: u8) -> Signer {
        Signer::Seed(SigningKey::from_bytes(&[seed; 32]))
    }

    pub fn chip() -> Signer {
        let (how, chance) = (&ECDSA_P256_SHA256_FIXED_SIGNING, SystemRandom::new());
        let pair = EcdsaKeyPair::generate_pkcs8(how, &chance).unwrap();
        Signer::Chip(EcdsaKeyPair::from_pkcs8(how, pair.as_ref(), &chance).unwrap())
    }

    pub fn key(&self) -> PublicKey {
        match self {
            Signer::Seed(key) => PublicKey::Ed25519(key.verifying_key()),
            Signer::Chip(key) => PublicKey::P256(key.public_key().as_ref().try_into().unwrap()),
        }
    }

    pub fn public(&self) -> String {
        self.key().to_string()
    }

    /// One the key verifies: of the two that fit, the chip gives out either.
    pub fn sign(&self, bytes: &[u8]) -> [u8; 64] {
        match self {
            Signer::Seed(key) => key.sign(bytes).to_bytes(),
            Signer::Chip(_) => loop {
                let signature = self.sign_as_it_comes(bytes);
                if self.key().verifies(bytes, &signature) {
                    return signature;
                }
            },
        }
    }

    pub fn sign_as_it_comes(&self, bytes: &[u8]) -> [u8; 64] {
        match self {
            Signer::Seed(_) => self.sign(bytes),
            Signer::Chip(key) => key.sign(&SystemRandom::new(), bytes).unwrap().as_ref().try_into().unwrap(),
        }
    }

    pub fn trust(&self, origin: &str) -> Trust {
        Trust::of(vec![self.key()], origin)
    }

    /// Of an app that carries this key and, as its spare, the other one.
    pub fn trust_with(&self, spare: &Signer, origin: &str) -> Trust {
        Trust::of(vec![self.key(), spare.key()], origin)
    }

    pub fn seal(&self, written: &Written) -> Vec<u8> {
        self.seal_bytes(&serde_json::to_vec(written).unwrap())
    }

    pub fn seal_bytes(&self, payload: &[u8]) -> Vec<u8> {
        let envelope = Envelope {
            key_id: self.key().id(),
            signature: STANDARD.encode(self.sign(&channel::signed(payload))),
            payload: STANDARD.encode(payload),
        };
        serde_json::to_vec(&envelope).unwrap()
    }
}

/// What an app that remembers makes of the channels it is handed.
pub struct Reader {
    _folder: Folder,
    memory: Memory,
    trust: Trust,
    me: Me,
}

impl Reader {
    pub fn new(name: &str, trust: Trust, version: &str, system: &'static str) -> Reader {
        let folder = Folder::new(&format!("reader-{name}"));
        let memory = Memory::open(&folder.0).unwrap();
        let me = Me { version: version.parse().unwrap(), system, id: memory.id().into() };
        Reader { _folder: folder, memory, trust, me }
    }

    /// The version and the build it goes for, if any.
    pub fn read(&mut self, channel: &[u8]) -> Result<Option<(String, String)>, String> {
        let channel = self.memory.take(channel, &self.trust).map_err(|why| why.to_string())?;
        Ok(match offer::judge(&channel, &self.me, false, true) {
            Verdict::Get(package) => Some((channel.version.to_string(), package.build)),
            _ => None,
        })
    }
}

/// A channel for everybody, with the same package for two systems.
pub fn written(serial: u64, version: &str, package: &[u8]) -> Written {
    let packages = ["linux-x64", SYSTEM].map(|system| WrittenPackage {
        system: system.into(),
        path: format!("{version}-abcdef1/Instagib-Arena.zip"),
        size: package.len() as u64,
        sha256: hex::write(&Sha256::digest(package)),
        build: "abcdef1".into(),
    });
    let packages = packages[usize::from(SYSTEM == "linux-x64")..].to_vec();
    let notes = Notes { en: vec!["Faster".into()], ja: vec!["速い".into()] };
    let (channel, version, date) = ("test".into(), version.into(), "2026-12-25".into());
    Written {
        schema: SCHEMA,
        channel,
        serial,
        version,
        date,
        notes,
        share: 100,
        paused: false,
        least: String::new(),
        keys: Vec::new(),
        packages,
    }
}

/// What the server does instead of its work.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Prank {
    #[default]
    None,
    /// Hangs up after so many bytes of the body.
    Cut(usize),
    Status(u16),
    Redirect(String),
    /// The whole file, whatever piece was asked for.
    Whole,
    /// Says it is this piece.
    Says(String),
    /// Every byte is another one.
    Spoilt,
    /// The first so many answers have this status.
    Down(u16, u32),
    /// Waits before each block of the body.
    Slow(Duration),
    /// Waits before the answer, also for a file that is asked for whole.
    Late(Duration),
}

#[derive(Default)]
pub struct Shelf {
    pub files: HashMap<String, Vec<u8>>,
    /// Where else it looks, for a program that puts files there.
    pub folder: Option<PathBuf>,
    pub prank: Prank,
    /// Each request: its path and the piece it asked for.
    pub asked: Vec<(String, String)>,
    pub sent: usize,
}

#[derive(Clone)]
pub struct Server {
    pub origin: String,
    shelf: Arc<Mutex<Shelf>>,
}

impl Server {
    pub fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let shelf = Arc::new(Mutex::new(Shelf::default()));
        let server = Server { origin, shelf };
        let theirs = server.clone();
        std::thread::spawn(move || {
            for line in listener.incoming().flatten() {
                let server = theirs.clone();
                std::thread::spawn(move || while server.answer(&line).is_some() {});
            }
        });
        server
    }

    pub fn shelf(&self) -> std::sync::MutexGuard<'_, Shelf> {
        self.shelf.lock().unwrap()
    }

    /// The channel, and its package beside it.
    pub fn put(&self, signer: &Signer, written: &Written, package: &[u8]) {
        let mut shelf = self.shelf();
        shelf.files.insert("/test/channel.json".into(), signer.seal(written));
        shelf.files.insert(format!("/test/{}", written.packages[0].path), package.to_vec());
    }

    pub fn prank(&self, prank: Prank) {
        self.shelf().prank = prank;
    }

    /// The bytes sent once the line is still.
    pub fn sent(&self) -> usize {
        let mut last = usize::MAX;
        for _ in 0..50 {
            let sent = self.shelf().sent;
            if sent == last {
                return sent;
            }
            last = sent;
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("it goes on and on");
    }

    /// One request of a line that stays open. `None`: it is over.
    fn answer(&self, line: &TcpStream) -> Option<()> {
        let mut head = BufReader::new(line).lines();
        let path = head.next()?.ok()?.split([' ', '?']).nth(1)?.to_string();
        let mut range = String::new();
        for field in head.map_while(Result::ok).take_while(|l| !l.is_empty()) {
            if let Some(r) = field.to_lowercase().strip_prefix("range: bytes=") {
                range = r.into();
            }
        }
        let (file, prank) = {
            let mut shelf = self.shelf();
            shelf.asked.push((path.clone(), range.clone()));
            if let Prank::Down(status, left) = &mut shelf.prank
                && !range.is_empty()
                && *left > 0
            {
                *left -= 1;
                let status = format!("{status} No");
                drop(shelf);
                return send(line, &status, "", b"");
            }
            let on_disk = || std::fs::read(shelf.folder.as_ref()?.join(path.trim_start_matches('/'))).ok();
            let file = shelf.files.get(&path).cloned().or_else(on_disk);
            (
                file,
                if range.is_empty() && !matches!(shelf.prank, Prank::Late(_)) {
                    Prank::None
                } else {
                    shelf.prank.clone()
                },
            )
        };
        if let Prank::Late(nap) = &prank {
            std::thread::sleep(*nap);
        }
        let Some(file) = file else { return send(line, "404 Not Found", "", b"") };
        let ask = range.split_once('-').map(|(a, b)| (a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap()));
        let Some((from, last)) = ask else { return send(line, "200 OK", "", &file) };
        if from >= file.len() {
            return send(line, "416 Range Not Satisfiable", "", b"");
        }
        let last = last.min(file.len() - 1);
        let mut body = file[from..=last].to_vec();
        let mut says = format!("content-range: bytes {from}-{last}/{}\r\n", file.len());
        match &prank {
            Prank::Status(status) => return send(line, &format!("{status} No"), "", b""),
            Prank::Redirect(to) => return send(line, "302 Found", &format!("location: {to}\r\n"), b""),
            Prank::Whole => return send(line, "200 OK", "", &file),
            Prank::Says(range) => says = format!("content-range: {range}\r\n"),
            Prank::Spoilt => body.iter_mut().for_each(|b| *b ^= 1),
            _ => {}
        }
        let mut out = line;
        let len = body.len();
        write!(out, "HTTP/1.1 206 Partial Content\r\n{says}content-length: {len}\r\n\r\n").ok()?;
        for block in body.chunks(4096) {
            match &prank {
                Prank::Cut(n) if self.shelf().sent + block.len() > *n => return None,
                Prank::Slow(nap) => std::thread::sleep(*nap),
                _ => {}
            }
            out.write_all(block).ok()?;
            self.shelf().sent += block.len();
        }
        Some(())
    }
}

fn send(mut line: &TcpStream, status: &str, fields: &str, body: &[u8]) -> Option<()> {
    write!(line, "HTTP/1.1 {status}\r\n{fields}content-length: {}\r\n\r\n", body.len()).ok()?;
    line.write_all(body).ok()
}

/// Bytes with no pattern a cut or a swap could hide in.
pub fn noise(len: usize) -> Vec<u8> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as u8
    };
    (0..len).map(|_| next()).collect()
}
