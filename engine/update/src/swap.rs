//! One version takes the other's place, and gives it back.
//!
//! On Windows and Linux file by file, each new one moved over the old one in a single step and the
//! program last; on a Mac the whole app in a single step. So a player who starts the app at any
//! moment starts one of the two. A program must therefore run whichever of its other files are there.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::disk;
use crate::home::{self, BUNDLE, Home, PROGRAM};
use crate::journal::{self, Build, Journal, State};

/// Only while an app that lies on another disk than the player's folder changes places.
const BESIDE: &str = "-change";

/// Unpacked and checked.
pub fn new(staging: &Path) -> PathBuf {
    staging.join("new")
}

/// The version before.
pub fn old(staging: &Path) -> PathBuf {
    staging.join("old")
}

/// Everything that can be done while the old version is still in its place: a whole copy of it, and
/// what is to be done.
pub fn prepare(home: &Home, files: Vec<String>, from: Build, to: Build, helper: PathBuf) -> io::Result<Journal> {
    let staging = home.staging();
    let half = staging.join("old.tmp");
    let mut files = if BUNDLE { Vec::new() } else { files };
    files.sort_by_key(|f| f == PROGRAM);
    let mut added = Vec::new();
    if BUNDLE {
        disk::copy_all(home.root(), &half)?;
    } else {
        fs::create_dir(&half)?;
        for name in &files {
            let there = home.root().join(name);
            if there.exists() { keep(&there, &half.join(name))? } else { added.push(name.clone()) }
        }
        disk::sync_folder(&half)?;
    }
    disk::put(&half, &old(staging))?;
    journal::keep_room(staging)?;
    disk::sync_folder(staging)?;
    let more = serde_json::Map::new();
    let (starts, undos, shown, stuck) = (0, 0, false, false);
    Ok(Journal { from, to, state: State::Swapping, starts, shown, helper, files, added, stuck, undos, more })
}

fn keep(there: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(to))?;
    // Two names for one file cost nothing; not every disk knows them.
    if fs::hard_link(there, to).is_err() {
        fs::copy(there, to)?;
        fs::File::options().write(true).open(to)?.sync_all()?;
    }
    Ok(())
}

/// Moves the new version in. When it fails, everything is where it was. Once the program has moved
/// it has not failed, whatever comes after: the next start finds out where it stands.
pub fn go(home: &Home, journal: &mut Journal) -> io::Result<()> {
    let staging = home.staging();
    journal.write(staging)?;
    // Nobody would find the way back by one that is not believed.
    if Journal::read(staging).as_ref() != Some(&*journal) {
        Journal::end(staging)?;
        return Err(io::Error::other("the journal does not come back as it was written"));
    }
    crate::step("journal");
    if let Err(e) = move_in(home, journal) {
        // Whatever cannot be put back now is put back by the next start.
        if back(home, journal, false).is_ok() {
            Journal::end(staging)?;
        }
        return Err(e);
    }
    let _ = journal.set(State::Trial, staging);
    Ok(())
}

fn move_in(home: &Home, journal: &Journal) -> io::Result<()> {
    let staging = home.staging();
    if BUNDLE {
        trade(home, &new(staging))?;
        crate::step("swapped");
        return Ok(());
    }
    for name in &journal.files {
        let to = home.root().join(name);
        fs::create_dir_all(to.parent().unwrap_or(home.root()))?;
        disk::put(&new(staging).join(name), &to)?;
        disk::open_as_around(&to);
        crate::step(if name == PROGRAM { "program" } else { "file" });
    }
    let _ = disk::sync_folder(home.root());
    Ok(())
}

