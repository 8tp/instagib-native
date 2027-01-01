//! `channel.json`: the one file that says which version is out, for whom, and what its packages must
//! look like. Whoever can change the server can change this file, so nothing of it is believed, or
//! even read, before the signature has been checked.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

use crate::names::PURPOSE;
use crate::trust::Trust;
use crate::{Version, hex};

/// The whole file, in the envelope.
pub const MOST_BYTES: usize = 64 * 1024;
const MOST_PACKAGE: u64 = 512 * 1024 * 1024;
const MOST_LINES: usize = 12;
const MOST_LETTERS: usize = 240;
/// Older apps read this one for good. A field more is no other schema.
pub const SCHEMA: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub key_id: String,
    /// Over `signed(payload)`, before the payload was written in base 64.
    pub signature: String,
    pub payload: String,
}

/// The payload as it is written. `open` makes a `Channel` of it, or refuses.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Written {
    pub schema: u32,
    /// Which of our channels this is.
    pub channel: String,
    /// Rises with every change under the same key, so that nobody can bring back an older one.
    pub serial: u64,
    pub version: String,
    /// `2026-12-25`.
    pub date: String,
    pub notes: Notes,
    /// Of a hundred players, how many get it by themselves.
    pub share: u8,
    pub paused: bool,
    /// Versions before this one do not fit the server any more. Empty: all do.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub least: String,
    /// The public halves in the programs it leads to: whose word those take for the next channel. An app goes
    /// by its own and never by this. It is for the release tool, which finds it here with a signature on it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    pub packages: Vec<WrittenPackage>,
}

/// What is new, a line each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notes {
    pub en: Vec<String>,
    /// For an app that speaks one language, nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ja: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WrittenPackage {
    pub system: String,
    /// Beside the channel: `0.0.2-1a2b3c4/Instagib-Arena-0.0.2-1a2b3c4-windows-x64.zip`.
    pub path: String,
    pub size: u64,
    pub sha256: String,
    /// The commit it was built from, which the app in it says of itself too.
    pub build: String,
}

/// Signed by us and in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    /// The id of the key it is signed with.
    pub key: String,
    pub serial: u64,
    pub version: Version,
    pub date: String,
    pub notes: Notes,
    pub share: u8,
    pub paused: bool,
    /// The first version that fits the server.
    pub least: Version,
    packages: Vec<Package>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub system: String,
    pub path: String,
    pub size: u64,
    pub sha256: [u8; 32],
    pub build: String,
}

