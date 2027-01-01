//! The finished files between `sign` and `publish`: one folder with everything that goes up and
//! nothing that signs.

use std::fs;
use std::path::{Path, PathBuf};

use aim_update::channel::{self, Channel};
use aim_update::hex;
use aim_update::trust::Trust;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::desk::Plan;
use crate::{Failure, record, told};

/// In the checkout, where git does not look.
pub const PLACE: &str = "target/parcel";
const CHANNEL: &str = "channel.json";
/// Without a signature: the spare key is on another computer.
pub const UNSIGNED: &str = "unsigned.json";
const SLIP: &str = "plan.json";
const SUMS: &str = "SHA256SUMS";

#[derive(Serialize, Deserialize)]
struct Slip {
    /// What the server showed when this was signed.
    replaces: String,
    /// Whether the packages are new. A share or a pause has none of its own.
    is_release: bool,
}

pub struct Parcel {
    pub folder: PathBuf,
    pub channel: Channel,
    /// Of the payload, as the record has it.
    pub sha256: String,
    pub replaces: String,
    is_release: bool,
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
    let slip = Slip { replaces: plan.replaces.clone(), is_release: !plan.builds.is_empty() };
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
    pub fn open(folder: &Path, trust: &Trust) -> Result<Parcel, Failure> {
        let read = |name: &str| fs::read(folder.join(name)).map_err(|e| told(&folder.join(name), e));
        if !folder.join(CHANNEL).exists() && folder.join(UNSIGNED).exists() {
            return Err(format!("{UNSIGNED} waits for the spare key: docs/RELEASES.md, \"Sign with the spare\""));
        }
        let bytes = read(CHANNEL)?;
        let channel = channel::open(&bytes, trust).map_err(|why| format!("{CHANNEL}: {why}"))?;
        let sha256 = record::mark(&channel::payload(&bytes).unwrap_or_default());
        let slip: Slip = serde_json::from_slice(&read(SLIP)?).map_err(|e| format!("{SLIP}: {e}"))?;
        let Slip { replaces, is_release } = slip;
        let parcel = Parcel { folder: folder.into(), channel, sha256, replaces, is_release };
        parcel.is_whole().map(|()| parcel)
    }

    /// The packages have lain here since they were signed.
    fn is_whole(&self) -> Result<(), Failure> {
        for package in self.packages() {
            let file = self.file(&package.path);
            let bytes = fs::read(&file).map_err(|e| told(&file, e))?;
            if hex::write(&Sha256::digest(&bytes)) != hex::write(&package.sha256) {
                return Err(format!("{} is not the file that was signed", file.display()));
            }
        }
        Ok(())
    }

    /// Those to upload: a share or a pause has none.
    pub fn packages(&self) -> &[aim_update::Package] {
        if self.is_release { self.channel.packages() } else { &[] }
    }

    pub fn file(&self, path: &str) -> PathBuf {
        self.folder.join(name(path))
    }

    pub fn channel_file(&self) -> PathBuf {
        self.folder.join(CHANNEL)
    }
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}
