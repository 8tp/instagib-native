//! What is going on beside the app while one version takes over from another. Every step is written
//! down before it is taken, so that whoever is started next can go on or go back.
//!
//! As long as it is there, everything else that the way back needs stays as well: `swap::clear` sees to
//! that. And it goes at two moments only: when the new version has shown that it runs, or when the old one
//! is whole in its place. Whoever cannot tell touches nothing and asks again later.
//!
//! The old version writes it and the new one reads it, and the other way round: what is in here
//! may be added to and never changes its meaning.

use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::home::PROGRAM;
use crate::names::SAYS;
use crate::{Version, disk, unpack};

const NAME: &str = "journal.json";
/// Files of no use but the room they take. On a full disk some go each time the journal has to be written:
/// a version that never starts is counted, and the way back begins, without room that somebody else has to
/// make first. The disk of a Mac makes not even a small file with less than a megabyte and a bit to spare,
/// and there are four such moments: two starts, the order to go back and the way itself.
const ROOM: &str = "room";
const PIECES: u32 = 8;
const PIECE: usize = 1 << 20;
/// A file of one figure: how many starts there were. It is written over where it stands, which goes also when
/// no new file can be made and no name changed: otherwise a version that dies each time would be counted as
/// never started, and stay for ever.
const STARTS: &str = "starts";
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
    /// The files change places, or have, and the new version has yet to show that it runs. Which program
    /// starts says how far it came: it is the last to move.
    #[serde(alias = "trial")]
    Swapping,
    /// The new version does not run here. The old one comes back, the program last again.
    #[serde(alias = "undoing")]
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub from: Build,
    pub to: Build,
    pub state: State,
    /// Of the new version, without the ones that went well.
    pub starts: u32,
    /// The new version has gone round for the first time.
    pub shown: bool,
    /// What the new version brought, by name, the program last. Empty where the app is one folder.
    pub files: Vec<String>,
    /// Those of them the old one did not have. Never the program.
    pub added: Vec<String>,
    /// How often the way back was started.
    #[serde(default)]
    pub undos: u32,
    /// Of a later version, handed on as it came.
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}

impl Journal {
    /// `None`: nothing is going on, and that is certain. An error of the kind `InvalidData` is a journal that
    /// nobody believes. It is damaged, or somebody else could have written it, and it names files to move and
    /// to remove. After any other error nobody knows what is going on.
    pub fn find(staging: &Path) -> io::Result<Option<Journal>> {
        // While a file is written again, Windows may say for a moment that there is none: only one that
        // stays away is.
        let looks = if cfg!(windows) && staging.exists() { 5 } else { 1 };
        for look in 0..looks {
            if look > 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
            match Journal::read(staging) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                found => return found.map(Some),
            }
        }
        Ok(None)
    }

    fn read(staging: &Path) -> io::Result<Journal> {
        let file = staging.join(NAME);
        let odd = |why: String| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {why}", file.display()));
        if !disk::is_mine(&file)? || !disk::is_mine(staging)? {
            return Err(odd("others could have written it".into()));
        }
        let mut journal: Journal = serde_json::from_slice(&disk::read(&file)?).map_err(|e| odd(e.to_string()))?;
        journal.starts = journal.starts.max(counted(staging));
        if journal.is_in_order() { Ok(journal) } else { Err(odd("nobody wrote it like this".into())) }
    }

    fn is_in_order(&self) -> bool {
        let known = [&self.from, &self.to].iter().all(|b| b.version.parse::<Version>().is_ok());
        // What was added goes on the way back.
        let keeps_program = !self.added.iter().any(|name| name == PROGRAM);
        known && keeps_program && self.files.iter().chain(&self.added).all(|name| unpack::stays_inside(name))
    }

    pub fn is_over(staging: &Path) -> bool {
        matches!(Journal::find(staging), Ok(None))
    }

    pub fn write(&self, staging: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        loop {
            match disk::write_whole(&staging.join(NAME), &bytes) {
                Err(e) if disk::is_full(&e) && give_room(staging) => {}
                done => return done,
            }
        }
    }

    /// The same for whoever goes on without it all the same. The number of starts is kept in any case.
    pub fn note(&self, staging: &Path) {
        let done = self.write(staging);
        if let Err(e) = &done {
            eprintln!("{SAYS}: the journal: {e}");
        }
        if done.is_ok() && counted(staging) == 0 {
            return;
        }
        // One that has failed is done with, as if it had been started often enough.
        let starts = if self.state == State::Failed { self.starts.max(MOST_STARTS) } else { self.starts };
        if let Err(e) = count(staging, starts) {
            eprintln!("{SAYS}: the starts: {e}");
        }
    }

    /// Before the way back is started: one that dies each time must not keep the app shut for ever. False: it
    /// was tried often enough. A disk that takes no note of it is no reason to stay with a version that does
    /// not run. Whoever then cannot even start it says so by `uncount_undo`.
    pub fn count_undo(&mut self, staging: &Path) -> bool {
        let may_go = self.undos < MOST_UNDOS;
        if may_go {
            self.undos += 1;
            self.note(staging);
        }
        may_go
    }

    /// It was not started: a virus scanner may hold the program for the first three times, and not for ever.
    pub fn uncount_undo(&mut self, staging: &Path) {
        self.undos = self.undos.saturating_sub(1);
        self.note(staging);
    }

    /// There is no way back, so nobody tries it again.
    pub fn has_no_way(&mut self, staging: &Path) {
        self.undos = MOST_UNDOS;
        self.note(staging);
    }

    pub fn is_stuck(&self) -> bool {
        self.undos >= MOST_UNDOS
    }

    /// With this, whatever was going on is over.
    pub fn end(staging: &Path) -> io::Result<()> {
        match disk::patiently(|| std::fs::remove_file(staging.join(NAME))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ if staging.exists() => disk::sync_folder(staging),
            _ => Ok(()),
        }
    }
}

