//! The private halves of the release keys. Whoever has one can put a program on every player's
//! computer. The release key never leaves this Mac's chip (`enclave`); a file that holds one is for the
//! spare, on another computer.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use aim_update::trust::{PublicKey, Trust};
use ed25519_dalek::pkcs8::spki::der::pem::LineEnding;
use ed25519_dalek::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use ed25519_dalek::{Signer, SigningKey};

use crate::{Failure, told};

/// Whatever can sign with a key of ours.
pub trait Key {
    fn public(&self) -> PublicKey;
    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], Failure>;
}

impl Key for SigningKey {
    fn public(&self) -> PublicKey {
        PublicKey::Ed25519(self.verifying_key())
    }

    fn sign(&self, bytes: &[u8]) -> Result<[u8; 64], Failure> {
        Ok(Signer::sign(self, bytes).to_bytes())
    }
}

/// What belongs to releases on this computer and to nobody's repository.
pub fn folder() -> Result<PathBuf, Failure> {
    Ok(std::env::home_dir().ok_or("there is no home folder")?.join(".config/instagib-native"))
}

/// What the chip gave out for the release key. The spare is never on this computer.
pub fn place() -> Result<PathBuf, Failure> {
    Ok(folder()?.join("release-key.json"))
}

/// A program without keys believes nobody, and with one alone there is no way on once that is lost:
/// whoever takes such a version can never be reached again.
pub fn are_there(trust: &Trust) -> Result<(), Failure> {
    const PLACE: &str = "engine/update/src/names.rs, and docs/RELEASES.md";
    if trust.keys().count() < 2 {
        return Err(format!("the app carries no release key and spare: KEYS in {PLACE}"));
    }
    // Which key ended which would be another thing in this app than in the ones before.
    if !trust.is_in_order() {
        return Err(format!("the keys of the app are not the last ones in EVER: {PLACE}"));
    }
    Ok(())
}

/// Makes a key and returns its public half. A file that is there stays: a key that is lost cannot
/// be made again.
pub fn make(file: &Path) -> Result<String, Failure> {
    folder_for(file)?;
    // Before there is a key that nobody is told the public half of.
    is_folder_private(folder_of(file)?)?;
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|e| format!("no chance to make a key of: {e}"))?;
    let key = SigningKey::from_bytes(&seed);
    let pem = key.to_pkcs8_pem(LineEnding::LF).map_err(|e| e.to_string())?;
    let mut to = OpenOptions::new().write(true).create_new(true).mode(0o600).open(file).map_err(|e| told(file, e))?;
    to.write_all(pem.as_bytes()).and_then(|()| to.sync_all()).map_err(|e| told(file, e))?;
    is_private(file)?;
    Ok(key.public().to_string())
}

/// A name alone is a file in the folder we are in.
fn folder_of(file: &Path) -> Result<&Path, Failure> {
    let folder = file.parent().ok_or("the key needs a folder")?;
    Ok(if folder.as_os_str().is_empty() { Path::new(".") } else { folder })
}

/// The folder a new key goes into, for one person alone.
pub(crate) fn folder_for(file: &Path) -> Result<(), Failure> {
    let folder = folder_of(file)?;
    DirBuilder::new().recursive(true).mode(0o700).create(folder).map_err(|e| told(folder, e))
}

/// The key in this file, if nobody else can read it and the app knows it.
pub fn load(file: &Path, trust: &Trust) -> Result<SigningKey, Failure> {
    is_private(file)?;
    let mut pem = String::new();
    File::open(file).and_then(|f| f.take(4096).read_to_string(&mut pem)).map_err(|e| told(file, e))?;
    // Its reason is not passed on: it might quote the file.
    let key = SigningKey::from_pkcs8_pem(&pem).map_err(|_| format!("{} holds no Ed25519 key", file.display()))?;
    is_carried(&key.public(), file, trust)?;
    Ok(key)
}

