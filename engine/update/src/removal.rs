//! The end of the app on this computer. The setup program's remover calls it through `--forget`: that
//! one stays as it was first installed, and this comes with every new version.

use std::fs::{self, File, TryLockError};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::helper;
use crate::home::{BUNDLE, Home, LICENCES};
use crate::{App, SYSTEM, fetch, names, process, swap};

/// Everything a package for this system ever had beside the program, files and folders. What goes out
/// of the package stays in here, for an app may have it since long ago. A bundle goes as a whole.
pub fn beside(system: &str) -> &'static [&'static str] {
    match system.split_once('-').map_or("", |(name, _)| name) {
        "windows" => &[LICENCES],
        "linux" => names::LINUX,
        _ => &["Contents"],
    }
}

/// For a virus scanner that is reading.
const TRIES: u32 = 40;
const NAP: Duration = Duration::from_millis(50);

/// What goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// This copy of the app: what the updater keeps for it alone, the downloads, and what came with the
    /// program but for the file by which the app knows its folder, since the player may still keep the app.
    /// The program itself runs. What is known of the server stays, and so does the way back of another copy. On
    /// Windows its own one stays too: the program goes after this one has ended, and may not go at all. Then the
    /// player still has it, and it may be one that does not run. See `Way`.
    Copy,
    /// What only the way back of this copy needs, once the program has gone from its place.
    Way,
    /// The player, and so all that the updater keeps for anybody. The app stays.
    Player,
}

/// The updater is at rest for as long as this lives.
pub struct Removal {
    updates: PathBuf,
    home: Option<Home>,
    /// The player's folder is a link. What it leads to may be anything, so nothing goes there.
    is_elsewhere: bool,
    _player: Option<File>,
    _app: Option<File>,
}

impl Removal {
    /// `None`: a new version is moving in at this moment.
    pub fn begin(app: &App, program: &Path) -> Option<Removal> {
        let updates = app.updates();
        let home = Home::of(program, &updates);
        let player = take(&updates.join("lock"))?;
        let beside = home.as_ref().map_or(Some(None), |home| take(&home.staging().join("lock")))?;
        // It holds nothing until it has seen the app go.
        let has_helper = |home: &Home| cfg!(windows) && process::is_open(&helper::place(home));
        if home.as_ref().is_some_and(has_helper) {
            return None;
        }
        let is_elsewhere = is_link(&app.player);
        Some(Removal { updates, home, is_elsewhere, _player: player, _app: beside })
    }

    /// Before anything of the player's goes: the program may stay after all, and be one that does not run. What it
    /// needs then must not go with the rest. An error: it would.
    pub fn keep_way_back(&self) -> io::Result<()> {
        self.home.as_ref().filter(|_| cfg!(windows)).map_or(Ok(()), swap::keep_beside)
    }

    pub fn clear(self, parts: &[Part]) -> io::Result<()> {
        let Removal { updates, home, is_elsewhere, _player, _app } = self;
        let is_copy = parts.contains(&Part::Copy);
        let mut all = Vec::new();
        if let Some(home) = &home {
            if !(is_copy && cfg!(windows)) {
                // For good: nobody is there any more who could need the way back.
                all.extend(swap::places(home));
            }
            if is_copy && !BUNDLE {
                let others = self::beside(SYSTEM).iter().filter(|name| **name != LICENCES);
                all.extend(others.map(|name| home.root().join(name)));
            }
        }
        if is_elsewhere {
            all.retain(|path| !path.starts_with(std::path::absolute(&updates).unwrap_or_default()));
        } else if parts.contains(&Part::Player) {
            all.push(updates);
        } else {
            // Another copy fetches it again.
            fetch::sweep(&updates, &[]);
        }
        // Once while nobody else gets in, and once more for the locks themselves.
        all.iter().for_each(|path| drop(remove(path)));
        drop((_player, _app));
        all.iter().map(|path| wipe(path)).fold(Ok(()), Result::and)
    }
}

pub fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|about| about.file_type().is_symlink())
}

/// That file, when nothing else is left. On Windows the remover takes it together with the program.
pub fn finish(app: &App, program: &Path) -> io::Result<()> {
    match Home::of(program, &app.updates()) {
        Some(home) if !cfg!(windows) && !BUNDLE => wipe(&home.root().join(LICENCES)),
        _ => Ok(()),
    }
}

/// This lock, if there is such a file. `None`: somebody has it and does not let go. One that cannot
/// be had for another reason holds nobody up.
fn take(lock: &Path) -> Option<Option<File>> {
    let Ok(file) = File::open(lock) else { return Some(None) };
    for _ in 0..TRIES {
        match file.try_lock() {
            Ok(()) => return Some(Some(file)),
            Err(TryLockError::WouldBlock) => std::thread::sleep(NAP),
            Err(TryLockError::Error(_)) => return Some(None),
        }
    }
    None
}

/// Removes a file or a folder with all that is in it. Of a link only the link goes: what it leads to
/// may be a disk of the player's. On Windows what somebody holds stays, everything else goes, and the
/// first of what stays is named.
pub fn wipe(path: &Path) -> io::Result<()> {
    soon(|| remove(path))
}

/// Removes one file, and nothing else that has its name: a folder stays with all that is in it, and that is
/// an error.
pub fn wipe_file(path: &Path) -> io::Result<()> {
    soon(|| match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(named(path, e)),
        _ => Ok(()),
    })
}

fn soon(what: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..TRIES {
        if what().is_ok() {
            return Ok(());
        }
        std::thread::sleep(NAP);
    }
    what()
}

fn named(path: &Path, why: io::Error) -> io::Error {
    io::Error::new(why.kind(), format!("{}: {why}", path.display()))
}

fn remove(path: &Path) -> io::Result<()> {
    let told = |e| named(path, e);
    let about = match fs::symlink_metadata(path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        about => about.map_err(told)?,
    };
    if !about.is_dir() {
        // On Windows a link to a folder goes the way of a folder.
        return fs::remove_file(path).or_else(|e| fs::remove_dir(path).map_err(|_| told(e)));
    }
    match fs::remove_dir_all(path) {
        // It stops at the first file that stays, but no link that comes meanwhile leads it astray.
        Err(_) if cfg!(windows) => remove_inside(path)?,
        done => return done.map_err(told),
    }
    fs::remove_dir(path).map_err(told)
}

/// All that can go. The folder is held meanwhile, so that nobody puts a link in its place.
#[cfg(windows)]
fn remove_inside(path: &Path) -> io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;

    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    };
    let told = |e| named(path, e);
    let mut how = File::options();
    // Nobody else can move or remove it, or write to it, which turning it into a link can take.
    how.read(true).share_mode(FILE_SHARE_READ);
    how.custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT);
    let folder = how.open(path).map_err(told)?;
    if !folder.metadata().map_err(told)?.is_dir() {
        return Err(told(io::Error::other("it is a link by now")));
    }
    let inside = fs::read_dir(path).map_err(told)?.flatten().map(|entry| remove(&entry.path()));
    // To the end, whatever stays on the way.
    inside.fold(Ok(()), Result::and)
}

#[cfg(not(windows))]
fn remove_inside(_: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

#[cfg(test)]
mod tests;
