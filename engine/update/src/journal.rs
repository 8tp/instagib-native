//! What is going on beside the app while one version takes over from another. Every step is written
//! down before it is taken, so that whoever is started next can go on or go back.
//!
//! As long as it is there, everything else that the way back needs stays as well: `swap::clear` sees to
//! that. And it goes at two moments only: when the new version has shown that it runs, or when the old one
//! is whole in its place. Whoever cannot tell touches nothing and asks again later.
//!
//! The old version writes it and the new one reads it, and the other way round: what is in here
//! may be added to and never changes its meaning.
//!
//! What is counted on the way stands in a file of its own, and nowhere else. That one is written over where it
//! stands, which goes also when no new file can be made and no name changed: otherwise a version that dies each
//! time would be counted as never started, and stay for ever.

use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::home::PROGRAM;
use crate::known::Seal;
use crate::names::SAYS;
use crate::{Version, disk, hex, unpack};

const NAME: &str = "journal.json";
/// Files of no use but the room they take. On a full disk some go whenever something has to be written here:
/// a version that never starts is counted, and the way back begins, without room that somebody else has to
/// make first. The disk of a Mac makes not even a small file with less than a megabyte and a bit to spare,
/// and writes over an old one in another place while it keeps an earlier state of itself. There are four such
/// moments: two starts, the order to go back and the way itself.
const ROOM: &str = "room";
const PIECES: u32 = 8;
const PIECE: usize = 1 << 20;
/// How far it came, twice: the older one of the two is written over, so that one of them is whole when the
/// power goes.
const COUNT: &str = "count";
/// Each of them lies in a part of the disk of its own.
const APART: u64 = 4096;
const LONG: usize = 64;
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// The files change places, or have, and the new version has yet to show that it runs. Which program
    /// starts says how far it came: it is the last to move.
    #[default]
    Swapping,
    /// The new version does not run here. The old one comes back, the program last again.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Journal {
    pub from: Build,
    pub to: Build,
    /// Of the old version: whatever else lies where it should wait is not taken for it.
    pub seal: Seal,
    /// What the new version brought, by name, the program last. Empty where the app is one folder.
    pub files: Vec<String>,
    /// Those of them the old one did not have. Never the program.
    pub added: Vec<String>,
    // What is counted, and written by `note`.
    #[serde(skip)]
    pub state: State,
    /// Of the new version, without the ones that went well.
    #[serde(skip)]
    pub starts: u32,
    /// The new version has gone round for the first time.
    #[serde(skip)]
    pub shown: bool,
    /// How often the way back was started.
    #[serde(skip)]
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
        // What cannot be read now counts as nothing, but `count_undo` does not go by that.
        count(staging).unwrap_or_default().1.tell(&mut journal);
        if journal.is_in_order() { Ok(journal) } else { Err(odd("nobody wrote it like this".into())) }
    }

    fn is_in_order(&self) -> bool {
        let known = [&self.from, &self.to].iter().all(|b| b.version.parse::<Version>().is_ok());
        // What was added goes on the way back.
        let keeps_program = !self.added.iter().any(|name| name == PROGRAM);
        known && keeps_program && self.files.iter().chain(&self.added).all(|name| unpack::stays_inside(name))
    }

    /// Whether nothing was begun here for that long.
    pub fn is_older(staging: &Path, than: Duration) -> bool {
        let begun = std::fs::symlink_metadata(staging.join(NAME)).and_then(|about| about.modified());
        begun.is_ok_and(|begun| begun.elapsed().is_ok_and(|long| long > than))
    }

    pub fn is_over(staging: &Path) -> bool {
        matches!(Journal::find(staging), Ok(None))
    }

    /// Once, before the first file moves.
    pub fn write(&self, staging: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        with_room(staging, || disk::write_whole(&staging.join(NAME), &bytes))
    }

    /// What was counted. False: it could not be written down, and whoever reads it next knows nothing of it.
    pub fn note(&self, staging: &Path) -> bool {
        let done = with_room(staging, || {
            let Ok((turn, _)) = count(staging) else {
                // Written over by a wrong number, it would say what it said before. A new one says this.
                return disk::write_whole(&staging.join(COUNT), &file(1, &Count::of(self).line(1)));
            };
            let line = Count::of(self).line(turn + 1);
            let over = || {
                let mut there = std::fs::File::options().write(true).open(staging.join(COUNT))?;
                there.seek(SeekFrom::Start((turn + 1) % 2 * APART))?;
                there.write_all(line.as_bytes())?;
                there.sync_all()
            };
            match disk::patiently(over) {
                // Somebody took it away.
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    disk::write_whole(&staging.join(COUNT), &file(turn + 1, &line))
                }
                done => done,
            }
        });
        done.inspect_err(|e| eprintln!("{SAYS}: what is counted: {e}")).is_ok()
    }

    /// Before the way back is started: one that dies each time must not keep the app shut for ever. False: it
    /// was tried often enough, or nobody knows how often, or nobody would know that it was. Whoever then cannot
    /// even start it says so by `uncount_undo`.
    pub fn count_undo(&mut self, staging: &Path) -> bool {
        if self.undos >= MOST_UNDOS || count(staging).is_err() {
            return false;
        }
        self.undos += 1;
        let done = self.note(staging);
        if !done {
            self.undos -= 1;
        }
        done
    }

    /// It was not started, or came back and said why not: a virus scanner may hold the program or what is to change
    /// for the first three times, or another copy of the app, and not for ever.
    pub fn uncount_undo(&mut self, staging: &Path) {
        self.undos = self.undos.saturating_sub(1);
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

/// How far it came.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Count {
    state: State,
    starts: u32,
    shown: bool,
    undos: u32,
}

