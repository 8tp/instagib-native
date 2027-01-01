//! What was ever signed here, and which of it players have. It lies in the repo and is no secret:
//! the server alone cannot say what we did, since whoever writes there can put an older one back.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aim_update::channel::{self, Channel, Written};
use aim_update::hex;
use aim_update::live::{Live, Trouble};
use aim_update::trust::Trust;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{Failure, told};

pub const PLACE: &str = "docs/releases/record.json";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Signed {
    /// The id of the key.
    pub key: String,
    /// Of the signed payload.
    pub sha256: String,
    pub channel: Written,
}

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    signed: Vec<Signed>,
    /// The SHA-256 of the one players get.
    published: Option<String>,
}

pub struct Record {
    file: PathBuf,
    kept: Kept,
}

/// What the server shows.
pub struct Out {
    pub channel: Channel,
    pub sha256: String,
}

/// One word for one payload.
pub fn mark(payload: &[u8]) -> String {
    hex::write(&Sha256::digest(payload))
}

pub fn out(live: &Live) -> Result<Option<Out>, Trouble> {
    let Some((bytes, channel)) = live.out()? else { return Ok(None) };
    let sha256 = mark(&channel::payload(&bytes).unwrap_or_default());
    Ok(Some(Out { channel, sha256 }))
}

impl Record {
    /// No file is a record of nothing. One that cannot be read is no such thing.
    pub fn open(file: &Path) -> Result<Record, Failure> {
        let kept = match fs::read(file) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", file.display()))?,
            Err(e) if e.kind() == ErrorKind::NotFound => Kept::default(),
            Err(e) => return Err(told(file, e)),
        };
        Ok(Record { file: file.into(), kept })
    }

    pub fn add(&mut self, signed: Signed) -> Result<(), Failure> {
        self.kept.signed.push(signed);
        self.save()
    }

    pub fn set_published(&mut self, sha256: &str) -> Result<(), Failure> {
        self.kept.published = Some(sha256.into());
        self.save()
    }

    pub fn published(&self) -> Option<&Signed> {
        self.find(self.kept.published.as_ref()?)
    }

    pub fn find(&self, sha256: &str) -> Option<&Signed> {
        self.kept.signed.iter().find(|s| s.sha256 == sha256)
    }

    /// The highest serial this key ever signed, whether players have seen it or not.
    pub fn highest(&self, key: &str) -> u64 {
        self.kept.signed.iter().filter(|s| s.key == key).map(|s| s.channel.serial).max().unwrap_or(0)
    }

    /// The server must show what was published last. Everything else wants a person to look.
    pub fn agrees(&self, out: Option<&Out>, trust: &Trust) -> Result<(), Failure> {
        let last = self.published();
        let ours = last.map_or("nothing was ever published".into(), |s| {
            format!("{} was published last", name(&s.key, &s.channel, trust))
        });
        let Some(out) = out else {
            return if last.is_none() { Ok(()) } else { Err(format!("the server shows no channel, and {ours}")) };
        };
        if last.is_some_and(|s| s.sha256 == out.sha256) {
            return Ok(());
        }
        let shown = name(&out.channel.key, &out.channel.written(""), trust);
        let Some(known) = self.find(&out.sha256) else {
            return Err(format!(
                "the server shows {shown}, which this record does not know, and {ours}. Either the record is not \
                 the newest (git pull), or somebody else has signed that one: docs/RELEASES.md, \"The key\""
            ));
        };
        let place = |s: &Signed| (trust.rank(&s.key), s.channel.serial);
        Err(if last.is_none_or(|last| place(known) > place(last)) {
            format!("the server shows {shown}, and {ours}: `publish` broke off at the end, run it again")
        } else {
            format!("the server shows {shown} again, and {ours}: somebody has put it back")
        })
    }

    fn save(&self) -> Result<(), Failure> {
        let mut text = serde_json::to_string_pretty(&self.kept).map_err(|e| e.to_string())?;
        text.push('\n');
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder).map_err(|e| told(folder, e))?;
        }
        let new = self.file.with_extension("new");
        fs::write(&new, text).and_then(|()| fs::rename(&new, &self.file)).map_err(|e| told(&self.file, e))
    }
}

/// "serial 4 of the release key (0.1.0, 10%)"
pub fn name(key: &str, channel: &Written, trust: &Trust) -> String {
    let key = match trust.rank(key) {
        Some(0) => "the release key",
        Some(_) => "the spare key",
        None => "a former key",
    };
    let who = if channel.paused { "paused".into() } else { format!("{}%", channel.share) };
    format!("serial {} of {key} ({}, {who})", channel.serial, channel.version)
}
