//! What was ever signed here, and which of it players have. It lies in the repo and is no secret:
//! the server alone cannot say what we did, since whoever writes there can put an older one back.

use std::fmt;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use aim_update::channel::{self, Channel, Envelope, Written};
use aim_update::hex;
use aim_update::live::{Live, Trouble};
use aim_update::trust::{PublicKey, Trust};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Failure, told};

pub const PLACE: &str = "docs/releases/record.json";

/// One channel of ours: what it says and who has signed it. The same words under another key are another
/// channel, for to an app the key says which earlier ones it ends.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// The id of the key.
    pub key: String,
    /// Of the signed payload.
    pub sha256: String,
}

impl Mark {
    /// Of a whole file, signed or not. Who has signed it is what it says, and not yet checked.
    pub fn of(envelope: &[u8]) -> Option<Mark> {
        let Envelope { key_id: key, .. } = serde_json::from_slice(envelope).ok()?;
        Some(Mark { key, sha256: hex::write(&Sha256::digest(channel::payload(envelope)?)) })
    }
}

impl fmt::Display for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.key, self.sha256)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Signed {
    #[serde(flatten)]
    pub mark: Mark,
    /// For whoever reads this file. It says what the envelope says, or the file does not open.
    pub channel: Written,
    /// `channel.json`, word for word. Of one for the spare that never went up, without its signature.
    envelope: String,
}

impl Signed {
    pub fn new(envelope: &[u8]) -> Result<Signed, Failure> {
        let mark = Mark::of(envelope).ok_or("this is no channel")?;
        let payload = channel::payload(envelope).unwrap_or_default();
        let channel = serde_json::from_slice(&payload).map_err(|e| format!("this is no channel: {e}"))?;
        let envelope = String::from_utf8(envelope.into()).map_err(|e| e.to_string())?;
        Ok(Signed { mark, channel, envelope })
    }

    /// Nobody has changed a word of it since it was written down, or so little that it was not noticed.
    fn is_in_order(&self) -> Result<(), Failure> {
        let inside = Signed::new(self.envelope.as_bytes())?;
        let words = |channel: &Written| serde_json::to_value(channel).map_err(|e| e.to_string());
        let is_same = inside.mark == self.mark && words(&inside.channel)? == words(&self.channel)?;
        if is_same { Ok(()) } else { Err("it does not say what was signed".into()) }
    }

