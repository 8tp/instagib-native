//! What is known from earlier starts. Nothing in this file is believed about a version: with a
//! package that waits here lies its signed channel, which is read again and must still count.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::channel::{self, Channel, Notes, Refusal};
use crate::names::SAYS;
use crate::trust::Trust;
use crate::web::Trouble;
use crate::{Version, disk, hex};

/// The same twice, written one after the other, so that one that is damaged costs nothing: whoever has
/// forgotten which channels there were can be shown an old one again.
const NAMES: [&str; 2] = ["state.json", "state.again.json"];
const MOST_GIVEN_UP: usize = 20;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Kept {
    /// The key of the last channel that counted, and the highest serial under that key.
    key: String,
    serial: u64,
    id: String,
    /// The channel whose package lies here whole, word for word.
    ready: Option<String>,
    /// Versions that did not start here.
    given_up: Vec<String>,
    /// The version that could not be put in place, and how often.
    failing: String,
    failures: u32,
    /// When the server last had something to say, in seconds since 1970.
    answered: u64,
    news: Option<News>,
}

impl Kept {
    fn read(bytes: &[u8]) -> serde_json::Result<Kept> {
        // A list of nothing would pass for one in which nothing is said.
        let all: serde_json::Map<_, _> = serde_json::from_slice(bytes)?;
        serde_json::from_value(all.into())
    }
}

/// What was new in a version, to be read once it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub version: Version,
    pub notes: Notes,
}

#[derive(Debug)]
pub struct Memory {
    folder: PathBuf,
    kept: Kept,
}

