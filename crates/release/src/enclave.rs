//! The release key, which the chip of this Mac made and never gives out. `signer/main.swift` has it sign,
//! after the owner has said yes with a finger or the Mac's password, each time anew.
//!
//! The Swift program is compiled each time from the source this tool was built with, so there is
//! none lying about that somebody could change.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aim_update::hex;
use aim_update::trust::{PublicKey, Trust};
use p256::ecdsa::Signature;

use crate::keys::{self, Key};
use crate::{Failure, Scratch, told};

const SOURCE: &str = include_str!("../signer/main.swift");
/// Tests have nobody to ask.
const FLAGS: &[&str] = if cfg!(test) { &["-D", "TRIAL"] } else { &["-O"] };

struct Tool {
    _scratch: Scratch,
    program: PathBuf,
}

impl Tool {
    fn new() -> Result<Tool, Failure> {
        let scratch = Scratch::new("signer")?;
        let (source, program) = (scratch.0.join("main.swift"), scratch.0.join("instagib-release-key"));
        std::fs::write(&source, SOURCE).map_err(|e| told(&source, e))?;
        run(Command::new("/usr/bin/swiftc").args(FLAGS).arg("-o").args([&program, &source]), None)?;
        // With this runtime no other program looks into it, and no library is put under it.
        run(
            Command::new("/usr/bin/codesign").args(["--force", "--options", "runtime", "--sign", "-"]).arg(&program),
            None,
        )?;
        Ok(Tool { _scratch: scratch, program })
    }

    fn call(&self, word: &str, files: &[&Path], input: Option<&[u8]>) -> Result<String, Failure> {
        let mut command = Command::new(&self.program);
        command.arg(word).args(files);
        // Nothing of ours is looked up there, and a library could be named in it.
        if !cfg!(test) {
            command.env_clear();
        }
        run(&mut command, input).map(|said| said.trim().into())
    }
}

/// The key, by the file that only this Mac's chip can use.
pub struct Chip {
    tool: Tool,
    file: PathBuf,
    public: PublicKey,
}

impl Chip {
    /// Asks nobody yet.
    pub fn load(file: &Path, trust: &Trust) -> Result<Chip, Failure> {
        keys::is_private(file)?;
        let tool = Tool::new()?;
        let public = public(&tool.call("public", &[file], None)?)?;
        keys::is_carried(&public, file, trust)?;
        Ok(Chip { tool, file: file.into(), public })
    }
}

impl Key for Chip {
    fn public(&self) -> PublicKey {
        self.public.clone()
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], Failure> {
        let said = self.tool.call("sign", &[&self.file], Some(bytes))?;
        in_one_form(&said).ok_or_else(|| "the signer said no signature".into())
    }
}

/// Two signatures always fit, and the chip gives out either. Apps take the one with the lower s.
fn in_one_form(said: &str) -> Option<[u8; 64]> {
    let signature = Signature::from_slice(&hex::read::<64>(said)?).ok()?;
    Some(signature.normalize_s().to_bytes().into())
}

/// A new key, which no program ever sees. Returns the public half.
pub fn make(file: &Path) -> Result<String, Failure> {
    keys::folder_for(file)?;
    Tool::new()?.call("make", &[file], None)
}

pub fn public_half(file: &Path) -> Result<String, Failure> {
    Tool::new()?.call("public", &[file], None)
}

fn public(text: &str) -> Result<PublicKey, Failure> {
    PublicKey::read(text).ok_or_else(|| "the signer said no key".into())
}