pub(crate) fn is_carried(key: &PublicKey, file: &Path, trust: &Trust) -> Result<(), Failure> {
    let id = key.id();
    match trust.key(&id) {
        Some(_) => Ok(()),
        None => Err(format!("the app does not carry the public half of {} ({id})", file.display())),
    }
}

pub(crate) fn is_private(file: &Path) -> Result<(), Failure> {
    is_folder_private(folder_of(file)?)?;
    is_mine_alone(file, fs::Metadata::is_file)
}

fn is_folder_private(folder: &Path) -> Result<(), Failure> {
    is_mine_alone(folder, fs::Metadata::is_dir)
}

fn is_mine_alone(path: &Path, is_right: fn(&fs::Metadata) -> bool) -> Result<(), Failure> {
    let me = fs::metadata(std::env::home_dir().ok_or("there is no home folder")?).map_err(|e| e.to_string())?.uid();
    let about = fs::symlink_metadata(path).map_err(|e| told(path, e))?;
    if !is_right(&about) || about.uid() != me {
        return Err(format!("{} is not a file or folder of yours", path.display()));
    }
    if about.mode() & 0o077 != 0 {
        return Err(format!("others can read {}: chmod go= it, and think about who has", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    const RELEASE: &str = "spare.pem";

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("aim-release-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn trust(public: &str) -> Trust {
        Trust::of(vec![PublicKey::read(public).unwrap()], "http://none")
    }

    #[test]
    fn a_key_is_made_once_and_for_one_person() {
        let folder = Folder::new("made");
        let file = folder.0.join("keys").join(RELEASE);
        let public = make(&file).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().mode() & 0o777;
        assert_eq!((mode(&file), mode(file.parent().unwrap())), (0o600, 0o700));
        let key = load(&file, &trust(&public)).unwrap();
        assert_eq!(key.public().to_string(), public);
        let before = fs::read(&file).unwrap();
        assert!(make(&file).is_err());
        assert_eq!(fs::read(&file).unwrap(), before);
    }

    /// As long as `KEYS` is empty, this is what every try of a release comes to.
    #[test]
    fn without_a_key_and_its_spare_there_is_no_release() {
        let (one, two) = (SigningKey::from_bytes(&[1; 32]).public(), SigningKey::from_bytes(&[2; 32]).public());
        let of = |keys: Vec<PublicKey>| are_there(&Trust::of(keys, "http://none"));
        assert!(of(vec![]).unwrap_err().contains("carries no release key"));
        assert!(of(vec![one.clone()]).is_err());
        assert_eq!(of(vec![one, two]), Ok(()));
        assert_eq!(are_there(&Trust::ours()).is_ok(), Trust::ours().has_keys());
    }

    #[test]
    fn a_key_others_can_read_is_no_key() {
        let folder = Folder::new("open");
        let file = folder.0.join("keys").join(RELEASE);
        let trust = trust(&make(&file).unwrap());
        for (path, mode, back) in
            [(file.as_path(), 0o640, 0o600), (&file, 0o604, 0o600), (file.parent().unwrap(), 0o750, 0o700)]
        {
            fs::set_permissions(path, Permissions::from_mode(mode)).unwrap();
            assert!(load(&file, &trust).unwrap_err().contains("others can read"), "{mode:o}");
            fs::set_permissions(path, Permissions::from_mode(back)).unwrap();
        }
        assert!(load(&file, &trust).is_ok());
        let link = file.with_file_name("link.pem");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(load(&link, &trust).is_err());
    }

    #[test]
    fn a_key_the_app_does_not_carry_signs_nothing() {
        let folder = Folder::new("foreign");
        let file = folder.0.join("keys").join(RELEASE);
        make(&file).unwrap();
        assert!(load(&file, &Trust::ours()).unwrap_err().contains("does not carry"));
        // What is in the file is not repeated.
        fs::write(&file, "-----BEGIN PRIVATE KEY-----\nc2VjcmV0\n-----END PRIVATE KEY-----\n").unwrap();
        let why = load(&file, &Trust::ours()).unwrap_err();
        assert!(why.contains("no Ed25519 key") && !why.contains("c2VjcmV0"), "{why}");
    }
}
