//! The tool itself, by the very commands that stand in docs/RELEASES.md: a release, one together with the web
//! game, and the whole way from a stolen key to the one after the next. Every key here lies in a file, also the
//! one of "the Mac", since a chip signs for its owner alone. On a Mac, for the tool opens the image of the Mac app.
#![cfg(target_os = "macos")]

mod shop;

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use aim_release::builds::SYSTEMS;
use aim_release::installer::mark;
use aim_update::channel::{self, Written};
use aim_update::testing::{Folder, Reader, Server, Signer};
use aim_update::trust::{PublicKey, Trust};

const DOCS: &str = include_str!("../../../docs/RELEASES.md");

/// The commands below this heading, a block each.
fn blocks(heading: &str) -> Vec<Vec<&'static str>> {
    let (_, part) = DOCS.split_once(&format!("# {heading}\n")).unwrap_or_else(|| panic!("no {heading:?}"));
    let part = part.split("\n#").next().unwrap();
    let blocks = part.split("```sh\n").skip(1).map(|block| block.split("```").next().unwrap());
    let command = |line: &'static str| line.split(" # ").next().unwrap().trim();
    blocks.map(|block| block.lines().map(command).filter(|line| !line.is_empty()).collect()).collect()
}

/// The owner's Mac with a checkout, and the computer where the keys are.
struct Owner {
    folder: Folder,
    server: Server,
    keys: Vec<String>,
}