    /// Whoever can change this file can change all of it. So what goes into the next signature is what one
    /// of our keys has signed.
    pub fn is_signed(&self, trust: &Trust) -> Result<(), Failure> {
        channel::open(self.envelope.as_bytes(), trust).map(drop).map_err(|why| {
            format!(
                "{} in {PLACE} cannot be gone on from: {why}. After a change of KEYS: from the commit before it",
                name(&self.mark.key, &self.channel, trust)
            )
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    signed: Vec<Signed>,
    /// The one players get.
    published: Option<Mark>,
}

pub struct Record {
    file: PathBuf,
    kept: Kept,
}

/// What the server shows.
pub struct Out {
    pub channel: Channel,
    pub mark: Mark,
}

pub fn out(live: &Live) -> Result<Option<Out>, Trouble> {
    let Some((bytes, channel)) = live.out()? else { return Ok(None) };
    let mark = Mark::of(&bytes).ok_or_else(|| Trouble::Refused("it is not a signed file".into()))?;
    Ok(Some(Out { channel, mark }))
}

impl Record {
    /// No file is a record of nothing. One that cannot be read, or was changed since, is no such thing.
    pub fn open(file: &Path) -> Result<Record, Failure> {
        let kept: Kept = match fs::read(file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?,
            Err(e) if e.kind() == ErrorKind::NotFound => Kept::default(),
            Err(e) => return Err(told(file, e)),
        };
        for (n, signed) in kept.signed.iter().enumerate() {
            let named = |why| format!("{}, number {}: {why}. git log -p shows who was there", file.display(), n + 1);
            signed.is_in_order().map_err(named)?;
        }
        let record = Record { file: file.into(), kept };
        if record.kept.published.is_some() && record.published().is_none() {
            let file = file.display();
            return Err(format!("{file}: what was published last is not in it. git log -p shows who was there"));
        }
        Ok(record)
    }

    pub fn add(&mut self, signed: Signed) -> Result<(), Failure> {
        self.kept.signed.push(signed);
        self.save()
    }

    /// It is up, and this is all of it: one that the spare has signed had no signature here so far.
    pub fn set_published(&mut self, up: &Signed) -> Result<(), Failure> {
        let known = self.kept.signed.iter_mut().find(|s| s.mark == up.mark);
        known.ok_or("the record does not know this channel")?.envelope = up.envelope.clone();
        self.kept.published = Some(up.mark.clone());
        self.save()
    }

    pub fn published(&self) -> Option<&Signed> {
        self.find(self.kept.published.as_ref()?)
    }

    pub fn find(&self, mark: &Mark) -> Option<&Signed> {
        self.kept.signed.iter().find(|s| s.mark == *mark)
    }

    /// The highest serial this key ever signed, whether players have seen it or not.
    pub fn highest(&self, key: &str) -> u64 {
        self.kept.signed.iter().filter(|s| s.mark.key == key).map(|s| s.channel.serial).max().unwrap_or(0)
    }

    /// The server must show what was published last. Everything else wants a person to look.
    pub fn agrees(&self, out: Option<&Out>, trust: &Trust) -> Result<(), Failure> {
        let last = self.published();
        let ours = last.map_or("nothing was ever published".into(), |s| {
            format!("{} was published last", name(&s.mark.key, &s.channel, trust))
        });
        let Some(out) = out else {
            return if last.is_none() { Ok(()) } else { Err(format!("the server shows no channel, and {ours}")) };
        };
        if last.is_some_and(|s| s.mark == out.mark) {
            return Ok(());
        }
        let shown = name(&out.channel.key, &out.channel.written(""), trust);
        let Some(known) = self.find(&out.mark) else {
            return Err(format!(
                "the server shows {shown}, which this record does not know, and {ours}. Either the record is not \
                 the newest (git pull), or somebody else has signed that one: docs/RELEASES.md, \"The key\""
            ));
        };
        let place = |s: &Signed| (trust.rank(&s.mark.key), s.channel.serial);
        Err(if last.is_none_or(|last| place(known) > place(last)) {
            format!("the server shows {shown}, and {ours}: `publish` broke off at the end, run it again")
        } else {
            format!("the server shows {shown} again, and {ours}: somebody has put it back")
        })
    }

    /// On the disk when it returns, and not only on its way: a serial that was given out is never forgotten.
    fn save(&self) -> Result<(), Failure> {
        let mut text = serde_json::to_string_pretty(&self.kept).map_err(|e| e.to_string())?;
        text.push('\n');
        let folder = self.file.parent().ok_or("the record needs a folder")?;
        fs::create_dir_all(folder).map_err(|e| told(folder, e))?;
        let new = self.file.with_extension("new");
        let write = || {
            let mut to = File::create(&new)?;
            to.write_all(text.as_bytes()).and_then(|()| to.sync_all())?;
            fs::rename(&new, &self.file)?;
            File::open(folder)?.sync_all()
        };
        write().map_err(|e| told(&self.file, e))
    }
}

/// "serial 4 of the release key 8a88e3dd7409f195 (0.1.0, for 10 of 100 players)"
pub fn name(key: &str, channel: &Written, trust: &Trust) -> String {
    format!("serial {} of {} {key} ({}, {})", channel.serial, part(key, trust), channel.version, reach(channel))
}

/// Who gets it without asking. Whoever says yes to a release goes by this, so `signer/main.swift` has the
/// same words.
pub fn reach(channel: &Written) -> String {
    let Written { version, least, share, paused, .. } = channel;
    if *paused {
        "for nobody, paused".into()
    } else if *share == 100 || least == version {
        "for everybody".into()
    } else if least.is_empty() {
        format!("for {share} of 100 players")
    } else {
        format!("for everybody before {least} and {share} of 100 others")
    }
}

/// The same with all it leads to, to be compared on two computers. The last line is over every letter that is
/// signed, so it stands for what is not shown as well.
pub fn in_full(signed: &Signed, trust: &Trust) -> String {
    let Signed { mark, channel, .. } = signed;
    let mut all = name(&mark.key, channel, trust) + "\n";
    for p in &channel.packages {
        all += &format!("  {}, build {}, {:.1} MB\n", p.system, p.build, p.size as f64 / 1e6);
        all += &format!("    {}\n    SHA-256 {}\n", p.path, p.sha256);
    }
    all + &format!("  all of it: SHA-256 {}\n", mark.sha256)
}

/// What this key is to an app with this trust.
pub fn part(key: &str, trust: &Trust) -> &'static str {
    match trust.keys().position(|public| PublicKey::read(&public).is_some_and(|public| public.id() == key)) {
        Some(0) => "the release key",
        Some(_) => "the spare key",
        None => "a former key",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_gets_it_is_said_as_the_app_sees_it() {
        let of = |least: &str, share, paused| {
            let words = serde_json::json!({
                "schema": 1, "channel": "test", "serial": 1, "version": "0.3.0", "date": "2027-01-01",
                "notes": { "en": [] }, "share": share, "paused": paused, "least": least, "packages": [],
            });
            reach(&serde_json::from_value(words).unwrap())
        };
        assert_eq!(of("", 10, false), "for 10 of 100 players");
        assert_eq!(of("0.3.0", 10, false), "for everybody", "nobody is that new");
        assert_eq!(of("0.2.0", 10, false), "for everybody before 0.2.0 and 10 of 100 others");
        assert_eq!(of("0.2.0", 100, false), "for everybody");
        assert_eq!(of("0.3.0", 100, true), "for nobody, paused");
    }
}