impl Count {
    fn of(journal: &Journal) -> Count {
        let Journal { state, starts, shown, undos, .. } = *journal;
        Count { state, starts, shown, undos }
    }

    fn tell(self, journal: &mut Journal) {
        (journal.state, journal.starts) = (self.state, self.starts);
        (journal.shown, journal.undos) = (self.shown, self.undos);
    }

    /// `turn`: of all that were written here, the one with the highest number counts.
    fn line(self, turn: u64) -> String {
        let (failed, shown) = (u8::from(self.state == State::Failed), u8::from(self.shown));
        let words = format!("{turn} {failed} {} {shown} {}", self.starts.min(99), self.undos.min(99));
        format!("{:<1$}\n", format!("{words} {}", check(&words)), LONG - 1)
    }

    fn read(line: &[u8]) -> Option<(u64, Count)> {
        let (words, sum) = std::str::from_utf8(line).ok()?.trim_end().rsplit_once(' ')?;
        let mut all = words.split(' ').map(|word| word.parse::<u64>().ok());
        let mut next = || all.next().flatten();
        let (turn, failed, starts, shown, undos) = (next()?, next()?, next()? as u32, next()?, next()? as u32);
        let state = if failed == 1 { State::Failed } else { State::Swapping };
        (check(words) == sum).then_some((turn, Count { state, starts, shown: shown == 1, undos }))
    }
}

fn check(words: &str) -> String {
    hex::write(&Sha256::digest(words)[..8])
}

/// The number of the last one, and what it says. Without any, nothing has happened yet. An error: there is
/// something, and nobody knows what.
fn count(staging: &Path) -> io::Result<(u64, Count)> {
    let bytes = match disk::read(&staging.join(COUNT)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        found => found.unwrap_or_default(),
    };
    let at = |place: usize| Count::read(bytes.get(place..place + LONG)?);
    Ok([at(0), at(APART as usize)].into_iter().flatten().max_by_key(|(turn, _)| *turn).unwrap_or_default())
}

/// A whole file, for the first of them.
fn file(turn: u64, line: &str) -> Vec<u8> {
    let mut bytes = vec![b' '; APART as usize + LONG];
    bytes[(turn % 2 * APART) as usize..][..LONG].copy_from_slice(line.as_bytes());
    bytes
}

/// On a full disk it takes from what was kept for this.
fn with_room(staging: &Path, what: impl Fn() -> io::Result<()>) -> io::Result<()> {
    loop {
        match what() {
            Err(e) if disk::is_full(&e) && give_room(staging) => {}
            done => return done,
        }
    }
}