/// Why a file is not our channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    TooLong,
    NoEnvelope,
    ForeignKey,
    WrongSignature,
    /// Signed by us, and still not to be followed.
    Odd(&'static str),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::TooLong => write!(f, "it is too long"),
            Refusal::NoEnvelope => write!(f, "it is not a signed file"),
            Refusal::ForeignKey => write!(f, "it is signed with a key this app does not know"),
            Refusal::WrongSignature => write!(f, "the signature is wrong"),
            Refusal::Odd(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for Refusal {}

impl Channel {
    pub fn package(&self, system: &str) -> Option<&Package> {
        self.packages.iter().find(|p| p.system == system)
    }

    /// This version does not fit the server any more.
    pub fn is_needed(&self, by: Version) -> bool {
        by < self.least
    }

    pub fn packages(&self) -> &[Package] {
        &self.packages
    }

    /// As it was written, but for the keys: no app goes by those.
    pub fn written(&self, channel: &str) -> Written {
        let package = |p: &Package| WrittenPackage {
            system: p.system.clone(),
            path: p.path.clone(),
            size: p.size,
            sha256: hex::write(&p.sha256),
            build: p.build.clone(),
        };
        Written {
            schema: SCHEMA,
            channel: channel.into(),
            serial: self.serial,
            version: self.version.to_string(),
            date: self.date.clone(),
            notes: self.notes.clone(),
            share: self.share,
            paused: self.paused,
            least: if self.least == Version::default() { String::new() } else { self.least.to_string() },
            keys: Vec::new(),
            packages: self.packages.iter().map(package).collect(),
        }
    }
}

/// The payload of a file, whoever signed it, for the release tool's record.
pub fn payload(bytes: &[u8]) -> Option<Vec<u8>> {
    let envelope: Envelope = serde_json::from_slice(bytes).ok()?;
    STANDARD.decode(envelope.payload).ok()
}

/// What the signature is over.
pub fn signed(payload: &[u8]) -> Vec<u8> {
    [PURPOSE, payload].concat()
}

/// The channel in these bytes, if we signed it.
pub fn open(bytes: &[u8], trust: &Trust) -> Result<Channel, Refusal> {
    if bytes.len() > MOST_BYTES {
        return Err(Refusal::TooLong);
    }
    let envelope: Envelope = serde_json::from_slice(bytes).map_err(|_| Refusal::NoEnvelope)?;
    let decode = |text: &str| STANDARD.decode(text).map_err(|_| Refusal::NoEnvelope);
    let (payload, signature) = (decode(&envelope.payload)?, decode(&envelope.signature)?);
    let signature: [u8; 64] = signature.try_into().map_err(|_| Refusal::NoEnvelope)?;
    let key = trust.key(&envelope.key_id).ok_or(Refusal::ForeignKey)?;
    if !key.verifies(&signed(&payload), &signature) {
        return Err(Refusal::WrongSignature);
    }
    let written: Written = serde_json::from_slice(&payload).map_err(|_| Refusal::Odd("the payload cannot be read"))?;
    if written.channel != trust.channel_name() {
        return Err(Refusal::Odd("it is another of our channels"));
    }
    check(written, envelope.key_id)
}

/// Our own mistakes: the release tool goes through this as well, before it signs anything.
pub fn check(from: Written, key: String) -> Result<Channel, Refusal> {
    let must = |fine: bool, why| if fine { Ok(()) } else { Err(Refusal::Odd(why)) };
    must(from.schema == SCHEMA, "it is of another kind")?;
    must(from.serial > 0, "it has no serial")?;
    must(is_date(&from.date), "the date is none")?;
    must(from.share <= 100, "the share is over 100")?;
    must(is_short(&from.notes.en) && is_short(&from.notes.ja), "the notes are too long")?;
    let version = from.version.parse().map_err(Refusal::Odd)?;
    let least = if from.least.is_empty() { Version::default() } else { from.least.parse().map_err(Refusal::Odd)? };
    must(least <= version, "it is itself too old for the server")?;
    let packages = from.packages.into_iter().map(package).collect::<Result<Vec<_>, _>>()?;
    let mut systems: Vec<&str> = packages.iter().map(|p| p.system.as_str()).collect();
    systems.sort_unstable();
    systems.dedup();
    must((1..=8).contains(&packages.len()) && systems.len() == packages.len(), "one package for each system")?;
    let Written { serial, date, notes, share, paused, .. } = from;
    Ok(Channel { key, serial, version, date, notes, share, paused, least, packages })
}

fn package(from: WrittenPackage) -> Result<Package, Refusal> {
    let must = |fine: bool, why| if fine { Ok(()) } else { Err(Refusal::Odd(why)) };
    must(is_name(&from.system), "a system has a strange name")?;
    must(is_path(&from.path), "a package lies somewhere else")?;
    must((1..=MOST_PACKAGE).contains(&from.size), "a package has a strange size")?;
    let is_build = (7..=40).contains(&from.build.len()) && from.build.bytes().all(|b| b.is_ascii_hexdigit());
    must(is_build, "a package has no build")?;
    let sha256 = hex::read(&from.sha256).ok_or(Refusal::Odd("a package has no SHA-256"))?;
    Ok(Package { system: from.system, path: from.path, size: from.size, sha256, build: from.build })
}

fn is_name(text: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"._-".contains(&b);
    (1..=120).contains(&text.len()) && text.bytes().all(plain) && !text.starts_with('.')
}

/// Names below the channel's own folder. No way up, no other host, nothing a server could read
/// in two ways.
fn is_path(text: &str) -> bool {
    text.split('/').count() <= 4 && text.split('/').all(is_name)
}

fn is_date(text: &str) -> bool {
    let shape = |(i, b): (usize, u8)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() };
    text.len() == 10 && text.bytes().enumerate().all(shape)
}

fn is_short(lines: &[String]) -> bool {
    let line = |l: &String| (1..=MOST_LETTERS).contains(&l.chars().count()) && !l.chars().any(char::is_control);
    lines.len() <= MOST_LINES && lines.iter().all(line)
}

#[cfg(test)]
mod cases;
#[cfg(test)]
mod tests;