/// 0 as long as the journal alone has always done.
fn counted(staging: &Path) -> u32 {
    let text = std::fs::read_to_string(staging.join(STARTS)).unwrap_or_default();
    text.trim().parse().unwrap_or(0)
}

fn count(staging: &Path, starts: u32) -> io::Result<()> {
    disk::patiently(|| {
        let mut file = std::fs::File::options().write(true).open(staging.join(STARTS))?;
        file.write_all(starts.min(9).to_string().as_bytes())?;
        file.sync_all()
    })
}

/// Puts those files there while there is room.
pub fn keep_room(staging: &Path) -> io::Result<()> {
    disk::write_whole(&staging.join(STARTS), b"0")?;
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

    /// `None`: there is one, and nobody believes it.
    fn find(folder: &Path) -> Option<Journal> {
        match Journal::find(folder) {
            Err(e) => assert_eq!(e.kind(), io::ErrorKind::InvalidData, "{e}"),
            Ok(found) => return Some(found.expect("there is one")),
        }
        None
    }

    fn with(name: &str, text: &str) -> (Folder, Option<Journal>) {
        let folder = Folder::new(name);
        disk::private_folder(&folder.0).unwrap();
        disk::write_whole(&folder.0.join(NAME), text.as_bytes()).unwrap();
        let found = find(&folder.0);
        (folder, found)
    }

    #[test]
    fn what_a_later_version_adds_is_handed_on() {
        assert_eq!(Journal::find(&Folder::new("journal-none").0).unwrap(), None);
        let (folder, journal) = with("journal", TEXT);
        let mut journal = journal.unwrap();
        assert_eq!(journal.state, State::Swapping);
        (journal.starts, journal.state) = (2, State::Failed);
        journal.write(&folder.0).unwrap();
        let again = find(&folder.0).unwrap();
        assert_eq!((again.starts, again.state), (2, State::Failed));
        assert!(["mood", "helper"].iter().all(|name| again.more.contains_key(*name)), "and of an earlier one");
        assert_eq!(again, journal);
        Journal::end(&folder.0).unwrap();
        assert_eq!(Journal::find(&folder.0).unwrap(), None);
        assert!(Journal::end(&folder.0).is_ok());
    }

    /// Whoever cannot read it now does not know that there is none, and not that it is damaged either.
    #[test]
    fn one_that_cannot_be_read_now_is_neither_over_nor_damaged() {
        let (folder, _) = with("journal-unclear", TEXT);
        let file = folder.0.join(NAME);
        std::fs::remove_file(&file).unwrap();
        // Whoever reads a folder as a file gets an error, for the superuser too.
        disk::private_folder(&file).unwrap();
        let why = Journal::find(&folder.0).unwrap_err();
        assert_ne!(why.kind(), io::ErrorKind::InvalidData, "{why}");
        assert!(!Journal::is_over(&folder.0));
        std::fs::remove_dir(&file).unwrap();
        assert!(Journal::is_over(&folder.0));
    }

    /// The room is for a disk that is full, and not for a file that somebody holds.
    #[test]
    fn only_a_full_disk_takes_from_the_room() {
        let (folder, journal) = with("journal-room", TEXT);
        keep_room(&folder.0).unwrap();
        let half = folder.0.join(NAME).with_extension("half");
        std::fs::create_dir(&half).unwrap();
        let mut journal = journal.unwrap();
        assert!(journal.write(&folder.0).is_err());
        assert_eq!(std::fs::read_dir(folder.0.join(ROOM)).unwrap().count(), PIECES as usize);
        // The way back is open all the same, and not for ever.
        assert!((0..MOST_UNDOS).all(|_| journal.count_undo(&folder.0)));
        assert!(!journal.count_undo(&folder.0) && journal.is_stuck());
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
            // What was added goes on the way back, and the program is never that.
            (r#""added":[]"#, &format!(r#""added":["{PROGRAM}"]"#)),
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
            assert_eq!(find(&folder.0), None, "{mode:o}");
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(back)).unwrap();
        }
        assert_eq!(find(&folder.0), journal);
        let real = folder.0.join("real.json");
        std::fs::rename(&file, &real).unwrap();
        std::os::unix::fs::symlink(&real, &file).unwrap();
        assert_eq!(find(&folder.0), None, "a link");
    }
}