/// Puts those files there while there is room.
pub fn keep_room(staging: &Path) -> io::Result<()> {
    disk::write_whole(&staging.join(COUNT), &file(0, &Count::default().line(0)))?;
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
        "seal":{"program":"ab"},"helper":"h","files":["b/c.txt","a"],"added":[],"mood":["good"]}"#;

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
        let journal = journal.unwrap();
        journal.write(&folder.0).unwrap();
        let again = find(&folder.0).unwrap();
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
        assert!(!journal.count_undo(&folder.0) && find(&folder.0).unwrap().is_stuck());
    }

    /// What is counted may become less again, and that counts as much.
    #[test]
    fn the_last_count_is_the_one_that_counts() {
        let (folder, journal) = with("journal-count", TEXT);
        let mut journal = journal.unwrap();
        assert_eq!((journal.state, journal.starts, journal.undos), (State::Swapping, 0, 0));
        // Without room kept there is no such file yet.
        for (starts, state, shown) in [
            (1, State::Swapping, false),
            (0, State::Swapping, false),
            (2, State::Failed, true),
            (0, State::Failed, true),
        ] {
            (journal.starts, journal.state, journal.shown) = (starts, state, shown);
            assert!(journal.note(&folder.0));
            assert_eq!(find(&folder.0).as_ref(), Some(&journal));
        }
        journal.count_undo(&folder.0);
        journal.uncount_undo(&folder.0);
        assert_eq!(find(&folder.0).unwrap().undos, 0);
        keep_room(&folder.0).unwrap();
        assert_eq!(count(&folder.0).unwrap(), (0, Count::default()), "another change of versions");
    }

    /// The power goes while it is written: the one before is still there.
    #[test]
    fn half_a_count_is_none() {
        let (folder, journal) = with("journal-torn", TEXT);
        let mut journal = journal.unwrap();
        keep_room(&folder.0).unwrap();
        for starts in 1..6 {
            journal.starts = starts;
            assert!(journal.note(&folder.0));
            let whole = disk::read(&folder.0.join(COUNT)).unwrap();
            let mut torn = whole.clone();
            let place = u64::from(starts) % 2 * APART;
            torn[place as usize + 4] ^= 1;
            std::fs::write(folder.0.join(COUNT), &torn).unwrap();
            assert_eq!(find(&folder.0).unwrap().starts, starts - 1);
            std::fs::write(folder.0.join(COUNT), &whole).unwrap();
        }
        std::fs::write(folder.0.join(COUNT), "2").unwrap();
        assert_eq!(count(&folder.0).unwrap().1, Count::default());
        assert!(journal.note(&folder.0), "and it goes on from there");
    }

    /// Nobody starts a way back that nobody could count: it might die each time, and no app would open.
    #[test]
    fn a_way_back_that_cannot_be_counted_is_not_begun() {
        let (folder, journal) = with("journal-uncounted", TEXT);
        let mut journal = journal.unwrap();
        std::fs::create_dir(folder.0.join(COUNT)).unwrap();
        assert!(!journal.count_undo(&folder.0) && !journal.is_stuck());
        std::fs::remove_dir(folder.0.join(COUNT)).unwrap();
        assert!(journal.count_undo(&folder.0));
    }

    /// Nobody can read for a moment how far it came, and it can be written all the same. By a number from before
    /// it would say what it said, and the way back would be tried without end.
    #[cfg(unix)]
    #[test]
    fn a_count_that_cannot_be_read_now_begins_again() {
        use std::os::unix::fs::PermissionsExt;
        let (folder, _) = with("journal-unread", TEXT);
        keep_room(&folder.0).unwrap();
        let path = folder.0.join(COUNT);
        let set = |mode| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        for starts in 1..=3 {
            let mut journal = find(&folder.0).unwrap();
            journal.starts = starts;
            assert!(journal.note(&folder.0));
        }
        set(0o200);
        if std::fs::read(&path).is_ok() {
            return; // The superuser reads it all the same.
        }
        let mut journal = find(&folder.0).unwrap();
        assert!(!journal.count_undo(&folder.0), "nobody knows how often it was");
        journal.starts = 2;
        assert!(journal.note(&folder.0));
        assert_eq!(find(&folder.0).unwrap().starts, 2);
        assert!((0..MOST_UNDOS).all(|_| journal.count_undo(&folder.0)) && find(&folder.0).unwrap().is_stuck());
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