/// On a Mac: the app in this folder takes the place of the one that is there, in one step. What was
/// there is no use any more, wherever it ends up.
fn trade(home: &Home, from: &Path) -> io::Result<()> {
    let around = home.root().parent().unwrap_or(home.root());
    if disk::is_one_disk(from, around)? {
        disk::swap(from, home.root())?;
    } else {
        // Two disks: it has to lie beside the app first, where nobody else can reach into it.
        let beside = home.beside(BESIDE);
        sweep(&beside)?;
        disk::private_new(&beside)?;
        let whole = beside.join("app");
        disk::copy_all(from, &whole)
            .and_then(|()| {
                crate::step("copied");
                disk::swap(&whole, home.root())
            })
            .inspect_err(|_| {
                let _ = sweep(&beside);
            })?;
        let _ = sweep(&beside);
    }
    let _ = disk::sync_folder(around);
    Ok(())
}

/// What a copy that was cut short has left beside the app. Somebody else's stays, and is in the way.
fn sweep(beside: &Path) -> io::Result<()> {
    if disk::is_mine(beside) { fs::remove_dir_all(beside) } else { Ok(()) }
}

/// The program of the version before, which is the one that runs now and brings itself back.
pub struct Before(Vec<u8>);

impl Before {
    /// As soon as it has started: once the new version is in, its name is the name of that one.
    pub fn this() -> io::Result<Before> {
        // Linux has the file itself under this name, whatever became of its own.
        let place = if cfg!(target_os = "linux") { "/proc/self/exe".into() } else { home::this_program() };
        disk::read(&place).map(Before)
    }

    pub fn is_at(&self, place: &Path) -> bool {
        disk::read(place).is_ok_and(|bytes| bytes == self.0)
    }

    /// Sees to it that it waits beside the app, or is in its place already. A virus scanner may have taken
    /// it away, and then it is still known here.
    pub fn mend(&self, home: &Home) -> io::Result<()> {
        let waits = old(home.staging()).join(PROGRAM);
        if self.is_at(&waits) || self.is_at(&home.program()) {
            return Ok(());
        }
        // All the rest of the app is in there, and not in the program.
        if BUNDLE && !old(home.staging()).join("Contents/Info.plist").is_file() {
            return Err(io::Error::other("the version before is not there any more"));
        }
        fs::create_dir_all(waits.parent().unwrap_or(&waits))?;
        let again = waits.with_extension("again");
        disk::write_whole(&again, &self.0)?;
        // Before it has the name, for by that it counts as done.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&again, fs::Permissions::from_mode(0o755))?;
        }
        disk::put(&again, &waits)
    }
}

/// Puts the old version back. It can be called again after it was cut short. `whole`: the new
/// program is in place, and the old one goes there last.
pub fn back(home: &Home, journal: &Journal, whole: bool) -> io::Result<()> {
    let staging = home.staging();
    if BUNDLE {
        // Without the swap there is nothing to take back.
        if whole {
            trade(home, &old(staging))?;
            crate::step("swapped back");
        }
        return Ok(());
    }
    for name in &journal.files {
        let (from, to) = (old(staging).join(name), home.root().join(name));
        if journal.added.contains(name) {
            let _ = fs::remove_file(to);
        } else if from.exists() && (whole || name != PROGRAM) {
            disk::put(&from, &to)?;
        }
        crate::step(if name == PROGRAM { "program back" } else { "file back" });
    }
    disk::sync_folder(home.root())
}

/// This old program was started in the moment of the change: the new one is in its place and has yet
/// to be tried, for which it needs the way back.
pub fn has_passed(home: &Home, me: &Build) -> bool {
    let staging = home.staging();
    let journal = Journal::read(staging).filter(|j| j.state == State::Trial && j.from == *me);
    // Unless somebody has put the old one there again by hand.
    journal.is_some() && fs::read(home.program()).ok() != fs::read(old(staging).join(PROGRAM)).ok()
}

/// Nothing of it is needed any more. What cannot go now goes after the next start.
pub fn clear(home: &Home) {
    if Journal::end(home.staging()).is_ok() {
        let _ = fs::remove_dir_all(home.staging());
        if BUNDLE {
            let _ = sweep(&home.beside(BESIDE));
        }
    }
}