fn run(command: &mut Command, input: Option<&[u8]>) -> Result<String, Failure> {
    let name = command.get_program().to_string_lossy().rsplit('/').next().unwrap_or_default().to_string();
    let failed = |e: std::io::Error| format!("{name}: {e}");
    let how = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    let mut child = command.stdin(how).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(failed)?;
    if let (Some(mut to), Some(bytes)) = (child.stdin.take(), input) {
        to.write_all(bytes).map_err(failed)?;
    }
    let done = child.wait_with_output().map_err(failed)?;
    if !done.status.success() {
        let mut why = String::new();
        let _ = done.stderr.take(2000).read_to_string(&mut why);
        return Err(format!("{name}: {}", why.trim()));
    }
    String::from_utf8(done.stdout).map_err(|_| format!("{name} said something odd"))
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use aim_update::channel;

    use super::*;

    /// The chip's own keys, of which the test makes some that nobody is asked for. They are only in
    /// the files of this test.
    ///
    /// None: the Mac is locked, and makes no keys until somebody unlocks it. Nothing can be tried then.
    fn with(name: &str, tool: &Tool, word: &str, files: &[&Path]) -> Option<String> {
        match run(Command::new(&tool.program).arg(word).args(files).env(name, "1"), None) {
            Err(why) if why.contains("-25308") => {
                eprintln!("NOT TRIED: this Mac is locked, and its chip makes no keys: {why}");
                None
            }
            made => Some(made.unwrap().trim().into()),
        }
    }

    fn words(version: &str) -> Vec<u8> {
        let payload = format!(r#"{{"version":"{version}","serial":3,"share":10,"paused":false}}"#);
        channel::signed(payload.as_bytes())
    }

    #[test]
    fn a_key_of_the_chip_signs_channels_and_nothing_else() {
        let scratch = Scratch::new("chip").unwrap();
        let file = scratch.0.join("throwaway.json");
        let tool = Tool::new().unwrap();
        let Some(made) = with("AIM_TRIAL_ALONE", &tool, "make", &[&file]) else { return };
        assert!(made.starts_with("p256:04"), "{made}");
        assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);

        let trust = Trust::of(vec![public(&made).unwrap()], "http://none");
        assert!(Chip::load(&file, &Trust::ours()).err().unwrap().contains("does not carry"));
        let key = Chip::load(&file, &trust).unwrap();
        // The chip gives out either form of a signature, and the app gets the one it takes.
        for n in 0..12 {
            let words = words(&format!("0.1.{n}"));
            let signature = Key::sign(&key, &words).unwrap();
            assert!(key.public().verifies(&words, &signature));
            assert!(!key.public().verifies(&self::words("0.2.0"), &signature));
        }
        for other in [&b"rm -rf"[..], b"instagib update channel 1\nhello", &words("0.1.0 or anything else"), b""] {
            assert!(Key::sign(&key, other).unwrap_err().contains("no channel of ours"));
        }
        // One that is there stays.
        assert!(tool.call("make", &[&file], None).is_err());
        assert!(Key::sign(&key, &words("0.1.0")).is_ok());
    }

    /// What the Mac asks is what the plan says and what `seal` and `publish` say.
    #[test]
    fn the_owner_is_asked_about_what_is_signed() {
        let tool = Tool::new().unwrap();
        for (least, share, paused) in
            [("", 10, false), ("0.3.0", 10, false), ("0.2.0", 10, false), ("", 100, false), ("0.2.0", 10, true)]
        {
            let mut words = serde_json::json!({
                "schema": 1, "channel": "test", "serial": 3, "version": "0.3.0", "date": "2027-01-01",
                "notes": { "en": [] }, "share": share, "paused": paused, "packages": [],
            });
            if !least.is_empty() {
                words["least"] = least.into();
            }
            let asked = tool.call("ask", &[], Some(&channel::signed(words.to_string().as_bytes()))).unwrap();
            let reach = crate::record::reach(&serde_json::from_value(words).unwrap());
            assert_eq!(asked, format!("sign Instagib Arena 0.3.0, {reach}, serial 3"));
        }
    }

    #[test]
    fn without_the_owner_there_is_no_signature() {
        let scratch = Scratch::new("owner").unwrap();
        let (none, file) = (scratch.0.join("none.json"), scratch.0.join("throwaway.json"));
        let Some(new) = with("AIM_TRIAL_UNUSED", &Tool::new().unwrap(), "make", &[&file]) else { return };
        // The trial's signer may ask nobody, and that is the end of it.
        let is_shut =
            |why: String| assert!(why.contains("LocalAuthentication") || why.contains("interaction"), "{why}");
        is_shut(make(&none).unwrap_err());
        assert!(!none.exists(), "a key that was never seen to work");

        let key = Chip::load(&file, &Trust::of(vec![public(&new).unwrap()], "http://none")).unwrap();
        // Each time: a yes would be for one signature.
        for _ in 0..2 {
            is_shut(Key::sign(&key, &words("0.1.0")).unwrap_err());
        }
    }

    #[test]
    fn a_signature_is_brought_into_one_form() {
        assert_eq!(in_one_form(""), None);
        for (r, s) in [("00", "01"), ("01", "00"), ("ff", "01"), ("01", "ff")] {
            assert_eq!(in_one_form(&(r.repeat(32) + &s.repeat(32))), None, "out of range");
        }
        let low = "01".repeat(64);
        assert_eq!(in_one_form(&low), hex::read(&low));
        // n - 1 and 1 are the two of one pair.
        let high = "ffffffff00000000ffffffffffffffffbce6faada7179e84f3b9cac2fc632550";
        let one = format!("{}01", "00".repeat(31));
        assert_eq!(in_one_form(&("01".repeat(32) + high)), hex::read(&("01".repeat(32) + &one)));
    }
}
