//! The way up, which is the owner's. Where packages lie is not decided here, and nothing in this
//! repository uploads anything by itself: recordings are in every package, and those may lie in no
//! place that nobody has thought about.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Failure, keys};

/// How long anybody between us and the player may keep a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Its name is never used for another one.
    ForEver,
    /// It is the one that changes.
    Not,
}

impl Keep {
    fn header(self) -> &'static str {
        match self {
            Keep::ForEver => "public, max-age=31536000, immutable",
            Keep::Not => "no-store",
        }
    }
}

pub trait Outside {
    /// Puts a file into the channel's folder on the server.
    fn put(&self, file: &Path, path: &str, keep: Keep) -> Result<(), Failure>;
}

/// A program the owner has written for their server and keeps outside of the repository. It is called
/// as `upload FILE PATH CACHE` for one file at a time: where it is here, where it belongs below the
/// address in `engine/update/src/names.rs`, and the `cache-control` it is to have there.
pub struct Upload {
    program: PathBuf,
    folder: String,
}

impl Upload {
    pub fn place() -> Result<PathBuf, Failure> {
        Ok(keys::folder()?.join("upload"))
    }

    pub fn new(program: PathBuf, folder: &str) -> Result<Upload, Failure> {
        if !program.exists() {
            let place = program.display();
            return Err(format!("nobody has said yet where packages lie: {place} is not there. docs/RELEASES.md"));
        }
        // It sees everything before players do.
        keys::is_private(&program)?;
        Ok(Upload { program, folder: folder.into() })
    }
}

impl Outside for Upload {
    fn put(&self, file: &Path, path: &str, keep: Keep) -> Result<(), Failure> {
        let mut command = Command::new(&self.program);
        command.arg(file).arg(format!("{}/{path}", self.folder)).arg(keep.header());
        let done = command.output().map_err(|e| format!("{}: {e}", self.program.display()))?;
        if done.status.success() {
            return Ok(());
        }
        let said = [done.stdout, done.stderr].concat();
        let said = String::from_utf8_lossy(&said);
        let last: Vec<&str> = said.lines().filter(|l| !l.trim().is_empty()).collect();
        Err(format!("{path}: {}", last[last.len().saturating_sub(6)..].join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use std::fs::{self, Permissions};
    use std::os::unix::fs::PermissionsExt;

    use super::*;
    use crate::Scratch;

    #[test]
    fn a_file_goes_where_the_owner_says_and_else_nowhere() {
        let scratch = Scratch::new("upload").unwrap();
        let program = scratch.0.join("upload");
        assert!(Upload::new(program.clone(), "app").err().unwrap().contains("nobody has said yet"));

        let heard = scratch.0.join("heard");
        let text =
            format!("#!/bin/sh\n[ \"$3\" = no-store ] && echo full && exit 1\necho \"$@\" >> '{}'\n", heard.display());
        fs::write(&program, text).unwrap();
        fs::set_permissions(&program, Permissions::from_mode(0o755)).unwrap();
        assert!(Upload::new(program.clone(), "app").err().unwrap().contains("others can read"));
        fs::set_permissions(&program, Permissions::from_mode(0o700)).unwrap();
        let upload = Upload::new(program, "app").unwrap();
        upload.put(Path::new("/here/a.zip"), "0.1.0-abcdef1/a.zip", Keep::ForEver).unwrap();
        let said = fs::read_to_string(heard).unwrap();
        assert_eq!(said, "/here/a.zip app/0.1.0-abcdef1/a.zip public, max-age=31536000, immutable\n");
        assert_eq!(upload.put(Path::new("/here/c"), "channel.json", Keep::Not).unwrap_err(), "channel.json: full");
    }
}
