//! Where the recordings are read from: a folder, or the program itself, if it was built for players. Such
//! a program says so once, and its own files then have paths that begin with [`ROOT`].

use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek};
use std::path::Path;
use std::sync::OnceLock;

/// What a file of the program holds, by its name as `recorded/music/menu.mp3`.
pub type Inside = fn(&str) -> Option<&'static [u8]>;

pub const ROOT: &str = "inside";

static INSIDE: OnceLock<Inside> = OnceLock::new();

/// Said once at the start, before anything is played.
pub fn inside(look: Inside) {
    let _ = INSIDE.set(look);
}

pub(crate) trait Source: Read + Seek + Send {}
impl<T: Read + Seek + Send> Source for T {}

fn within(path: &Path) -> Option<&'static [u8]> {
    let parts = path.strip_prefix(ROOT).ok()?.iter().map(|p| p.to_str());
    INSIDE.get()?(&parts.collect::<Option<Vec<_>>>()?.join("/"))
}

pub(crate) fn is_folder(path: &Path) -> bool {
    path.is_dir() || INSIDE.get().is_some() && path.starts_with(ROOT)
}

pub(crate) fn is_file(path: &Path) -> bool {
    within(path).is_some() || path.is_file()
}

pub(crate) fn open(path: &Path) -> io::Result<Box<dyn Source>> {
    match within(path) {
        Some(bytes) => Ok(Box::new(Cursor::new(bytes))),
        None => Ok(Box::new(BufReader::new(File::open(path)?))),
    }
}

pub(crate) fn read(path: &Path) -> io::Result<Vec<u8>> {
    within(path).map_or_else(|| std::fs::read(path), |bytes| Ok(bytes.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_has_its_files_in_itself() {
        inside(|name| (name == "recorded/music/menu.mp3").then_some(b"song"));
        let file = Path::new(ROOT).join("recorded").join("music").join("menu.mp3");
        assert!(is_file(&file) && !is_file(&file.with_extension("ogg")) && is_folder(Path::new("inside/recorded")));
        assert_eq!(read(&file).unwrap(), b"song");
        let mut all = Vec::new();
        open(&file).unwrap().read_to_end(&mut all).unwrap();
        assert_eq!(all, b"song");
        assert!(open(Path::new("inside/recorded/none.mp3")).is_err() && !is_folder(Path::new("recorded")));
    }
}
