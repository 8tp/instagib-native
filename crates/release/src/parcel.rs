//! The finished files between `sign` and `publish`: one folder with everything that goes up and
//! nothing that signs.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

use aim_update::Package;
use aim_update::channel::{self, Channel};
use aim_update::trust::Trust;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::desk::Plan;
use crate::record::{Mark, Signed};
use crate::{Failure, Scratch, told};

/// In the checkout, where git does not look.
pub const PLACE: &str = "target/parcel";
const CHANNEL: &str = "channel.json";
/// Without a signature: the spare key is on another computer.
pub const UNSIGNED: &str = "unsigned.json";
const SLIP: &str = "plan.json";
const SUMS: &str = "SHA256SUMS";

#[derive(Serialize, Deserialize)]
struct Slip {
    /// The channel this is about: a signature may come back late, when something else lies here.
    mark: Mark,
    /// What the server showed when that was prepared.
    replaces: String,
}

/// What goes up, in a copy of its own.
pub struct Parcel {
    ours: Scratch,
    pub channel: Channel,
    /// That channel, word for word.
    pub signed: Signed,
    pub replaces: String,
    /// Those of its packages that lie here and are the signed ones. Each other one has to be out already.
    pub packages: Vec<Package>,
}

/// Nobody else signs or publishes here for as long as this lives: two at once would put the files of one
/// under the name of the other, and give one serial to both.
pub struct Alone(#[expect(dead_code, reason = "it is held, and that is all")] File);

pub fn alone(folder: &Path) -> Result<Alone, Failure> {
    let lock = folder.with_extension("lock");
    let around = lock.parent().unwrap_or(folder);
    fs::create_dir_all(around).map_err(|e| told(around, e))?;
    let file = File::create(&lock).map_err(|e| told(&lock, e))?;
    match file.try_lock() {
        Ok(()) => Ok(Alone(file)),
        Err(_) => Err("another aim-release is at work in this checkout, or waits for an answer".into()),
    }
}

/// Writes the folder anew. `channel` is signed, or waits for that.
pub fn pack(folder: &Path, plan: &Plan, channel: &[u8], is_signed: bool) -> Result<(), Failure> {
    let new = folder.with_extension("new");
    for old in [&new, folder] {
        if old.exists() {
            fs::remove_dir_all(old).map_err(|e| told(old, e))?;
        }
    }
    let write = |name: &str, bytes: &[u8]| {
        let file = new.join(name);
        fs::write(&file, bytes).map_err(|e| told(&file, e))
    };
    fs::create_dir_all(&new).map_err(|e| told(&new, e))?;
    let mark = Mark::of(channel).ok_or("this is no channel")?;
    let slip = Slip { mark, replaces: plan.replaces.clone() };
    write(SLIP, &serde_json::to_vec_pretty(&slip).map_err(|e| e.to_string())?)?;
    write(if is_signed { CHANNEL } else { UNSIGNED }, channel)?;
    let mut sums = String::new();
    for build in &plan.builds {
        let name = name(&build.package.path);
        fs::copy(&build.file, new.join(name)).map_err(|e| told(&build.file, e))?;
        sums += &format!("{}  {name}\n", build.package.sha256);
    }
    if !sums.is_empty() {
        write(SUMS, sums.as_bytes())?;
    }
    fs::rename(&new, folder).map_err(|e| told(folder, e))
}

impl Parcel {
    /// Takes it all into a folder nobody else knows of, and looks at it there: whatever becomes of `folder`
    /// while somebody makes up their mind, this is what they are asked about and what goes up.
    pub fn open(folder: &Path, trust: &Trust) -> Result<Parcel, Failure> {
        if !folder.join(CHANNEL).exists() && folder.join(UNSIGNED).exists() {
            return Err(format!("{UNSIGNED} waits for the spare key: docs/RELEASES.md, \"Sign with the spare\""));
        }
        let ours = Scratch::new("up")?;
        let take = |name: &str| {
            let (from, to) = (folder.join(name), ours.0.join(name));
            fs::copy(&from, &to).map_err(|e| told(&from, e))?;
            fs::read(&to).map_err(|e| told(&to, e))
        };
        let envelope = take(CHANNEL)?;
        let channel = channel::open(&envelope, trust).map_err(|why| format!("{CHANNEL}: {why}"))?;
        let signed = Signed::new(&envelope)?;
        let Slip { mark, replaces } =
            serde_json::from_slice(&take(SLIP)?).map_err(|e| format!("{SLIP}: {e}. Sign again"))?;
        if mark != signed.mark {
            return Err(format!(
                "{CHANNEL} is serial {} of {}, and something else was signed here since. Sign again",
                signed.channel.serial, signed.mark.key
            ));
        }
        // They have lain here since they were signed.
        let is_here = |package: &&Package| folder.join(name(&package.path)).exists();
        let packages: Vec<Package> = channel.packages().iter().filter(is_here).cloned().collect();
        for package in &packages {
            let name = name(&package.path);
            if Sha256::digest(take(name)?)[..] != package.sha256 {
                return Err(format!("{} is not the file that was signed", folder.join(name).display()));
            }
        }
        Ok(Parcel { ours, channel, signed, replaces, packages })
    }

    pub fn file(&self, path: &str) -> PathBuf {
        self.ours.0.join(name(path))
    }

    pub fn channel_file(&self) -> PathBuf {
        self.ours.0.join(CHANNEL)
    }
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}
