//! tools/packing.sh, which every pack script reads first, and what stands between it and a program: nothing
//! is packed for players without our keys or without the recordings, and nothing that the commit doesn't name.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};

const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const NONE: &str = "pub const KEYS: &[&str] = &[];";
const ONE: &str = "pub const KEYS: &[&str] = &[\n    \"p256:AAAA\",\n];";
const TWO: &str = "pub const KEYS: &[&str] = &[\n    \"p256:AAAA\",\n    \"ed25519:BBBB\",\n];";
/// Says what it would pack, and out of what.
const PACK: &str = "#!/bin/sh\nset -eu\ncd \"$(dirname \"$0\")/..\"\n. tools/packing.sh\n\
    cp tools/part.txt \"$out/part.txt\"\n\
    (cd assets && find . -type f | sort) >\"$out/assets.txt\"\necho \"$base\"\n";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_owned()
}

/// A repository of its own, with this one's scripts and as much beside them as those read.
struct Copy(PathBuf);

impl Copy {
    fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("aim-release-packing-{}-{count}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["tools", "assets/recorded/voice", "engine/update/src", "crates/app/src/ship"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let scripts = ["tools/packing.sh", "tools/recordings.sh", "tools/linux-program.sh", "tools/sign.sh"];
        for file in ["Cargo.toml", "crates/app/src/discord.rs", "crates/app/src/ship/build.rs"].iter().chain(&scripts) {
            fs::copy(Path::new(SOURCE).join(file), root.join(file)).unwrap();
        }
        let copy = Self(root);
        copy.put("assets/recorded.pack", "voices");
        copy.put("assets/recorded/voice/one.mp3", "one");
        copy.put("assets/sounds.pack", "made");
        copy.put("tools/part.txt", "first");
        copy.run("tools/pack-it.sh", PACK);
        copy.git(&["init", "-q"]);
        copy.list();
        copy
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.0.join(name), text).unwrap();
    }

    /// Something that can be started.
    fn run(&self, name: &str, text: &str) {
        self.put(name, text);
        fs::set_permissions(self.0.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn list(&self) {
        let done = Command::new("sh").args(["tools/recordings.sh", "write"]).current_dir(&self.0).status().unwrap();
        assert!(done.success());
    }

    fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=test", "-c", "user.email=test@localhost", "-c", "commit.gpgsign=false"];
        let done = Command::new("git").args(who).args(args).current_dir(&self.0).output().unwrap();
        assert!(done.status.success(), "git {args:?}: {}", text(&done.stderr));
    }

    /// Our own names.rs, with this list of keys in place of the one that is there.
    fn commit(&self, keys: &str) {
        let ours = fs::read_to_string(Path::new(SOURCE).join("engine/update/src/names.rs")).unwrap();
        let start = ours.find("pub const KEYS").unwrap();
        let end = start + ours[start..].find("];").unwrap() + 2;
        self.put("engine/update/src/names.rs", &format!("{}{keys}{}", &ours[..start], &ours[end..]));
        self.git(&["add", "Cargo.toml", "tools", "engine", "crates", "assets/sounds.pack"]);
        self.git(&["commit", "-qm", "keys", "--allow-empty"]);
    }

    /// What the package would be called, or why there is none.
    fn pack(&self, unreleased: &str) -> Result<String, String> {
        let Output { status, stdout, stderr } = Command::new("sh")
            .args(["tools/pack-it.sh", "out"])
            .env("UNRELEASED", unreleased)
            .env_remove("PACKING")
            .current_dir(&self.0)
            .output()
            .unwrap();
        if status.success() { Ok(text(&stdout).lines().last().unwrap().into()) } else { Err(text(&stderr)) }
    }

    fn packed(&self, name: &str) -> String {
        fs::read_to_string(self.0.join("out").join(name)).unwrap()
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn nothing_is_packed_for_players_without_keys_or_recordings() {
    let copy = Copy::new();
    let version = env!("CARGO_PKG_VERSION");
    for keys in [NONE, ONE] {
        copy.commit(keys);
        let why = copy.pack("").unwrap_err();
        assert!(why.contains("no release key and spare"), "{why}");
        let name = copy.pack("1").unwrap();
        assert!(name.starts_with(&format!("Instagib-Arena-{version}-try-")), "{name}");
    }

    copy.commit(TWO);
    let name = copy.pack("").unwrap();
    assert!(name.starts_with(&format!("Instagib-Arena-{version}-")) && !name.contains("try"), "{name}");

    // The music lies beside the pack, and is as much a part of it.
    let (pack, folder) = (copy.0.join("assets/recorded.pack"), copy.0.join("assets/recorded"));
    fs::rename(&folder, copy.0.join("away")).unwrap();
    assert!(copy.pack("").unwrap_err().contains("or no folder beside it"));
    fs::remove_file(pack).unwrap();
    let why = copy.pack("").unwrap_err();
    assert!(why.contains("no recordings") && !why.contains("key"), "{why}");
    assert!(copy.pack("1").unwrap().contains("-try-"));
}

/// Also the scripts themselves, and the ones they call.
#[test]
fn what_is_packed_comes_from_the_commit() {
    let copy = Copy::new();
    copy.commit(TWO);
    copy.put("tools/part.txt", "not committed");
    copy.put("assets/another.pack", "not committed");
    copy.run("tools/pack-it.sh", &PACK.replace("part.txt\"\n", "part.txt\"\necho changed >\"$out/part.txt\"\n"));
    copy.pack("").unwrap();
    assert_eq!(copy.packed("part.txt"), "first");
    assert_eq!(copy.packed("assets.txt"), "./recorded.pack\n./recorded/voice/one.mp3\n./sounds.pack\n");
}

#[test]
fn only_the_recordings_that_the_commit_names_are_packed() {
    let copy = Copy::new();
    copy.commit(TWO);
    let (one, pack) = ("assets/recorded/voice/one.mp3", "assets/recorded.pack");
    let refused = |what: &str, why: &str| {
        let said = copy.pack("1").unwrap_err();
        assert!(said.contains(why), "{what}: {said}");
    };
    copy.put("assets/recorded/.DS_Store", "Finder");
    copy.pack("").unwrap();

    copy.put("assets/recorded/voice/private.wav", "something else");
    refused("a file too much", "there: recorded/voice/private.wav");
    fs::remove_file(copy.0.join("assets/recorded/voice/private.wav")).unwrap();

    copy.put(one, "two");
    refused("another sound", "recorded/voice/one.mp3");
    fs::remove_file(copy.0.join(one)).unwrap();
    refused("one that is missing", "missing or another one: recorded/voice/one.mp3");

    // The right sound, and all the same nobody knows what it will lead to later.
    copy.put("one.mp3", "one");
    symlink(copy.0.join("one.mp3"), copy.0.join(one)).unwrap();
    refused("a link", "a link");
    fs::remove_file(copy.0.join(one)).unwrap();
    copy.put(one, "one");

    fs::rename(copy.0.join("assets/recorded"), copy.0.join("away")).unwrap();
    symlink(copy.0.join("away"), copy.0.join("assets/recorded")).unwrap();
    refused("a link in place of the folder", "a link");
    fs::remove_file(copy.0.join("assets/recorded")).unwrap();
    fs::rename(copy.0.join("away"), copy.0.join("assets/recorded")).unwrap();
    copy.put(pack, "other voices");
    refused("another pack", "recorded.pack");

    // Agreed to, but not committed.
    copy.list();
    refused("a list of the working tree", "recorded.pack");
    copy.commit(TWO);
    copy.pack("").unwrap();
}

/// Whatever the scripts do: the program itself is not built with anything else in it.
#[test]
fn a_program_takes_no_recording_that_is_not_listed() {
    let copy = Copy::new();
    let (build, out) = (copy.0.join("build"), copy.0.join("out"));
    fs::create_dir(&out).unwrap();
    let rustc = std::env::var("RUSTC").unwrap_or("rustc".into());
    let done = Command::new(rustc)
        .args(["--edition", "2024", "-o"])
        .arg(&build)
        .arg("crates/app/src/ship/build.rs")
        .env("CARGO_PKG_VERSION", "1.2.3")
        .current_dir(&copy.0)
        .status();
    assert!(done.unwrap().success());
    let built = || {
        let mut build = Command::new(&build);
        build.env("OUT_DIR", &out).env("INSTAGIB_PACKED", "1").current_dir(copy.0.join("crates/app"));
        let done = build.env_remove("CARGO_FEATURE_TRIAL").env_remove("CARGO_CFG_TARGET_OS").output().unwrap();
        if done.status.success() { Ok(copy.packed("assets.rs")) } else { Err(text(&done.stderr)) }
    };
    let inside = built().unwrap();
    assert!(inside.contains("recorded/voice/one.mp3") && !inside.contains("sounds.pack"), "{inside}");

    copy.put("assets/recorded/private.wav", "something else");
    assert!(built().unwrap_err().contains("recorded/private.wav is not in"));
    fs::remove_file(copy.0.join("assets/recorded/private.wav")).unwrap();
    fs::rename(copy.0.join("assets/recorded/voice/one.mp3"), copy.0.join("one.mp3")).unwrap();
    assert!(built().unwrap_err().contains("recorded/voice/one.mp3 is missing"));
    symlink(copy.0.join("one.mp3"), copy.0.join("assets/recorded/voice/one.mp3")).unwrap();
    assert!(built().unwrap_err().contains("recorded/voice/one.mp3 is a link"));
    // As on GitHub, where nobody has them.
    fs::remove_dir_all(copy.0.join("assets/recorded")).unwrap();
    fs::remove_file(copy.0.join("assets/recorded.pack")).unwrap();
    assert!(built().unwrap().contains("sounds.pack"));
    symlink(copy.0.join("one.mp3"), copy.0.join("assets/one.mp3")).unwrap();
    assert!(built().unwrap_err().contains("one.mp3 is a link"), "nor any other asset");
}

/// The part of pack-linux.sh that runs on the other machine, where the program of the last time lies.
#[test]
fn a_build_that_failed_leaves_nothing_to_pack() {
    let copy = Copy::new();
    let (built, tools) = (copy.0.join("target/release"), copy.0.join("stand-ins"));
    fs::create_dir_all(&tools).unwrap();
    // The last word of `strip` is what it reads, and the one before it what it writes.
    copy.run("stand-ins/strip", "#!/bin/sh\ncp \"$4\" \"$3\"\n");
    copy.run("stand-ins/objdump", "#!/bin/sh\necho '0 g DF .text 0 (GLIBC_2.34) exit'\n");
    let program = "#!/bin/sh\n[ \"$1\" = --self-check ]\n";
    let path = format!("{}:{}", tools.display(), std::env::var("PATH").unwrap());
    let pack = |cargo: &str| {
        fs::create_dir_all(&built).unwrap();
        copy.run("target/release/instagib", program);
        copy.run("target/release/instagib-small", program);
        copy.run("stand-ins/cargo", cargo);
        let mut pack = Command::new("sh");
        pack.arg("tools/linux-program.sh").env("PATH", &path).env("CARGO_TARGET_DIR", copy.0.join("target"));
        let done = pack.current_dir(&copy.0).output().unwrap();
        (done.status.success(), built.join("instagib-small").exists())
    };
    let works = format!(
        "#!/bin/sh\nmkdir -p \"$CARGO_TARGET_DIR/release\"\ncd \"$CARGO_TARGET_DIR/release\"\n\
         printf '%s' '{program}' >instagib\nchmod 755 instagib\n"
    );
    assert_eq!(pack(&works), (true, true));
    assert_eq!(pack("#!/bin/sh\nexit 101\n"), (false, false), "the compiler stopped");
    assert_eq!(pack("#!/bin/sh\nexit 0\n"), (false, false), "nothing came of it");
    copy.run("stand-ins/objdump", "#!/bin/sh\necho '0 g DF .text 0 (GLIBC_2.38) exit'\n");
    assert!(!pack(&works).0, "a program that older systems cannot start");
    copy.run("stand-ins/objdump", "#!/bin/sh\necho '0 g DF .text 0 (GLIBC_2.34) exit'\n");
    copy.put("assets/recorded.pack", "changed on the way");
    assert!(!pack(&works).0);
}

/// Whoever wants signed programs gets them, or none.
#[test]
fn what_should_be_signed_is_never_packed_without() {
    let copy = Copy::new();
    fs::create_dir(copy.0.join("stand-ins")).unwrap();
    copy.run("stand-ins/az", "#!/bin/sh\necho token\n");
    // A program of 64 bits, as far as anybody reads who looks for a signature. `jsign` notes where it is.
    let program = |size: u32| {
        let mut bytes = vec![0; 512];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 64;
        bytes[64..66].copy_from_slice(b"PE");
        bytes[88..90].copy_from_slice(&0x20b_u16.to_le_bytes());
        bytes[232..236].copy_from_slice(&256_u32.to_le_bytes());
        bytes[236..240].copy_from_slice(&size.to_le_bytes());
        bytes
    };
    let path = format!("{}:{}", copy.0.join("stand-ins").display(), std::env::var("PATH").unwrap());
    let sign = |settings: Option<&str>| {
        fs::write(copy.0.join("game.exe"), program(0)).unwrap();
        let mut sign = Command::new("sh");
        sign.args(["tools/sign.sh", "windows", "game.exe"]).current_dir(&copy.0).env("PATH", &path);
        sign.env("HOME", &copy.0).env_remove("SIGNING").env_remove("AZURE_SIGNING_PROFILE");
        if let Some(settings) = settings {
            sign.env("SIGNING", settings);
        }
        let done = sign.output().unwrap();
        if done.status.success() { Ok(text(&done.stdout)) } else { Err(text(&done.stderr)) }
    };
    let unsigned = "game.exe: not signed, Windows warns about it";
    assert_eq!(sign(None).unwrap(), unsigned, "nobody has asked for it");
    assert!(sign(Some("signing.env")).unwrap_err().contains("cannot read signing.env"));

    copy.put("signing.env", "APPLE_IDENTITY=me\nAPPLE_NOTARY=me\n");
    assert_eq!(sign(Some("signing.env")).unwrap(), unsigned, "only for a Mac");
    let all = "AZURE_SIGNING_ENDPOINT=there\nAZURE_SIGNING_PROFILE=ours\n";
    copy.put("signing.env", all);
    assert!(sign(Some("signing.env")).unwrap_err().contains("without AZURE_SIGNING_ACCOUNT"));

    copy.put("signing.env", &format!("{all}AZURE_SIGNING_ACCOUNT=me\n"));
    fs::write(copy.0.join("signed"), program(256)).unwrap();
    copy.run("stand-ins/jsign", "#!/bin/sh\nexit 0\n");
    assert!(sign(Some("signing.env")).unwrap_err().contains("no signature in game.exe"));
    copy.run("stand-ins/jsign", "#!/bin/sh\nfor last; do :; done\ncp signed \"$last\"\n");
    assert_eq!(sign(Some("signing.env")).unwrap(), "game.exe: signed");
}
