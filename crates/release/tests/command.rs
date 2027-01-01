//! The tool itself, as the owner calls it: docs/RELEASES.md, "Lost, or somebody else may have it", from the
//! first release to the key after the next one. Every key here lies in a file, since the chip of a Mac
//! signs for its owner alone. On a Mac, for the tool opens the image of the Mac app.
#![cfg(target_os = "macos")]

mod shop;

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use aim_update::channel::{self, Written};
use aim_update::testing::{Folder, Reader, Server, Signer};
use aim_update::trust::{PublicKey, Trust};

/// The owner's Mac with a checkout, and the computer where the keys are.
struct Owner {
    folder: Folder,
    server: Server,
    keys: Vec<String>,
}

struct Said {
    code: i32,
    text: String,
}

fn run(program: &str, place: &Path, args: &[&str]) -> String {
    let who = ["user.name=Nobody", "user.email=nobody@localhost", "commit.gpgsign=false"];
    let mut command = Command::new(program);
    if program == "git" {
        who.iter().for_each(|word| _ = command.args(["-c", word]));
    }
    let done = command.args(args).current_dir(place).output().unwrap();
    assert!(done.status.success(), "{program} {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    String::from_utf8(done.stdout).unwrap().trim().into()
}

impl Owner {
    /// With so many keys, and a checkout of a version that is on GitHub.
    fn new(name: &str, keys: usize) -> Owner {
        let folder = Folder::new(&format!("command-{name}"));
        let server = Server::start();
        for inside in ["config/.config/instagib-native", "server", "repo/docs/releases"] {
            std::fs::create_dir_all(folder.0.join(inside)).unwrap();
        }
        server.shelf().folder = Some(folder.0.join("server"));
        let mut owner = Owner { folder, server, keys: Vec::new() };
        let upload = owner.at("config/.config/instagib-native/upload");
        let to = owner.at("server");
        let text = "#!/bin/sh\nmkdir -p \"$(dirname \"$TO/$2\")\" && cp \"$1\" \"$TO/$2\"\n";
        std::fs::write(&upload, text.replace("$TO", to.to_str().unwrap())).unwrap();
        for (path, mode) in [(upload.as_path(), 0o700), (upload.parent().unwrap(), 0o700)] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
        }
        for n in 0..keys {
            let said = owner.tool(&[], &["keygen", &owner.key(n)], "");
            owner.keys.push(said.text.lines().next().unwrap().into());
        }
        let repo = owner.at("repo");
        run("git", &owner.folder.0, &["init", "-q", "--bare", "origin.git"]);
        run("git", &repo, &["init", "-q", "-b", "main"]);
        run("git", &repo, &["remote", "add", "origin", "../origin.git"]);
        std::fs::write(repo.join(".gitignore"), "/target\n").unwrap();
        owner
    }

    fn at(&self, inside: &str) -> PathBuf {
        self.folder.0.join(inside)
    }

    fn key(&self, n: usize) -> String {
        self.at(&format!("keys/{n}.pem")).to_str().unwrap().into()
    }

    fn id(&self, n: usize) -> String {
        PublicKey::read(&self.keys[n]).unwrap().id()
    }

    fn trust(&self, keys: &[usize]) -> Trust {
        let keys = keys.iter().map(|n| PublicKey::read(&self.keys[*n]).unwrap());
        Trust::of(keys.collect(), &self.server.origin)
    }

    /// `keys`: what the checkout has in `KEYS`.
    fn start(&self, keys: &[usize], args: &[&str]) -> Child {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aim-release"));
        let keys: String = keys.iter().map(|n| format!(" {}", self.keys[*n])).collect();
        command.args(args).current_dir(self.at("repo")).env("HOME", self.at("config"));
        command.env("AIM_TRIAL", format!("{}{keys}", self.server.origin));
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap()
    }

    fn tool(&self, keys: &[usize], args: &[&str], answer: &str) -> Said {
        said(self.start(keys, args), answer)
    }

    #[track_caller]
    fn does(&self, keys: &[usize], args: &[&str], answer: &str) -> String {
        let Said { code, text } = self.tool(keys, args, answer);
        assert_eq!(code, 0, "{args:?}: {text}");
        text
    }

    #[track_caller]
    fn refuses(&self, keys: &[usize], args: &[&str], why: &str) {
        let Said { code, text } = self.tool(keys, args, "yes\n");
        assert!(code == 1 && text.contains(why), "{args:?}: {code} {text}");
    }

    /// Signed for a key that is elsewhere, carried there and back, and put up.
    #[track_caller]
    fn with_key(&self, keys: &[usize], n: usize, args: &[&str]) {
        let id = self.id(n);
        self.does(keys, &[&["sign"], args, &["--spare", &id]].concat(), "");
        self.seal(keys, n);
        self.does(keys, &["publish"], "yes\n");
    }

    #[track_caller]
    fn seal(&self, keys: &[usize], n: usize) {
        let [from, to] = ["repo/target/parcel/unsigned.json", "repo/target/parcel/channel.json"].map(|f| self.at(f));
        let args = ["seal", from.to_str().unwrap(), to.to_str().unwrap(), "--key", &self.key(n)];
        self.does(keys, &args, "yes\n");
    }

    fn shown(&self) -> Vec<u8> {
        std::fs::read(self.at("server/test/channel.json")).unwrap()
    }

    fn player(&self, name: &str, keys: &[usize], version: &str) -> Reader {
        Reader::new(&format!("command-{name}"), self.trust(keys), version, "windows-x64")
    }

    /// The thief has this key, and may write where the packages lie.
    fn steal(&self, n: usize, keys: &[usize], serial: u64) -> Vec<u8> {
        use ed25519_dalek::pkcs8::DecodePrivateKey;
        let key = ed25519_dalek::SigningKey::from_pkcs8_pem(&std::fs::read_to_string(self.key(n)).unwrap()).unwrap();
        let out = channel::open(&self.shown(), &self.trust(keys)).unwrap();
        let mut written: Written = out.written("test");
        (written.version, written.serial, written.share) = ("9.9.9".into(), serial, 100);
        let bad = Signer::Seed(key).seal(&written);
        std::fs::write(self.at("server/test/channel.json"), &bad).unwrap();
        bad
    }

    /// A commit of this version on GitHub, and what was packed of it, with these keys in the programs.
    fn pack(&self, version: &str, keys: &[usize]) -> String {
        let (repo, folder) = (self.at("repo"), self.at(version));
        std::fs::write(repo.join("Cargo.toml"), format!("[workspace.package]\nversion = \"{version}\"\n")).unwrap();
        std::fs::write(repo.join(format!("docs/releases/{version}.json")), r#"{"en":["Faster"]}"#).unwrap();
        run("git", &repo, &["add", "-A"]);
        run("git", &repo, &["commit", "-qm", version]);
        run("git", &repo, &["push", "-q", "origin", "main"]);
        let commit = run("git", &repo, &["rev-parse", "--short", "HEAD"]);
        let says = format!("{commit} {}", self.trust(keys).marks().join(" "));
        shop::pack_all(&folder, version, &commit, &says);
        // The image has to be a real one: the tool opens it.
        let image = folder.join(format!("Instagib-Arena-{version}-{commit}-macos-arm64-image.dmg"));
        std::fs::remove_file(&image).unwrap();
        std::fs::create_dir(folder.join("image")).unwrap();
        run("cp", &folder, &["-R", "made/Instagib Arena.app", "image"]);
        let args = ["create", "-quiet", "-srcfolder", "image", "-fs", "HFS+", image.to_str().unwrap()];
        run("hdiutil", &folder, &args);
        let from = std::fs::read(repo.join("docs/releases/record.json")).ok().map(|_| {
            let out = channel::open(&self.shown(), &self.trust(&[0, 1, 2])).unwrap();
            out.packages()[0].build.clone()
        });
        for system in ["windows-x64", "macos-arm64", "linux-x64"] {
            let text = serde_json::json!({ "commit": commit, "from": from }).to_string();
            std::fs::write(folder.join(format!("tried-{system}.json")), text).unwrap();
        }
        folder.to_str().unwrap().into()
    }
}

fn said(mut child: Child, answer: &str) -> Said {
    child.stdin.take().unwrap().write_all(answer.as_bytes()).unwrap();
    let done = child.wait_with_output().unwrap();
    let text = String::from_utf8([done.stdout, done.stderr].concat()).unwrap();
    Said { code: done.status.code().unwrap(), text }
}

#[test]
fn a_key_that_is_elsewhere_is_named_by_its_id() {
    let owner = Owner::new("id", 3);
    for (given, why) in [("", "wants the id"), ("0123456789abcdef", "no such key"), (&*owner.id(2), "no such key")] {
        owner.refuses(&[0, 1], &["sign", "pause", "--spare", given], why);
    }
    let Said { text, .. } = owner.tool(&[0, 1], &["sign", "pause", "--spare"], "");
    assert!(text.contains(&format!("{}  the release key", owner.id(0))), "{text}");
    assert!(text.contains(&format!("{}  the spare key", owner.id(1))), "{text}");
    for n in [0, 1] {
        // It gets as far as what there is to pause.
        owner.refuses(&[0, 1], &["sign", "pause", "--spare", &owner.id(n)], "nothing is out yet");
    }
}

/// From a release to the theft of its key, and until a new pair of keys is at work.
#[test]
fn a_stolen_key_is_replaced_by_the_commands_in_the_docs() {
    let owner = Owner::new("stolen", 3);
    let (old, new) = (&[0, 1][..], &[1, 2][..]);
    let packages = owner.pack("0.0.2", old);
    owner.with_key(old, 0, &["release", &packages, "--share", "100"]);
    assert_eq!(owner.tool(old, &["check"], "").code, 0);
    let (mut early, mut late) = (owner.player("early", old, "0.0.1"), owner.player("late", old, "0.0.1"));
    let version = |what: Result<Option<(String, String)>, String>| what.map(|found| found.map(|(version, _)| version));
    assert_eq!(version(early.read(&owner.shown())), Ok(Some("0.0.2".into())));

    let bad = owner.steal(0, old, u64::MAX);
    assert_eq!(owner.tool(old, &["check"], "").code, 1);
    owner.refuses(old, &["sign", "pause", "--spare", &owner.id(0), "--mend"], "used up");
    owner.with_key(old, 1, &["pause", "--mend"]);
    assert_eq!(owner.tool(old, &["check"], "").code, 0);
    assert_eq!(version(early.read(&owner.shown())), Ok(None));
    assert!(early.read(&bad).unwrap_err().contains("has been replaced"));

    // The release that brings the next key is signed with the one that players know.
    let packages = owner.pack("0.0.3", new);
    owner.refuses(new, &["sign", "release", &packages, "--spare", &owner.id(2)], "none of them would take this");
    owner.does(new, &["sign", "release", &packages, "--spare", &owner.id(1), "--share", "100"], "");
    let unsigned = owner.at("repo/target/parcel/unsigned.json");
    let to = owner.at("channel.json");
    let wrong = ["seal", unsigned.to_str().unwrap(), to.to_str().unwrap(), "--key", &owner.key(2)];
    owner.refuses(new, &wrong, "is made for the key");
    owner.seal(new, 1);
    owner.does(new, &["publish"], "yes\n");
    for player in [&mut early, &mut late] {
        assert_eq!(version(player.read(&owner.shown())), Ok(Some("0.0.3".into())));
    }

    // Later the new key takes over, and ends the one before it.
    let mut player = owner.player("next", new, "0.0.3");
    owner.with_key(new, 2, &["share", "50"]);
    assert_eq!(version(player.read(&owner.shown())), Ok(None), "that is the version they have");
    owner.refuses(new, &["sign", "pause", "--spare", &owner.id(1)], "the spare key has signed");
    assert_eq!(owner.tool(new, &["check"], "").code, 0);
    let record = std::fs::read_to_string(owner.at("repo/docs/releases/record.json")).unwrap();
    assert_eq!(record.matches("\"envelope\"").count(), 4, "a release, a pause, a release and a share");
}

/// Somebody is asked, and meanwhile another one is made: what was shown is what goes up.
#[test]
fn nothing_else_is_signed_while_a_question_waits() {
    let owner = Owner::new("waits", 2);
    let keys = &[0, 1][..];
    let packages = owner.pack("0.0.2", keys);
    owner.with_key(keys, 0, &["release", &packages]);
    owner.does(keys, &["sign", "share", "50", "--spare", &owner.id(0)], "");
    owner.seal(keys, 0);
    let mut asks = owner.start(keys, &["publish"]);
    let (mut question, mut byte) = (Vec::new(), [0]);
    while !question.ends_with(b"yes") {
        let more = asks.stdout.as_mut().unwrap().read(&mut byte).unwrap();
        assert!(more > 0, "it ends without a question: {}", String::from_utf8_lossy(&question));
        question.extend(byte);
    }
    let pause = ["sign", "pause", "--spare", &owner.id(0)];
    owner.refuses(keys, &pause, "another aim-release is at work");
    // By hand, past the tool.
    std::fs::write(owner.at("repo/target/parcel/channel.json"), "something else").unwrap();
    let asked = said(asks, "yes\n");
    assert_eq!(asked.code, 0, "{}", asked.text);
    assert_eq!(owner.tool(keys, &["check"], "").code, 0, "the record and the server agree");
}
