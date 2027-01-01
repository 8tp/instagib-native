//! tools/packing.sh, which every pack script reads first: without our keys or without the recordings
//! nothing is packed for players.
#![cfg(unix)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const NONE: &str = "pub const KEYS: &[&str] = &[];";
const ONE: &str = "pub const KEYS: &[&str] = &[\n    \"p256:AAAA\",\n];";
const TWO: &str = "pub const KEYS: &[&str] = &[\n    \"p256:AAAA\",\n    \"ed25519:BBBB\",\n];";

/// A repository of its own, with this one's script and as much beside it as that reads.
struct Copy(PathBuf);

impl Copy {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("aim-release-packing-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for folder in ["tools", "assets/recorded", "engine/update/src"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in ["Cargo.toml", "tools/packing.sh"] {
            fs::copy(Path::new(SOURCE).join(file), root.join(file)).unwrap();
        }
        fs::write(root.join("assets/recorded.pack"), "voices").unwrap();
        let copy = Self(root);
        copy.git(&["init", "-q"]);
        copy
    }

    fn git(&self, args: &[&str]) {
        let who = ["-c", "user.name=test", "-c", "user.email=test@localhost", "-c", "commit.gpgsign=false"];
        let done = Command::new("git").args(who).args(args).current_dir(&self.0).output().unwrap();
        assert!(done.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&done.stderr));
    }

    /// Our own names.rs, with this list of keys in place of the one that is there.
    fn commit(&self, keys: &str) {
        let ours = fs::read_to_string(Path::new(SOURCE).join("engine/update/src/names.rs")).unwrap();
        let start = ours.find("pub const KEYS").unwrap();
        let end = start + ours[start..].find("];").unwrap() + 2;
        let text = format!("{}{keys}{}", &ours[..start], &ours[end..]);
        fs::write(self.0.join("engine/update/src/names.rs"), text).unwrap();
        self.git(&["add", "Cargo.toml", "tools", "engine"]);
        self.git(&["commit", "-qm", "keys", "--allow-empty"]);
    }

    /// What the package would be called, or why there is none.
    fn pack(&self, unreleased: &str) -> Result<String, String> {
        let Output { status, stdout, stderr } = Command::new("sh")
            .args(["-c", "set -eu; . tools/packing.sh; echo \"$base\"", "pack", "out"])
            .env("UNRELEASED", unreleased)
            .current_dir(&self.0)
            .output()
            .unwrap();
        let text = |bytes| String::from_utf8_lossy(bytes).trim().to_owned();
        if status.success() { Ok(text(&stdout).lines().last().unwrap().into()) } else { Err(text(&stderr)) }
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

    fs::remove_file(copy.0.join("assets/recorded.pack")).unwrap();
    let why = copy.pack("").unwrap_err();
    assert!(why.contains("no assets/recorded.pack") && !why.contains("key"), "{why}");

    // The music lies beside it, and is as much a part of it.
    fs::write(copy.0.join("assets/recorded.pack"), "voices").unwrap();
    fs::remove_dir(copy.0.join("assets/recorded")).unwrap();
    assert!(copy.pack("").unwrap_err().contains("or the folder beside it"));
}
