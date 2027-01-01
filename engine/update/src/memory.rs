//! What is known from earlier starts. Nothing in this file is believed about a version: with a
//! package that waits here lies its signed channel, which is read again and must still count.

use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::channel::{self, Channel, Notes, Refusal};
use crate::names::SAYS;
use crate::trust::Trust;
use crate::web::Trouble;
use crate::{Version, disk, hex};

/// The same twice, so that one that is damaged costs nothing: whoever has forgotten which channels there were
/// can be shown an old one again. They are read in this order, and written in the other one: until the first is
/// written, nothing has changed for anybody. Where the first is damaged the second is all there is, and is only
/// written over once there is a whole one before it.
const NAMES: [&str; 2] = ["state.json", "state.again.json"];
/// The end of the name under which a damaged one is kept.
const DAMAGED: &str = "damaged.json";
const MOST_GIVEN_UP: usize = 20;

/// Without one of the first three it is damaged: whoever takes that for a first start can be shown a channel
/// from long ago.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    /// The key of the last channel that counted, and the highest serial under that key.
    key: String,
    serial: u64,
    id: String,
    /// The channel whose package lies here whole, word for word.
    #[serde(default)]
    ready: Option<String>,
    /// The player has asked for that one, so it comes whoever else has it by now.
    #[serde(default)]
    wanted: bool,
    /// Versions that did not start here.
    #[serde(default)]
    given_up: Vec<String>,
    /// The version that could not be put in place, and how often.
    #[serde(default)]
    failing: String,
    #[serde(default)]
    failures: u32,
    /// When the server last had something to say, in seconds since 1970.
    #[serde(default)]
    answered: u64,
    #[serde(default)]
    news: Option<News>,
}

/// The file. One letter of a key that a bad disk has changed would pass for a key of a later version, and then
/// this one would take no channel any more: so it is known whether all of it is as it was written.
#[derive(Serialize, Deserialize)]
struct Sealed {
    /// The SHA-256 of `kept`, as it stands there.
    sum: String,
    kept: String,
}

fn sum(kept: &str) -> String {
    hex::write(&Sha256::digest(kept))
}

impl Kept {
    fn read(bytes: &[u8]) -> Result<Kept, String> {
        let sealed: Sealed = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if sealed.sum != sum(&sealed.kept) {
            return Err("it is not as it was written".into());
        }
        let kept: Kept = serde_json::from_str(&sealed.kept).map_err(|e| e.to_string())?;
        if kept.id.is_empty() { Err("it has no id".into()) } else { Ok(kept) }
    }

    fn write(&self) -> io::Result<Vec<u8>> {
        let kept = serde_json::to_string(self)?;
        Ok(serde_json::to_vec_pretty(&Sealed { sum: sum(&kept), kept })?)
    }
}

/// What was new in a version, to be read once it runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub version: Version,
    pub notes: Notes,
}

impl News {
    fn of(channel: &Channel) -> News {
        News { version: channel.version, notes: channel.notes.clone() }
    }
}

#[derive(Debug)]
pub struct Memory {
    folder: PathBuf,
    kept: Kept,
    /// The first of the two files is what `kept` was read from, or written to.
    has_first: bool,
}

