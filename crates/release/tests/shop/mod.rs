//! Releases on a server of our own, signed with throwaway keys.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aim_release::builds::{self, Build};
use aim_release::commit::Head;
use aim_release::desk::{Desk, Plan, To};
use aim_release::installer::{self, Files};
use aim_release::outside::{Keep, Outside};
use aim_release::parcel::{self, Parcel};
use aim_release::publish::{self, Found, Publisher};
use aim_release::record::{Record, Signed};
use aim_release::{keys, seal};
use aim_update::channel::{self, Channel, Notes};
use aim_update::live::Live;
use aim_update::testing::{Folder, Reader, Server, Signer};
use aim_update::trust::{PublicKey, Trust};
use lzma_rust2::{LzmaOptions, LzmaWriter};

pub const COMMIT: &str = "abcdef1";
pub const DATE: &str = "2026-12-25";
pub const CHANNEL: &str = "/test/channel.json";
/// What is in every file beside a program.
pub const BESIDE: &[u8] = b"whose work it is";

/// Puts files on the server in this program.
pub struct Bucket {
    pub server: Server,
    done: RefCell<Vec<String>>,
    /// The upload after so many fails.
    pub left: Cell<u32>,
}

impl Outside for Bucket {
    fn put(&self, file: &Path, path: &str, keep: Keep) -> Result<(), String> {
        let left = self.left.get().checked_sub(1).ok_or("the line broke")?;
        self.left.set(left);
        assert_eq!(keep == Keep::Not, path == "channel.json");
        self.server.shelf().files.insert(format!("/test/{path}"), std::fs::read(file).unwrap());
        self.done.borrow_mut().push(path.rsplit('/').next().unwrap().into());
        Ok(())
    }
}

/// Signs as the tool does, with a key of a test's.
struct Hand<'a>(&'a Signer);

impl keys::Key for Hand<'_> {
    fn public(&self) -> PublicKey {
        self.0.key()
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], String> {
        Ok(self.0.sign(bytes))
    }
}

/// The release key is one as the owner's Mac makes it, and the spare lies in a file.
pub struct Shop {
    pub bucket: Bucket,
    pub folder: Folder,
    pub release: Signer,
    pub spare: Signer,
    pub live: Live,
}

impl Shop {
    pub fn new(name: &str) -> Shop {
        let bucket = Bucket { server: Server::start(), done: RefCell::default(), left: Cell::new(100) };
        let (release, spare) = (Signer::chip(), Signer::new(2));
        let live = Live::new(release.trust_with(&spare, &bucket.server.origin), "0.0.1".parse().unwrap());
        Shop { bucket, folder: Folder::new(&format!("shop-{name}")), release, spare, live }
    }

    pub fn trust(&self) -> &Trust {
        self.live.trust()
    }

    pub fn record(&self) -> Record {
        Record::open(&self.folder.0.join("record.json")).unwrap()
    }

    /// What is on the server now, word for word.
    pub fn shown(&self) -> Vec<u8> {
        self.bucket.server.shelf().files[CHANNEL].clone()
    }

    pub fn show(&self, channel: Vec<u8>) {
        self.bucket.server.shelf().files.insert(CHANNEL.into(), channel);
    }

    pub fn out(&self) -> Channel {
        channel::open(&self.shown(), self.trust()).unwrap()
    }

    /// The files of a version, with this in the programs of its packages.
    pub fn build(&self, version: &str, says: &str) -> Vec<Build> {
        let folder = self.folder.0.join(version);
        if !folder.exists() {
            pack(&folder, version, says);
        }
        self.find(version).unwrap()
    }

    pub fn find(&self, version: &str) -> Result<Vec<Build>, String> {
        builds::find(&self.folder.0.join(version), version, COMMIT, &["a program"], image)
    }

    /// As `aim-release sign` does it: a plan, a signature, a line in the record, the files.
    pub fn sign(
        &self,
        key: &Signer,
        mend: bool,
        plan: impl FnOnce(&Desk) -> Result<Plan, String>,
    ) -> Result<String, String> {
        let mut record = self.record();
        let plan = plan(&Desk { live: &self.live, record: &record, key: key.key(), mend })?;
        let unsigned = seal::unsigned(&plan.after, &key.key())?;
        let (bytes, _) = seal::seal(&unsigned, &Hand(key), self.trust())?;
        record.add(Signed::new(&bytes)?)?;
        parcel::pack(&self.parcel(), &plan, &bytes, true)?;
        Ok(plan.to_string())
    }

    pub fn parcel(&self) -> PathBuf {
        self.folder.0.join("parcel")
    }

    pub fn publish(&self) -> Result<(), String> {
        let parcel = Parcel::open(&self.parcel(), self.trust())?;
        let publisher = Publisher { live: &self.live, outside: &self.bucket, nap: Duration::ZERO };
        publisher.publish(&parcel, &mut self.record(), &mut |_| {})
    }

