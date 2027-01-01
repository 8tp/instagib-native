//! By what a copy of the app is known again: which build it is, whether all of it is there, and on a Mac
//! which one of several it is.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::home::{BUNDLE, PROGRAM};
use crate::{disk, hex};

/// The apps that a change of versions is about, a line each. Only on a Mac.
const APPS: &str = "apps";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seal {
    /// The SHA-256 of the program.
    pub program: String,
    /// On a Mac, where the app goes as a whole: the same of everything in it, with the names and of what may be run.
    #[serde(default)]
    pub whole: String,
}

impl Seal {
    /// Of the app in this folder.
    pub fn of(app: &Path) -> io::Result<Seal> {
        let program = sum(&app.join(PROGRAM))?;
        let mut whole = String::new();
        if BUNDLE {
            let mut all = Sha256::new();
            list(app, &app.join(PROGRAM), &mut all)?;
            whole = hex::write(&all.finalize());
        }
        Ok(Seal { program, whole })
    }

    /// Whether the app in this folder is that one, with nothing missing.
    pub fn is_on(&self, app: &Path) -> bool {
        Seal::of(app).is_ok_and(|seal| seal == *self)
    }

    /// Whether this file is its program.
    pub fn is_of(&self, program: &Path) -> bool {
        sum(program).is_ok_and(|sum| sum == self.program)
    }
}

fn sum(file: &Path) -> io::Result<String> {
    Ok(hex::write(&Sha256::digest(disk::read(file)?)))
}

/// Of the program, which is nearly all there is, the name will do: it has a sum of its own.
fn list(folder: &Path, program: &Path, all: &mut Sha256) -> io::Result<()> {
    let mut names: Vec<_> = fs::read_dir(folder)?.map(|entry| Ok(entry?.file_name())).collect::<io::Result<_>>()?;
    names.sort();
    for name in names {
        let path = folder.join(&name);
        let about = fs::symlink_metadata(&path)?;
        all.update(name.as_encoded_bytes());
        if about.is_dir() {
            all.update(b"/\0");
            list(&path, program, all)?;
            all.update(b"\0");
        } else if about.is_symlink() {
            all.update(b">");
            all.update(fs::read_link(&path)?.as_os_str().as_encoded_bytes());
            all.update(b"\0");
        } else {
            let inside = if path == program { String::new() } else { sum(&path)? };
            all.update(format!("\0{inside}{}\0", if runs(&about) { "x" } else { "" }));
        }
    }
    Ok(())
}

/// Without that right it is no program, whatever is in it.
#[cfg(unix)]
fn runs(about: &fs::Metadata) -> bool {
    std::os::unix::fs::PermissionsExt::mode(&about.permissions()) & 0o100 != 0
}

#[cfg(not(unix))]
fn runs(_: &fs::Metadata) -> bool {
    true
}

/// Which app it is, whatever it is called and wherever on its disk somebody has put it. A copy is another one.
#[cfg(target_os = "macos")]
fn number(app: &Path) -> io::Result<String> {
    use std::os::macos::fs::MetadataExt;
    let about = fs::symlink_metadata(app)?;
    Ok(format!("{} {}.{:09}", about.st_ino(), about.st_birthtime(), about.st_birthtime_nsec()))
}

/// Elsewhere what belongs to an app lies in its folder, and goes with it.
#[cfg(not(target_os = "macos"))]
fn number(_: &Path) -> io::Result<String> {
    Err(ErrorKind::Unsupported.into())
}

fn numbers(staging: &Path) -> io::Result<Vec<String>> {
    match disk::read(&staging.join(APPS)) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).lines().map(String::from).collect()),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

/// What goes on in `staging` is about this app too.
pub fn is_about(staging: &Path, app: &Path) -> io::Result<()> {
    let (mut all, number) = (numbers(staging)?, number(app)?);
    if all.contains(&number) {
        return Ok(());
    }
    all.push(number);
    disk::write_whole(&staging.join(APPS), all.join("\n").as_bytes())
}

/// Whether it is. `None`: nothing has changed places yet, or not on this system. An error: nobody can say now.
pub fn knows(staging: &Path, app: &Path) -> io::Result<Option<bool>> {
    let all = numbers(staging)?;
    Ok(if all.is_empty() { None } else { Some(all.contains(&number(app)?)) })
}

/// Whether it is about another app for certain: one that was moved, and could not be followed while somebody was at
/// work there.
pub fn is_others(staging: &Path, app: &Path) -> bool {
    knows(staging, app).is_ok_and(|knows| knows == Some(false))
}

/// It begins with none.
pub fn begin(staging: &Path) -> io::Result<()> {
    match fs::remove_file(staging.join(APPS)) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, install};

    fn app(folder: &Folder, name: &str) -> std::path::PathBuf {
        let program = install(&folder.0, name, b"program");
        program.ancestors().nth(PROGRAM.split('/').count()).unwrap().into()
    }

    #[test]
    fn a_program_is_known_by_what_is_in_it() {
        let folder = Folder::new("seal");
        let (one, two) = (app(&folder, "one"), app(&folder, "two"));
        let seal = Seal::of(&one).unwrap();
        assert!(seal.is_on(&two));
        fs::write(two.join(PROGRAM), b"programs").unwrap();
        assert!(!seal.is_on(&two));
        fs::remove_file(one.join(PROGRAM)).unwrap();
        assert!(!seal.is_on(&one));
        assert_eq!(Seal::of(&one).unwrap_err().kind(), ErrorKind::NotFound);
    }

    /// An app with its program and without its list of contents opens, and is no app to macOS.
    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_that_something_is_missing_of_is_another() {
        let folder = Folder::new("seal-whole");
        let one = app(&folder, "one");
        let seal = Seal::of(&one).unwrap();
        let list = one.join("Contents/Info.plist");
        let text = fs::read(&list).unwrap();
        fs::remove_file(&list).unwrap();
        assert!(!seal.is_on(&one));
        // Too long, and as long as it was, which a disk that lost its power may leave.
        for other in [[&text[..], b"x"].concat(), vec![0; text.len()]] {
            fs::write(&list, other).unwrap();
            assert!(!seal.is_on(&one));
        }
        fs::write(&list, text).unwrap();
        assert!(seal.is_on(&one));
        let rights = |mode| {
            let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
            fs::set_permissions(one.join(PROGRAM), mode).unwrap();
        };
        rights(0o644);
        assert!(!seal.is_on(&one));
        rights(0o700);
        assert!(seal.is_on(&one));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_stays_the_same_wherever_it_goes() {
        let folder = Folder::new("apps");
        let staging = folder.0.join("staging");
        disk::private_folder(&staging).unwrap();
        let (one, two) = (app(&folder, "one"), app(&folder, "two"));
        assert_eq!(knows(&staging, &one).unwrap(), None);
        (0..2).for_each(|_| is_about(&staging, &one).unwrap());
        let knows = |app: &Path| knows(&staging, app).unwrap();
        assert_eq!((knows(&one), knows(&two)), (Some(true), Some(false)));
        assert_eq!(numbers(&staging).unwrap().len(), 1);
        let moved = folder.0.join("moved.app");
        fs::rename(&one, &moved).unwrap();
        disk::swap(&moved, &two).unwrap();
        assert_eq!((knows(&two), knows(&moved)), (Some(true), Some(false)));
        disk::copy_all(&two, &one).unwrap();
        assert_eq!(knows(&one), Some(false), "a copy");
        begin(&staging).unwrap();
        assert_eq!(knows(&two), None);
        fs::create_dir(staging.join(APPS)).unwrap();
        assert!(super::knows(&staging, &two).is_err());
    }
}