impl Memory {
    /// For whoever holds the lock of this folder: what is written here is written over. It is a first start
    /// only when there was never a file. `InvalidData`: there was one, and nobody can read it any more.
    pub fn open(folder: &Path) -> io::Result<Memory> {
        let mut damaged = None;
        for name in NAMES {
            match disk::read(&folder.join(name)).map(|bytes| Kept::read(&bytes)) {
                Ok(Ok(kept)) => return Ok(Memory { folder: folder.into(), kept, has_first: name == NAMES[0] }),
                Ok(Err(why)) => {
                    eprintln!("{SAYS}: {name} is damaged: {why}");
                    damaged = Some(why);
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        match damaged {
            Some(why) => Err(io::Error::new(io::ErrorKind::InvalidData, why)),
            None => Ok(Memory::first(folder)),
        }
    }

    fn first(folder: &Path) -> Memory {
        let mut id = [0; 16];
        // Without chance everybody without it is in one place, which is no harm.
        let _ = getrandom::fill(&mut id);
        let kept = Kept { id: hex::write(&id), ..Kept::default() };
        let memory = Memory { folder: folder.into(), kept, has_first: false };
        // On a full disk the next start is the first one.
        let has_first = memory.save(&memory.kept).is_ok();
        Memory { has_first, ..memory }
    }

    /// The player wants to go on without what was damaged. It stays beside, for whoever wants to know why.
    pub fn afresh(folder: &Path) -> io::Result<Memory> {
        for name in NAMES {
            let file = folder.join(name);
            match disk::put(&file, &file.with_extension(DAMAGED)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Memory::open(folder)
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
        // Which keys that one has ended, only a newer copy of the app knows, and it has been here.
        if last.is_none() && !self.kept.key.is_empty() {
            return Err(Refusal::Odd("a newer copy of the app goes by a key this one does not know"));
        }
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
        let is_known = self.kept.key == channel.key && self.kept.serial == channel.serial;
        let done = self.change(|kept| {
            (kept.key, kept.serial) = (channel.key.clone(), channel.serial);
            kept.answered = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        });
        match done {
            Err(e) if !is_known => Err(Trouble::Disk(format!("what the server says cannot be written down: {e}"))),
            _ => Ok(channel),
        }
    }

    /// The channel whose package lies here, if it still counts.
    pub fn ready(&self, trust: &Trust) -> Option<Channel> {
        self.open_channel(self.kept.ready.as_ref()?.as_bytes(), trust).ok()
    }

    /// `wanted`: the player has asked for it.
    pub fn set_ready(&mut self, channel: Option<String>, wanted: bool) -> io::Result<()> {
        let wanted = wanted && channel.is_some();
        if (&self.kept.ready, self.kept.wanted) == (&channel, wanted) {
            return Ok(());
        }
        self.change(|kept| (kept.ready, kept.wanted) = (channel, wanted))
    }

    /// The player asks for what lies here.
    pub fn set_wanted(&mut self) -> io::Result<()> {
        if self.kept.wanted { Ok(()) } else { self.change(|kept| kept.wanted = true) }
    }

    pub fn is_wanted(&self) -> bool {
        self.kept.ready.is_some() && self.kept.wanted
    }

    pub fn gave_up(&self, version: Version) -> bool {
        self.kept.given_up.contains(&version.to_string())
    }

    /// It is not tried again by itself, and what lies here of it is no use.
    pub fn give_up(&mut self, version: Version) -> io::Result<()> {
        let is_known = self.gave_up(version);
        self.change(|kept| {
            if !is_known {
                kept.given_up.push(version.to_string());
                let over = kept.given_up.len().saturating_sub(MOST_GIVEN_UP);
                kept.given_up.drain(..over);
            }
            (kept.ready, kept.news) = (None, None);
        })
    }

    /// It is in its place, and says at its first start what is new.
    pub fn installed(&mut self, channel: &Channel) -> io::Result<()> {
        let news = Some(News::of(channel));
        self.change(|kept| (kept.ready, kept.failures, kept.news) = (None, 0, news))
    }

    pub fn set_news(&mut self, channel: &Channel) -> io::Result<()> {
        let news = Some(News::of(channel));
        if self.kept.news == news {
            return Ok(());
        }
        self.change(|kept| kept.news = news)
    }

    pub fn news(&self) -> Option<&News> {
        self.kept.news.as_ref()
    }

    pub fn count_failure(&mut self, version: Version) -> io::Result<()> {
        let version = version.to_string();
        self.change(|kept| {
            let before = if kept.failing == version { kept.failures } else { 0 };
            (kept.failing, kept.failures) = (version, before + 1);
        })
    }

    /// After a few times the player is told to do it by hand.
    pub fn is_stuck(&self, version: Version) -> bool {
        self.kept.failures >= 3 && self.kept.failing == version.to_string()
    }

    pub fn answered(&self) -> Option<u64> {
        Some(self.kept.answered).filter(|&at| at > 0)
    }

    /// It counts once it is written down. Otherwise nothing has changed, here and there: whoever goes by it
    /// next reads the file.
    fn change(&mut self, how: impl FnOnce(&mut Kept)) -> io::Result<()> {
        let mut next = self.kept.clone();
        how(&mut next);
        self.save(&next)?;
        (self.kept, self.has_first) = (next, true);
        Ok(())
    }

    fn save(&self, kept: &Kept) -> io::Result<()> {
        let bytes = kept.write()?;
        let [first, again] = NAMES.map(|name| self.folder.join(name));
        if self.has_first {
            disk::write_whole(&again, &bytes)?;
        }
        disk::write_whole(&first, &bytes)?;
        if !self.has_first {
            // It counts already, and the next time both are written.
            let _ = disk::write_whole(&again, &bytes);
        }
        Ok(())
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
            memory.set_ready(text(channel(&signer, 6)), false).unwrap();
            assert_eq!(memory.ready(&trust), None);
            memory.set_ready(text(channel(&signer, 7)), false).unwrap();
            assert!(memory.ready(&trust).is_some());
            assert!(memory.take(&channel(&signer, 8), &trust).is_ok());
            assert_eq!(memory.ready(&trust), None);
            memory.change(|kept| kept.serial = 7).unwrap();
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
        memory.set_ready(text(channel(&release, u64::MAX)), false).unwrap();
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
            memory.change(|kept| kept.serial = 1).unwrap();
        }
        // The app after that carries the spare as its first key, and a new one behind it.
        let keys = |signers: &[&Signer]| signers.iter().map(|s| s.key()).collect::<Vec<_>>();
        let next = Trust::after(&[keys(&[&release, &spare])], keys(&[&spare, &Signer::new(3)]), "http://none");
        let mut memory = open(&folder);
        assert!(memory.take(&channel(&release, u64::MAX), &next).is_err());
        assert!(memory.take(&channel(&spare, 2), &next).is_ok());
        assert!(memory.take(&channel(&Signer::new(3), 1), &next).is_ok());
    }

    /// An old copy of the app and a new one take turns with one folder of the player's. What the new one
    /// has seen of its spare key, the old one cannot judge, and it must not undo it.
    #[test]
    fn an_older_copy_of_the_app_brings_no_ended_key_back() {
        let folder = Folder::new("memory-ages");
        let [a, b, c] = [1, 2, 3].map(Signer::new);
        let lists = [vec![a.key(), b.key()], vec![b.key(), c.key()]];
        let old = Trust::of(lists[0].clone(), "http://none");
        let new = Trust::after(&lists[..1], lists[1].clone(), "http://none");
        // Both know the one that leads from one to the other.
        assert!(open(&folder).take(&channel(&a, 9), &old).is_ok());
        assert!(open(&folder).take(&channel(&b, 1), &new).is_ok());
        assert!(open(&folder).take(&channel(&a, 10), &old).is_err());
        assert!(open(&folder).take(&channel(&b, 1), &old).is_ok());
        assert!(open(&folder).take(&channel(&c, 1), &new).is_ok());
        for _ in 0..2 {
            let mut memory = open(&folder);
            memory.set_ready(text(channel(&b, 2)), false).unwrap();
            assert_eq!(memory.ready(&old), None);
            for ended in [channel(&a, u64::MAX), channel(&b, 2), channel(&c, 2)] {
                assert!(memory.take(&ended, &old).is_err());
            }
            let mut memory = open(&folder);
            assert!(memory.take(&channel(&b, u64::MAX), &new).is_err(), "ended by c");
            assert!(memory.take(&channel(&c, 1), &new).is_ok());
        }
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
        memory.change(|kept| kept.serial = 5).unwrap();
        (0..30).for_each(|n| memory.give_up(Version(1, 0, n)).unwrap());
        let again = open(&folder);
        assert_eq!((again.id(), again.kept.serial), (id.as_str(), 5));
        assert!(again.gave_up(Version(1, 0, 29)) && !again.gave_up(Version(1, 0, 3)));
        std::fs::write(folder.0.join(NAMES[0]), "{").unwrap();
        assert_eq!(open(&folder).kept.serial, 5, "the other one is whole");
        std::fs::remove_file(folder.0.join(NAMES[0])).unwrap();
        assert_eq!(open(&folder).kept.serial, 5);
    }

    /// Nobody can say any more which channels there were. Only a player who asks goes on from there.
    #[test]
    fn what_is_damaged_is_no_first_start() {
        let folder = Folder::new("memory-damaged");
        let key = r#""key":"","serial":4"#;
        let sealed = |kept: &str| serde_json::json!({ "sum": sum(kept), "kept": kept }).to_string();
        let whole = format!("{{{key},\"id\":\"1\"}}");
        assert!(Kept::read(sealed(&whole).as_bytes()).is_ok());
        let half = [sealed("{}"), sealed(&format!("{{{key}}}")), sealed(&format!("{{{key},\"id\":\"\"}}"))];
        let odd = [whole, sealed(&key.replace('4', "-1"))];
        let broken = ["", "{", "[]", "{}"].into_iter().chain(half.iter().chain(&odd).map(String::as_str));
        for (text, both) in broken.flat_map(|text| [(text, true), (text, false)]) {
            NAMES.iter().for_each(|name| drop(std::fs::remove_file(folder.0.join(name))));
            NAMES[usize::from(!both)..].iter().for_each(|name| std::fs::write(folder.0.join(name), text).unwrap());
            (0..2).for_each(|_| {
                assert_eq!(Memory::open(&folder.0).unwrap_err().kind(), io::ErrorKind::InvalidData, "{text}")
            });
            let fresh = Memory::afresh(&folder.0).unwrap();
            assert_eq!((fresh.kept.serial, fresh.kept.id.len()), (0, 32));
            assert_eq!(open(&folder).id(), fresh.id());
            let kept = folder.0.join(NAMES[1]).with_extension(DAMAGED);
            assert_eq!(std::fs::read_to_string(kept).unwrap(), text, "for whoever wants to know why");
        }
    }

    /// A bad place on the disk makes another letter of one. Whoever believed it would take no channel any more.
    #[test]
    fn a_key_with_a_wrong_letter_is_not_believed() {
        let folder = Folder::new("memory-letter");
        let signer = Signer::new(1);
        let trust = signer.trust("http://none");
        open(&folder).take(&channel(&signer, 7), &trust).unwrap();
        let (file, key) = (folder.0.join(NAMES[0]), signer.key().id());
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(&key));
        // One that could be a key, and one that couldn't.
        for letter in ["0", "1", "z"] {
            std::fs::write(&file, text.replace(&key, &format!("{letter}{}", &key[1..]))).unwrap();
            let mut memory = open(&folder);
            assert_eq!(memory.kept.serial, 7, "the other file is whole");
            assert!(memory.take(&channel(&signer, 7), &trust).is_ok());
            assert!(memory.take(&channel(&signer, 6), &trust).is_err());
        }
    }

    /// Of the two files only one could be written. What the app goes by is what the next one reads.
    #[test]
    fn what_was_written_by_half_has_not_happened() {
        let signer = Signer::new(1);
        let trust = signer.trust("http://none");
        for name in NAMES {
            let folder = Folder::new("memory-half");
            let mut memory = open(&folder);
            memory.take(&channel(&signer, 7), &trust).unwrap();
            let half = folder.0.join(name).with_extension("half");
            std::fs::create_dir(&half).unwrap();
            assert!(matches!(memory.take(&channel(&signer, 8), &trust), Err(Trouble::Disk(_))));
            assert_eq!((memory.kept.serial, open(&folder).kept.serial), (7, 7), "{name}");
            std::fs::remove_dir(&half).unwrap();
            assert!(memory.take(&channel(&signer, 8), &trust).is_ok());
            assert_eq!(open(&folder).kept.serial, 8);
        }
        // The first one is damaged, and cannot be written over.
        let folder = Folder::new("memory-half-damaged");
        open(&folder).take(&channel(&signer, 7), &trust).unwrap();
        std::fs::write(folder.0.join(NAMES[0]), "{").unwrap();
        let mut memory = open(&folder);
        let [first, again] = NAMES.map(|name| folder.0.join(name).with_extension("half"));
        std::fs::create_dir(&first).unwrap();
        assert!(memory.take(&channel(&signer, 8), &trust).is_err());
        assert_eq!((memory.kept.serial, open(&folder).kept.serial), (7, 7), "the only whole one stays");
        std::fs::remove_dir(&first).unwrap();
        std::fs::create_dir(&again).unwrap();
        assert!(memory.take(&channel(&signer, 8), &trust).is_ok());
        assert_eq!((memory.kept.serial, open(&folder).kept.serial), (8, 8));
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
        // Nobody says that a package is ready of which the next start knows nothing.
        assert!(memory.set_ready(text(channel(&release, 7)), false).is_err());
        assert_eq!(memory.ready(&trust), None);
        std::fs::remove_dir(&half).unwrap();
        assert!(memory.take(&channel(&spare, 1), &trust).is_ok());
        assert!(open(&folder).take(&channel(&release, 8), &trust).is_err());
    }
}