    pub fn sign_release(&self, key: &Signer, mend: bool, version: &str) -> Result<String, String> {
        let builds = self.build(version, COMMIT);
        self.sign(key, mend, |desk| desk.release(&head(version), builds, To { share: 10, needed: false }, DATE.into()))
    }

    pub fn release(&self, version: &str) -> Result<(), String> {
        self.sign_release(&self.release, false, version)?;
        self.publish()
    }

    pub fn change(&self, plan: impl FnOnce(&Desk) -> Result<Plan, String>) -> Result<String, String> {
        let said = self.sign(&self.release, false, plan)?;
        self.publish().map(|()| said)
    }

    pub fn check(&self) -> Found {
        publish::check(&self.live, &self.record())
    }

    /// The app of a player who has this version.
    pub fn player(&self, name: &str, version: &str) -> Reader {
        Reader::new(name, self.trust().clone(), version, "windows-x64")
    }

    pub fn done(&self) -> Vec<String> {
        self.bucket.done.take()
    }
}

pub fn head(version: &str) -> Head {
    let notes = Notes { en: vec!["Weapons".into()], ja: Vec::new() };
    Head { commit: COMMIT.into(), version: version.into(), notes }
}

pub fn name(version: &str, system: &str, end: &str) -> String {
    format!("Instagib-Arena-{version}-{COMMIT}-{system}.{end}")
}

/// As the pack scripts name them.
pub fn pack(folder: &Path, version: &str, says: &str) {
    pack_all(folder, version, COMMIT, says);
}

/// The same for a commit that is none of a test's making.
pub fn pack_all(folder: &Path, version: &str, commit: &str, says: &str) {
    let name = |system: &str, end: &str| format!("Instagib-Arena-{version}-{commit}-{system}.{end}");
    let app = |inside: &str| {
        let place: PathBuf = folder.join("made").join(inside);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(&place, format!("a program {says} of {version}")).unwrap();
    };
    app("Instagib Arena/Instagib Arena.exe");
    app("Instagib Arena.app/Contents/MacOS/Instagib Arena");
    app("Instagib/instagib-arena");
    let beside = |folder_of: &str, names: &[&str]| {
        for name in names {
            let place = folder.join("made").join(folder_of).join(name);
            std::fs::create_dir_all(place.parent().unwrap()).unwrap();
            std::fs::write(place, BESIDE).unwrap();
        }
    };
    let [windows, mac, linux] = builds::SYSTEMS.map(|(.., names)| names);
    beside("Instagib Arena", windows);
    beside("Instagib Arena.app", mac);
    beside("Instagib", linux);
    let run = |program: &str, args: &[&str]| {
        let done = std::process::Command::new(program).args(args).current_dir(folder.join("made")).output().unwrap();
        assert!(done.status.success(), "{program}: {}", String::from_utf8_lossy(&done.stderr));
    };
    run("zip", &["-qr", &format!("../{}", name("windows-x64", "zip")), "Instagib Arena"]);
    run("zip", &["-qr", &format!("../{}", name("macos-arm64", "zip")), "Instagib Arena.app"]);
    let tar = format!("../{}", name("linux-x64", "tar.gz"));
    run("env", &["COPYFILE_DISABLE=1", "tar", "cz", "--no-xattrs", "-f", &tar, "Instagib"]);
    let program = format!("a program {says} of {version}");
    std::fs::write(folder.join(name("windows-x64-setup", "exe")), setup(&[BESIDE, program.as_bytes()])).unwrap();
    std::fs::write(folder.join(name("macos-arm64-image", "dmg")), program).unwrap();
}

/// A setup program as NSIS makes it, with these pieces in it.
pub fn setup(pieces: &[&[u8]]) -> Vec<u8> {
    let mut packer = LzmaWriter::new_no_header(Vec::new(), &LzmaOptions::with_preset(0), true).unwrap();
    for piece in pieces {
        packer.write_all(&(piece.len() as u32).to_le_bytes()).unwrap();
        packer.write_all(piece).unwrap();
    }
    let props = packer.props();
    let mut all = b"MZ".to_vec();
    all.resize(1024 + 4, 0);
    all.extend(b"\xef\xbe\xad\xdeNullsoftInst");
    all.extend([0; 8]);
    all.push(props);
    all.extend(LzmaOptions::with_preset(0).dict_size.to_le_bytes());
    all.extend(packer.finish().unwrap());
    all
}

/// Our images are the program, and the rest goes without saying: a real one can be made and opened on a Mac only.
pub fn image(file: &Path) -> Result<Files, String> {
    let (_, _, program, beside) = builds::SYSTEMS[1];
    let others = beside.iter().map(|name| (name.to_string(), installer::mark(BESIDE)));
    Ok(others.chain([(program.into(), installer::mark(&std::fs::read(file).unwrap()))]).collect())
}
