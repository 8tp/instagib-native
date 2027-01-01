//! A package, a piece at a time, into a file that is only given its name once it is the signed one.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::web::{Trouble, Web};
use crate::{Package, disk, hex};

/// As much as the server is asked for at once, so no more than this is on its way when a run begins.
const PIECE: u64 = 1 << 20;
const BLOCK: usize = 16 * 1024;
/// Bytes in a second: a package takes some seconds, and the line stays free for others.
const PACE: f64 = 4e6;
const NAP: Duration = Duration::from_millis(20);

/// Open while the player is in the menus. A run closes it with one store.
#[derive(Debug, Default)]
pub struct Gate {
    open: AtomicBool,
    /// What is under way is not wanted any more.
    called_off: AtomicBool,
}

impl Gate {
    /// True when that is something new.
    pub fn set(&self, open: bool) -> bool {
        let new = self.is_open() != open;
        if new {
            self.open.store(open, Ordering::Relaxed);
        }
        new
    }

    pub fn is_open(&self) -> bool {
        self.open.load(Ordering::Relaxed)
    }

    pub fn call_off(&self, yes: bool) {
        self.called_off.store(yes, Ordering::Relaxed);
    }

    fn pass(&self) -> Result<(), Trouble> {
        let on = self.is_open() && !self.called_off.load(Ordering::Relaxed);
        if on { Ok(()) } else { Err(Trouble::Stopped) }
    }
}

/// Where the package lies once it is whole. The names are ours, not the server's.
pub fn place(folder: &Path, package: &Package) -> PathBuf {
    folder.join(format!("{}.package", hex::write(&package.sha256[..12])))
}

/// Fetches what is still missing and returns where the signed file lies. `told` hears how many bytes
/// are there.
pub fn fetch(
    web: &Web,
    package: &Package,
    folder: &Path,
    gate: &Gate,
    told: &mut dyn FnMut(u64),
) -> Result<PathBuf, Trouble> {
    let whole = place(folder, package);
    let part = whole.with_extension("part");
    sweep(folder, &[&whole, &part]);
    if is_signed(&whole, package, gate)? {
        return Ok(whole);
    }
    loop {
        let first = load(web, package, &part, gate, told).inspect_err(|_| {
            if fs::symlink_metadata(&part).is_ok_and(|m| m.len() == 0) {
                let _ = fs::remove_file(&part);
            }
        })?;
        if is_signed(&part, package, gate)? {
            break;
        }
        let _ = fs::remove_file(&part);
        // What an earlier start has left may have been damaged when the power went. Once more, then.
        if first == 0 {
            return Err(Trouble::Spoiled);
        }
    }
    disk::put(&part, &whole).map_err(disk)?;
    Ok(whole)
}

/// Says how much of it was here before.
fn load(web: &Web, package: &Package, part: &Path, gate: &Gate, told: &mut dyn FnMut(u64)) -> Result<u64, Trouble> {
    let usable = |m: &fs::Metadata| m.is_file() && m.len() <= package.size;
    let first = fs::symlink_metadata(part).ok().filter(usable).map_or(0, |m| m.len());
    if first == 0 {
        let _ = fs::remove_file(part);
    }
    let mut file = disk::private(OpenOptions::new().append(true).create(true)).open(part).map_err(disk)?;
    let (began, mut done) = (Instant::now(), first);
    told(done);
    while done < package.size {
        gate.pass()?;
        let len = PIECE.min(package.size - done);
        let mut piece = web.piece(package, done, len)?;
        let end = done + len;
        let mut block = [0; BLOCK];
        while done < end {
            let n = piece.read(&mut block).map_err(|e| Trouble::Offline(e.to_string()))?;
            gate.pass()?;
            if n == 0 {
                return Err(Trouble::Offline("it broke off".into()));
            }
            write(&mut file, &block[..n], part)?;
            done += n as u64;
            told(done);
            keep_pace(began, done - first, gate)?;
        }
    }
    file.sync_all().map_err(disk)?;
    Ok(first)
}

/// A full disk keeps nothing of it.
fn write(file: &mut File, bytes: &[u8], part: &Path) -> Result<(), Trouble> {
    file.write_all(bytes).map_err(|e| {
        let _ = fs::remove_file(part);
        disk(e)
    })
}

fn keep_pace(began: Instant, done: u64, gate: &Gate) -> Result<(), Trouble> {
    let due = Duration::from_secs_f64(done as f64 / PACE);
    while let Some(early) = due.checked_sub(began.elapsed()).filter(|d| !d.is_zero()) {
        gate.pass()?;
        std::thread::sleep(early.min(NAP));
    }
    Ok(())
}

/// Whether this file is there and the one the channel names, to the last byte.
pub fn is_signed(file: &Path, package: &Package, gate: &Gate) -> Result<bool, Trouble> {
    if !fs::symlink_metadata(file).is_ok_and(|m| m.is_file() && m.len() == package.size) {
        return Ok(false);
    }
    let mut from = File::open(file).map_err(disk)?;
    let (mut hash, mut block) = (Sha256::new(), vec![0; 1 << 18]);
    loop {
        gate.pass()?;
        match from.read(&mut block).map_err(disk)? {
            0 => return Ok(hash.finalize().as_slice() == package.sha256),
            n => hash.update(&block[..n]),
        }
    }
}

/// The whole file, if it is the signed one: what was checked is what is used, whatever happens to
/// the file meanwhile.
pub fn signed_bytes(file: &Path, package: &Package) -> Result<Vec<u8>, Trouble> {
    let mut bytes = Vec::new();
    File::open(file).and_then(|f| f.take(package.size + 1).read_to_end(&mut bytes)).map_err(disk)?;
    let is_it = bytes.len() as u64 == package.size && Sha256::digest(&bytes).as_slice() == package.sha256;
    if is_it { Ok(bytes) } else { Err(Trouble::Spoiled) }
}

/// Earlier packages are no use any more.
pub fn sweep(folder: &Path, keep: &[&Path]) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let ours = path.extension().is_some_and(|e| e == "part" || e == "package");
        if ours && !keep.contains(&path.as_path()) {
            let _ = fs::remove_file(path);
        }
    }
}

fn disk(err: std::io::Error) -> Trouble {
    Trouble::Disk(err.to_string())
}

#[cfg(test)]
mod tests;