impl Memory {
    /// For whoever holds the lock of this folder: what is written here is written over. No file is a first
    /// start, and so are two that are damaged, or there would never be a new version again. One that cannot
    /// be read now is neither.
    pub fn open(folder: &Path) -> io::Result<Memory> {
        let mut kept = None;
        for name in NAMES {
            match disk::read(&folder.join(name)).map(|bytes| Kept::read(&bytes)) {
                Ok(Ok(whole)) => {
                    kept = Some(whole);
                    break;
                }
                Ok(Err(e)) => eprintln!("{SAYS}: {name} is damaged: {e}"),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        let mut memory = Memory { folder: folder.into(), kept: kept.unwrap_or_default() };
        if memory.kept.id.is_empty() {
            let mut id = [0; 16];
            // Without chance everybody without it is in one place, which is no harm.
            let _ = getrandom::fill(&mut id);
            memory.kept.id = hex::write(&id);
            let _ = memory.save();
        }
        Ok(memory)
    }

    pub fn id(&self) -> &str {
        &self.kept.id
    }

    /// Whether a channel of ours is the last word. Somebody may hand out one we have replaced
    /// since, with a version in it that has a hole, or sign one with a key they have stolen: the
    /// first of the spare key ends the key before it, whatever serials the thief has used up.
    fn open_channel(&self, bytes: &[u8], trust: &Trust) -> Result<Channel, Refusal> {
        let channel = channel::open(bytes, trust)?;
        let (rank, last) = (trust.rank(&channel.key), trust.rank(&self.kept.key));
        if rank < last {
            return Err(Refusal::Odd("its key has been replaced"));
        }
        if rank == last && channel.serial < self.kept.serial {
            return Err(Refusal::Odd("it is older than one seen before"));
        }
        Ok(channel)
    }

    /// A channel that has just come. One that is newer than all before counts only once that is written
    /// down: after the next start an older one would count again.
    pub fn take(&mut self, bytes: &[u8], trust: &Trust) -> Result<Channel, Trouble> {
        let channel = self.open_channel(bytes, trust)?;
        let last = (self.kept.key.clone(), self.kept.serial);
        (self.kept.key, self.kept.serial) = (channel.key.clone(), channel.serial);
        let answered = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let before = std::mem::replace(&mut self.kept.answered, answered);
        let is_known = last == (self.kept.key.clone(), self.kept.serial);
        match self.save() {
            Err(e) if !is_known => {
                ((self.kept.key, self.kept.serial), self.kept.answered) = (last, before);
                Err(Trouble::Disk(format!("what the server says cannot be written down: {e}")))
            }
            _ => Ok(channel),
        }
    }

    /// The channel whose package lies here, if it still counts.
    pub fn ready(&self, trust: &Trust) -> Option<Channel> {
        self.open_channel(self.kept.ready.as_ref()?.as_bytes(), trust).ok()
    }

    pub fn set_ready(&mut self, channel: Option<String>) -> io::Result<()> {
        if self.kept.ready == channel {
            return Ok(());
        }
        self.kept.ready = channel;
        self.save()
    }

    pub fn gave_up(&self, version: Version) -> bool {
        self.kept.given_up.contains(&version.to_string())
    }

    /// It is not tried again by itself, and what lies here of it is no use.
    pub fn give_up(&mut self, version: Version) -> io::Result<()> {
        if !self.gave_up(version) {
            self.kept.given_up.push(version.to_string());
            let over = self.kept.given_up.len().saturating_sub(MOST_GIVEN_UP);
            self.kept.given_up.drain(..over);
        }
        self.kept.ready = None;
        self.kept.news = None;
        self.save()
    }

    /// It is in its place, and says at its first start what is new.
    pub fn installed(&mut self, channel: &Channel) -> io::Result<()> {
        (self.kept.ready, self.kept.failures) = (None, 0);
        self.set_news(channel)
    }

    pub fn set_news(&mut self, channel: &Channel) -> io::Result<()> {
        let news = Some(News { version: channel.version, notes: channel.notes.clone() });
        if self.kept.news == news {
            return Ok(());
        }
        self.kept.news = news;
        self.save()
    }

    pub fn news(&self) -> Option<&News> {
        self.kept.news.as_ref()
    }

    pub fn count_failure(&mut self, version: Version) -> io::Result<()> {
        let version = version.to_string();
        if self.kept.failing != version {
            (self.kept.failing, self.kept.failures) = (version, 0);
        }
        self.kept.failures += 1;
        self.save()
    }

    /// After a few times the player is told to do it by hand.
    pub fn is_stuck(&self, version: Version) -> bool {
        self.kept.failures >= 3 && self.kept.failing == version.to_string()
    }

    pub fn answered(&self) -> Option<u64> {
        Some(self.kept.answered).filter(|&at| at > 0)
    }

    fn save(&self) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(&self.kept)?;
        NAMES.iter().try_for_each(|name| disk::write_whole(&self.folder.join(name), &bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Folder, Signer, written};

    fn channel(signer: &Signer, serial: u64) -> Vec<u8> {
        signer.seal(&written(serial, "1.0.0", b"x"))
    }

    fn open(folder: &Folder) -> Memory {
        Memory::open(&folder.0).unwrap()
    }

    fn text(bytes: Vec<u8>) -> Option<String> {
        String::from_utf8(bytes).ok()
    }

    #[test]
    fn an_older_channel_stays_out_after_a_restart_too() {
        let folder = Folder::new("memory-serial");
        let signer = Signer::new(1);
        let trust = signer.trust("http://none");
        let mut memory = open(&folder);
        assert!(memory.take(&channel(&signer, 7), &trust).is_ok());
        for mut memory in [memory, open(&folder)] {
            assert!(memory.take(&channel(&signer, 7), &trust).is_ok(), "the same one again");
            assert!(memory.take(&channel(&signer, 6), &trust).is_err());
            // One that lies here with its package is no better.
            memory.set_ready(text(channel(&signer, 6))).unwrap();
            assert_eq!(memory.ready(&trust), None);
            memory.set_ready(text(channel(&signer, 7))).unwrap();
            assert!(memory.ready(&trust).is_some());
            assert!(memory.take(&channel(&signer, 8), &trust).is_ok());
            assert_eq!(memory.ready(&trust), None);
            memory.kept.serial = 7;
            memory.save().unwrap();
        }
    }

    /// The release key was stolen, and the thief has signed the highest serial there is.
    #[test]
    fn the_spare_key_ends_the_release_key() {
        let folder = Folder::new("memory-spare");
        let (release, spare) = (Signer::new(1), Signer::new(2));
        let trust = release.trust_with(&spare, "http://none");
        let mut memory = open(&folder);
        assert!(memory.take(&channel(&release, u64::MAX), &trust).is_ok());
        memory.set_ready(text(channel(&release, u64::MAX))).unwrap();
        assert!(memory.ready(&trust).is_some());
        assert!(memory.take(&channel(&spare, 1), &trust).is_ok());
        for mut memory in [memory, open(&folder)] {
            assert_eq!(memory.ready(&trust), None, "what the thief had us fetch");
            for serial in [1, 2, u64::MAX] {
                let why = memory.take(&channel(&release, serial), &trust);
                assert_eq!(why, Err(Refusal::Odd("its key has been replaced").into()));
            }
            assert!(memory.take(&channel(&spare, 1), &trust).is_ok());
            assert!(memory.take(&channel(&spare, 2), &trust).is_ok());
            assert!(memory.take(&channel(&spare, 1), &trust).is_err());
            memory.kept.serial = 1;
            memory.save().unwrap();
        }
        // The app after that carries the spare as its first key, and a new one behind it.
        let next = spare.trust_with(&Signer::new(3), "http://none");
        let mut memory = open(&folder);
        assert!(memory.take(&channel(&release, u64::MAX), &next).is_err());
        assert!(memory.take(&channel(&spare, 2), &next).is_ok());
        assert!(memory.take(&channel(&Signer::new(3), 1), &next).is_ok());
        // A key that is no longer in the app is below all that are.
        let after = Signer::new(4).trust("http://none");
        assert!(open(&folder).take(&channel(&Signer::new(4), 1), &after).is_ok());
    }

    /// Whoever has put one version in place by hand is not left without the next.
    #[test]
    fn three_failures_count_for_one_version() {
        let folder = Folder::new("memory-stuck");
        let (one, next) = (Version(1, 0, 1), Version(1, 0, 2));
        let mut memory = open(&folder);
        (0..2).for_each(|_| memory.count_failure(one).unwrap());
        assert!(!memory.is_stuck(one));
        memory.count_failure(one).unwrap();
        let mut memory = open(&folder);
        assert!(memory.is_stuck(one) && !memory.is_stuck(next));
        memory.count_failure(next).unwrap();
        assert!(!memory.is_stuck(next));
    }

    #[test]
    fn it_keeps_what_it_is_told_and_survives_a_damaged_file() {
        let folder = Folder::new("memory-kept");
        let mut memory = open(&folder);
        let id = memory.id().to_string();
        assert_eq!(id.len(), 32);
        memory.kept.serial = 5;
        (0..30).for_each(|n| memory.give_up(Version(1, 0, n)).unwrap());
        let again = open(&folder);
        assert_eq!((again.id(), again.kept.serial), (id.as_str(), 5));
        assert!(again.gave_up(Version(1, 0, 29)) && !again.gave_up(Version(1, 0, 3)));
        for broken in ["", "{", "[]", r#"{"serial":-1}"#] {
            std::fs::write(folder.0.join(NAMES[0]), broken).unwrap();
            assert_eq!(open(&folder).kept.serial, 5, "the other one is whole: {broken}");
            NAMES.iter().for_each(|name| std::fs::write(folder.0.join(name), broken).unwrap());
            let mut fresh = open(&folder);
            assert_eq!((&fresh.kept.ready, fresh.kept.serial, fresh.kept.id.len()), (&None, 0, 32), "{broken}");
            fresh.kept.serial = 5;
            fresh.save().unwrap();
        }
        std::fs::remove_file(folder.0.join(NAMES[0])).unwrap();
        assert_eq!(open(&folder).kept.serial, 5);
    }

    /// A disk that cannot be read now is no first start, and one that is full does not make one of the next.
    #[test]
    fn what_cannot_be_read_or_written_down_is_not_forgotten() {
        let folder = Folder::new("memory-disk");
        let (release, spare) = (Signer::new(1), Signer::new(2));
        let trust = release.trust_with(&spare, "http://none");
        open(&folder).take(&channel(&release, 7), &trust).unwrap();
        let (file, aside) = (folder.0.join(NAMES[0]), folder.0.join("aside"));
        std::fs::rename(&file, &aside).unwrap();
        // Whoever reads a folder as a file gets an error, for the superuser too.
        std::fs::create_dir(&file).unwrap();
        assert!(Memory::open(&folder.0).is_err());
        std::fs::remove_dir(&file).unwrap();
        std::fs::rename(&aside, &file).unwrap();
        // The same with the file beside it that is written first.
        let half = file.with_extension("half");
        std::fs::create_dir(&half).unwrap();
        let mut memory = open(&folder);
        for newer in [channel(&release, 8), channel(&spare, 1)] {
            assert!(matches!(memory.take(&newer, &trust), Err(Trouble::Disk(_))));
        }
        assert!(memory.take(&channel(&release, 7), &trust).is_ok(), "nothing in it has to be kept");
        assert!(memory.take(&channel(&release, 6), &trust).is_err());
        std::fs::remove_dir(&half).unwrap();
        assert!(memory.take(&channel(&spare, 1), &trust).is_ok());
        assert!(open(&folder).take(&channel(&release, 8), &trust).is_err());
    }
}