/// A commit whose programs carry these keys, and which of them this Mac signs with without being told.
#[derive(Clone, Copy)]
struct Mac<'a> {
    keys: &'a [usize],
    chip: usize,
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

    fn start(&self, keys: &[usize], args: &[&str]) -> Child {
        self.start_with(keys, None, args)
    }

    /// `keys`: what the checkout has in `KEYS`. `chip`: which of them it signs with when it is not told.
    fn start_with(&self, keys: &[usize], chip: Option<usize>, args: &[&str]) -> Child {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aim-release"));
        let keys: String = keys.iter().map(|n| format!(" {}", self.keys[*n])).collect();
        command.args(args).current_dir(self.at("repo")).env("HOME", self.at("config"));
        command.env("AIM_TRIAL", format!("{}{keys}", self.server.origin));
        command.env_remove("AIM_TRIAL_KEY").envs(chip.map(|n| ("AIM_TRIAL_KEY", self.key(n))));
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

    /// A block of the docs as it stands there, by somebody who puts the real names for A, B, C and PACKAGES and
    /// carries the files from one computer to the other. Returns what was said.
    #[track_caller]
    fn follow(&self, mac: Mac, block: &[&str], packages: &str) -> Vec<String> {
        let meant = |word: &str| match word.as_bytes() {
            [letter @ b'A'..=b'D'] => self.id((letter - b'A').into()),
            [letter @ b'A'..=b'D', end @ ..] if end == b".pem" => self.key((letter - b'A').into()),
            b"PACKAGES" => packages.into(),
            b"unsigned.json" | b"channel.json" => self.at(&format!("keys/{word}")).to_str().unwrap().into(),
            _ => word.to_string(),
        };
        let carry = |from: &str, to: &str| _ = std::fs::copy(self.at(from), self.at(to)).unwrap();
        let mut all = Vec::new();
        for line in block {
            let words: Vec<String> = line.split(' ').filter(|word| !word.is_empty()).map(meant).collect();
            assert_eq!(words[0], "aim-release", "{line}");
            let args: Vec<&str> = words[1..].iter().map(String::as_str).collect();
            if args[0] == "seal" {
                carry("repo/target/parcel/unsigned.json", "keys/unsigned.json");
            }
            all.push(self.by(mac, &args));
            if args[0] == "seal" {
                carry("keys/channel.json", "repo/target/parcel/channel.json");
            }
        }
        // What one computer shows is what the other one shows.
        let sums: Vec<_> = all.iter().filter_map(|said| said.split_once("all of it: SHA-256 ")).collect();
        let first = sums.first().map(|(_, sum)| sum.split_whitespace().next());
        assert!(
            sums.len() >= block.len() - 1 && sums.iter().all(|(_, sum)| Some(sum.split_whitespace().next()) == first)
        );
        all
    }

    /// On that Mac, and with a yes to whatever it asks.
    #[track_caller]
    fn by(&self, mac: Mac, args: &[&str]) -> String {
        let Said { code, text } = said(self.start_with(mac.keys, Some(mac.chip), args), "yes\n");
        assert_eq!(code, 0, "{args:?}: {text}");
        text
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
            let all: Vec<usize> = (0..self.keys.len()).collect();
            let out = channel::open(&self.shown(), &self.trust(&all)).unwrap();
            out.packages()[0].build.clone()
        });
        for (system, end, ..) in SYSTEMS {
            let package = folder.join(format!("Instagib-Arena-{version}-{commit}-{system}.{end}"));
            let sha256 = mark(&std::fs::read(package).unwrap());
            let text = serde_json::json!({ "commit": commit, "package": sha256, "from": from }).to_string();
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

/// Where the key lies one types its name and nothing else.
#[test]
fn a_key_is_named_from_within_its_folder() {
    let owner = Owner::new("within", 2);
    let here = |folder: &str, args: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aim-release"));
        command.args(args).current_dir(owner.at(folder)).env("HOME", owner.at("config"));
        command.env("AIM_TRIAL", format!("{} {} {}", owner.server.origin, owner.keys[0], owner.keys[1]));
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        said(command.spawn().unwrap(), "yes\n")
    };
    let made = here("keys", &["keygen", "C.pem"]);
    assert!(made.code == 0 && made.text.starts_with("ed25519:"), "{}", made.text);
    let mac = Mac { keys: &[0, 1], chip: 0 };
    let packages = owner.pack("0.0.2", mac.keys);
    owner.by(mac, &["sign", "release", &packages]);
    owner.by(mac, &["publish"]);
    owner.by(mac, &["sign", "pause", "--spare", &owner.id(1)]);
    std::fs::copy(owner.at("repo/target/parcel/unsigned.json"), owner.at("keys/unsigned.json")).unwrap();
    let sealed = here("keys", &["seal", "unsigned.json", "channel.json", "--key", "1.pem"]);
    assert!(sealed.code == 0 && owner.at("keys/channel.json").exists(), "{}", sealed.text);
    // A folder that others can look into gets no key: one that nobody is told of would stay there.
    std::fs::set_permissions(owner.at("repo"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let open = here("repo", &["keygen", "D.pem"]);
    assert!(open.code == 1 && open.text.contains("others can read"), "{}", open.text);
    assert!(!owner.at("repo/D.pem").exists());
}

type Found = Result<Option<(String, String)>, String>;

fn version(found: Found) -> Result<Option<String>, String> {
    found.map(|found| found.map(|(version, _)| version))
}

#[test]
fn a_release_goes_out_by_the_commands_in_the_docs() {
    let owner = Owner::new("release", 2);
    let mac = Mac { keys: &[0, 1], chip: 0 };
    let [release] = &blocks("Make a release")[..] else { panic!("another number of blocks") };
    let said = owner.follow(mac, release, &owner.pack("0.0.2", mac.keys));
    assert!(said[1].contains("for 10 of 100 players"), "{}", said[1]);

    // With the web game: signed, and out only when the server plays by the new rules.
    let [sign, publish] = &blocks("When the web game changes too")[..] else { panic!("another number of blocks") };
    let before = owner.shown();
    owner.follow(mac, sign, &owner.pack("0.0.3", mac.keys));
    assert!(owner.shown() == before, "nobody is told before the server is there");
    let said = owner.follow(mac, publish, "");
    assert!(said[0].contains("0.0.3, for everybody)"), "{}", said[0]);
    let out = channel::open(&owner.shown(), &owner.trust(mac.keys)).unwrap();
    assert_eq!((out.serial, out.version, out.least), (2, "0.0.3".parse().unwrap(), "0.0.3".parse().unwrap()));
    assert_eq!(owner.tool(mac.keys, &["check"], "").code, 0);
}

/// From a release to the theft of its key, and until a new pair of keys is at work. `c_is_the_macs`: the new
/// key was made in the chip of a Mac, and not in a file beside the spare.
fn a_key_is_stolen(c_is_the_macs: bool) {
    let owner = Owner::new(if c_is_the_macs { "stolen-chip" } else { "stolen-file" }, 4);
    let [pause, bridge, c_in_a_file, c_in_the_chip, next_from_a_file, next_from_the_chip] =
        &blocks("Lost, or somebody else may have it")[..]
    else {
        panic!("another number of blocks")
    };
    let (old, new) = (Mac { keys: &[0, 1], chip: 0 }, Mac { keys: &[1, 2], chip: 2 });
    let packages = owner.pack("0.0.2", old.keys);
    owner.by(old, &["sign", "release", &packages, "--share", "100"]);
    owner.by(old, &["publish"]);
    assert_eq!(owner.tool(old.keys, &["check"], "").code, 0);
    let player = |name: &str, keys, version| owner.player(&format!("{name}-{c_is_the_macs}"), keys, version);
    let (mut early, mut late) = (player("early", old.keys, "0.0.1"), player("late", old.keys, "0.0.1"));
    assert_eq!(version(early.read(&owner.shown())), Ok(Some("0.0.2".into())));

    let bad = owner.steal(0, old.keys, u64::MAX);
    assert_eq!(owner.tool(old.keys, &["check"], "").code, 1);
    owner.refuses(old.keys, &["sign", "pause", "--spare", &owner.id(0), "--mend"], "used up");
    owner.follow(old, pause, "");
    assert_eq!(owner.tool(old.keys, &["check"], "").code, 0);
    assert_eq!(version(early.read(&owner.shown())), Ok(None));
    assert!(early.read(&bad).unwrap_err().contains("has been replaced"));

    // The release that brings the next key is signed with the one that players know, and everybody gets it.
    let packages = owner.pack("0.0.3", new.keys);
    owner.refuses(new.keys, &["sign", "release", &packages, "--spare", &owner.id(2)], "none of them would take this");
    let told = owner.follow(new, bridge, &packages);
    assert!(told[2].contains("0.0.3, for everybody)"), "{}", told[2]);
    let wrong = ["repo/target/parcel/unsigned.json", "channel.json"].map(|file| owner.at(file));
    let [from, to] = wrong.each_ref().map(|file| file.to_str().unwrap());
    std::fs::copy(owner.at("keys/unsigned.json"), from).unwrap();
    owner.refuses(new.keys, &["seal", from, to, "--key", &owner.key(2)], "is made for the key");
    for player in [&mut early, &mut late] {
        assert_eq!(version(player.read(&owner.shown())), Ok(Some("0.0.3".into())));
    }

    // Once they have it, the new key takes over and ends the one before it.
    let (mut updated, mut left_behind) = (player("updated", new.keys, "0.0.3"), player("behind", old.keys, "0.0.2"));
    owner.follow(new, if c_is_the_macs { c_in_the_chip } else { c_in_a_file }, "");
    assert_eq!(version(updated.read(&owner.shown())), Ok(None), "that is the version they have");
    assert!(left_behind.read(&owner.shown()).is_err(), "why there is a step 4");
    owner.refuses(new.keys, &["sign", "pause", "--spare", &owner.id(1)], "the spare key has signed");
    assert_eq!(owner.tool(new.keys, &["check"], "").code, 0);
    let record = std::fs::read_to_string(owner.at("repo/docs/releases/record.json")).unwrap();
    assert_eq!(record.matches("\"envelope\"").count(), 4, "a release, a pause, a release and a share");

    // And gets a spare of its own.
    let next = Mac { keys: &[2, 3], chip: if c_is_the_macs { 2 } else { 0 } };
    let packages = owner.pack("0.0.4", next.keys);
    if !c_is_the_macs {
        // The key that this Mac still has is the one that was stolen first.
        let Said { code, .. } = said(owner.start_with(next.keys, Some(0), &["sign", "release", &packages]), "yes\n");
        assert_eq!(code, 1, "why there is another way for it");
    }
    owner.follow(next, if c_is_the_macs { next_from_the_chip } else { next_from_a_file }, &packages);
    owner.by(next, &["sign", "share", "100", "--spare", &owner.id(2)]);
    owner.seal(next.keys, 2);
    owner.by(next, &["publish"]);
    assert_eq!(version(updated.read(&owner.shown())), Ok(Some("0.0.4".into())));
}

#[test]
fn a_stolen_key_is_replaced_by_the_commands_in_the_docs() {
    a_key_is_stolen(false);
}

#[test]
fn a_stolen_key_is_replaced_by_one_of_another_mac() {
    a_key_is_stolen(true);
}

/// The one block that explains how it goes is the one that is used later.
#[test]
fn a_spare_signs_by_the_commands_in_the_docs() {
    let owner = Owner::new("spare", 2);
    let mac = Mac { keys: &[0, 1], chip: 0 };
    let packages = owner.pack("0.0.2", mac.keys);
    owner.by(mac, &["sign", "release", &packages]);
    owner.by(mac, &["publish"]);
    let [pause] = &blocks("Sign with the spare")[..] else { panic!("another number of blocks") };
    let said = owner.follow(mac, pause, "");
    assert!(said.iter().all(|said| said.contains("for nobody, paused")), "{said:?}");
    assert!(channel::open(&owner.shown(), &owner.trust(mac.keys)).unwrap().paused);
}

/// Somebody is asked, and meanwhile another one is made: what was shown is what goes up.
#[test]
fn nothing_else_is_signed_while_a_question_waits() {
    let owner = Owner::new("waits", 2);
    let keys = &[0, 1][..];
    let (packages, mac) = (owner.pack("0.0.2", keys), Mac { keys, chip: 0 });
    owner.by(mac, &["sign", "release", &packages]);
    owner.by(mac, &["publish"]);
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
