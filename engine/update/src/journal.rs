//! What is going on beside the app while one version takes over from another. Every step is written
//! down before it is taken, so that whoever is started next can go on or go back.
//!
//! The old version writes it and the new one reads it, and the other way round: what is in here
//! may be added to and never changes its meaning.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Version, disk, unpack};

const NAME: &str = "journal.json";
/// Files of no use but the room they take. On a full disk some go each time the journal has to be written:
/// a version that never starts is counted, and the way back begins, without room that somebody else has to
/// make first. The disk of a Mac makes not even a small file with less than a megabyte and a bit to spare,
/// and there are four such moments: two starts, the order to go back and the way itself.
const ROOM: &str = "room";
const PIECES: u32 = 8;
const PIECE: usize = 1 << 20;
/// So many starts may end before anybody has seen a picture.
pub const MOST_STARTS: u32 = 2;
/// So often the way back is tried. It may be damaged, or a virus scanner may end it each time.
const MOST_UNDOS: u32 = 3;

/// One build of the app.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Build {
    pub version: String,
    /// The commit.
    pub build: String,
}

impl Build {
    pub fn new(version: Version, build: &str) -> Build {
        Build { version: version.to_string(), build: build.into() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    /// The files change places. Which program starts says how far it came: it is the last to move.
    Swapping,
    /// The new version is in place and has yet to show that it runs.
    Trial,
    /// It said itself that it cannot run.
    Failed,
    /// The files change back, the program last again.
    Undoing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub from: Build,
    pub to: Build,
    pub state: State,
    /// Of the new version, without the ones that went well.
    pub starts: u32,
    /// The new version has shown its first picture.
    pub shown: bool,
    /// The old version's own program, which knows the way back.
    pub helper: PathBuf,
    /// What the new version brought, by name, the program last. Empty where the app is one folder.
    pub files: Vec<String>,
    /// Those of them the old one did not have.
    pub added: Vec<String>,
    /// The way back was tried and there is none, so nobody tries it again.
    #[serde(default)]
    pub stuck: bool,
    /// How often the way back was started.
    #[serde(default)]
    pub undos: u32,
    /// Of a later version, handed on as it came.
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}

impl Journal {
    /// `None`: nothing is going on. A file that cannot be read is as good as none, since every
    /// program that can be in its place by now is a whole one. So is one that somebody else has put
    /// there: it names a program to start, and files to move and to remove.
    pub fn read(staging: &Path) -> Option<Journal> {
        let file = staging.join(NAME);
        if !disk::is_mine(staging) || !disk::is_mine(&file) {
            return None;
        }
        serde_json::from_slice(&disk::read(&file).ok()?).ok().filter(Journal::is_in_order)
    }

    fn is_in_order(&self) -> bool {
        let known = [&self.from, &self.to].iter().all(|b| b.version.parse::<Version>().is_ok());
        known && self.files.iter().chain(&self.added).all(|name| unpack::stays_inside(name))
    }

    /// Whoever cannot read it does not know that. While a file is written again, Windows may say for a
    /// moment that there is none: only one that stays away is.
    pub fn is_over(staging: &Path) -> bool {
        let looks = if cfg!(windows) { 5 } else { 1 };
        (0..looks).all(|look| {
            if look > 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
            matches!(staging.join(NAME).try_exists(), Ok(false))
        })
    }

    pub fn write(&self, staging: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        loop {
            match disk::write_whole(&staging.join(NAME), &bytes) {
                Err(e) if !give_room(staging) => return Err(e),
                Err(_) => {}
                Ok(()) => return disk::sync_folder(staging),
            }
        }
    }

    pub fn set(&mut self, state: State, staging: &Path) -> io::Result<()> {
        self.state = state;
        self.write(staging)
    }

    /// Before the way back is started: one that dies each time must not keep the app shut for ever.
    pub fn count_undo(&mut self, staging: &Path) -> io::Result<()> {
        if self.undos >= MOST_UNDOS {
            return Err(io::Error::other("it was tried often enough"));
        }
        self.undos += 1;
        self.write(staging)
    }

    /// With this, whatever was going on is over.
    pub fn end(staging: &Path) -> io::Result<()> {
        match disk::patiently(|| std::fs::remove_file(staging.join(NAME))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => disk::sync_folder(staging),
        }
    }
}

/// Puts those files there while there is room.
pub fn keep_room(staging: &Path) -> io::Result<()> {
    let room = staging.join(ROOM);
    std::fs::create_dir_all(&room)?;
    (0..PIECES).try_for_each(|n| {
        // Nothing that a disk could make smaller.
        let mut piece = vec![0; PIECE];
        getrandom::fill(&mut piece).map_err(io::Error::other)?;
        disk::write_whole(&room.join(n.to_string()), &piece)
    })
}

/// Takes one away. False: there is none left.
fn give_room(staging: &Path) -> bool {
    let room = staging.join(ROOM);
    let mut all = std::fs::read_dir(&room).into_iter().flatten().flatten();
    let gone = all.any(|piece| std::fs::remove_file(piece.path()).is_ok());
    // The disk of a Mac gives back what was removed once that is written down.
    gone && disk::sync_folder(&room).is_ok()
}

/// All of it, for what else has to be written on the way back.
pub fn give_all_room(staging: &Path) {
    while give_room(staging) {}
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

    use super::*;
    use crate::testing::Folder;

    const TEXT: &str = r#"{"from":{"version":"0.0.2","build":"abcdef1"},"to":{"version":"0.0.3","build":"abcdef2","os":1},
        "state":"trial","starts":1,"shown":false,"helper":"h","files":["b/c.txt","a"],"added":[],"mood":["good"]}"#;

    fn with(name: &str, text: &str) -> (Folder, Option<Journal>) {
        let folder = Folder::new(name);
        disk::private_folder(&folder.0).unwrap();
        disk::write_whole(&folder.0.join(NAME), text.as_bytes()).unwrap();
        let read = Journal::read(&folder.0);
        (folder, read)
    }

    #[test]
    fn what_a_later_version_adds_is_handed_on() {
        assert_eq!(Journal::read(&Folder::new("journal-none").0), None);
        let (folder, journal) = with("journal", TEXT);
        let mut journal = journal.unwrap();
        journal.starts += 1;
        journal.set(State::Failed, &folder.0).unwrap();
        let again = Journal::read(&folder.0).unwrap();
        assert_eq!((again.starts, again.state, again.more.get("mood").is_some()), (2, State::Failed, true));
        assert_eq!(again, journal);
        Journal::end(&folder.0).unwrap();
        assert_eq!(Journal::read(&folder.0), None);
        assert!(Journal::end(&folder.0).is_ok());
    }

    /// The helper looks for it while the new version writes it: taken for over, a good version would be
    /// thrown out again.
    #[test]
    fn one_that_is_being_written_is_not_over() {
        let (folder, journal) = with("journal-writes", TEXT);
        let (journal, done) = (journal.unwrap(), AtomicBool::new(false));
        let mut looks = 0;
        std::thread::scope(|s| {
            let writer = s.spawn(|| (0..400).for_each(|_| journal.write(&folder.0).unwrap()));
            // As a virus scanner or an indexer has it open, for a moment each time.
            for _ in 0..2 {
                s.spawn(|| {
                    while !done.load(Relaxed) {
                        let _held = std::fs::File::open(folder.0.join(NAME));
                        std::thread::sleep(Duration::from_micros(300));
                    }
                });
            }
            while !writer.is_finished() {
                looks += 1;
                let _ = Journal::read(&folder.0);
                assert!(!Journal::is_over(&folder.0), "after {looks} looks");
            }
            done.store(true, Relaxed);
        });
        Journal::end(&folder.0).unwrap();
        assert!(Journal::is_over(&folder.0));
    }

    #[test]
    fn a_name_that_leads_out_of_the_app_is_not_followed() {
        for (from, to) in [
            ("b/c.txt", "../c.txt"),
            ("b/c.txt", "/c.txt"),
            ("b/c.txt", "b//c.txt"),
            ("b/c.txt", "C:c.txt"),
            (r#""added":[]"#, r#""added":["b/../../c"]"#),
            ("0.0.2", "../../0.0.2"),
            ("0.0.3", "0.0.3/.."),
        ] {
            assert!(TEXT.contains(from));
            assert_eq!(with("journal-names", &TEXT.replace(from, to)).1, None, "{to}");
        }
    }

    /// Whoever may write there could name a program of theirs.
    #[cfg(unix)]
    #[test]
    fn one_that_others_could_have_written_is_none() {
        use std::os::unix::fs::PermissionsExt;
        let (folder, journal) = with("journal-rights", TEXT);
        assert!(journal.is_some());
        let file = folder.0.join(NAME);
        for (path, mode, back) in [(&folder.0, 0o777, 0o700), (&folder.0, 0o720, 0o700), (&file, 0o606, 0o600)] {
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(Journal::read(&folder.0), None, "{mode:o}");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(back)).unwrap();
        }
        assert_eq!(Journal::read(&folder.0), journal);
        let real = folder.0.join("real.json");
        std::fs::rename(&file, &real).unwrap();
        std::os::unix::fs::symlink(&real, &file).unwrap();
        assert_eq!(Journal::read(&folder.0), None, "a link");
    }
}
