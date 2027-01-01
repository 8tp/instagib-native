//! Files that are either the old version or the new one, in a folder of this user alone.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

#[cfg(windows)]
use crate::rights;

/// Makes the folder, and closes it to other accounts. A disk that knows no rights can't be closed, and
/// then `is_mine` says so.
pub fn private_folder(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    if !fs::symlink_metadata(path)?.is_dir() {
        return Err(io::Error::other("the folder for updates is none"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    // The player's own profile is closed already, and the folder an app was unpacked to may not be.
    #[cfg(windows)]
    if rights::is_owned(path) && !rights::is_ours_alone(path).unwrap_or(false) {
        let _ = rights::close(path);
    }
    Ok(())
}

/// A file that was made in a folder of ours and now lies in the app's own, where the rights are others: an
/// app that two accounts of a computer share stays one.
#[cfg(windows)]
pub fn open_as_around(path: &Path) {
    rights::take_over(path);
}

/// Here a file has the rights it was made with, wherever it goes.
#[cfg(not(windows))]
pub fn open_as_around(_: &Path) {}

/// Whether nothing on the way from `base` to this file is a link, as far as it is there. `base` itself may
/// be one: where a player keeps their folders is up to them. What nobody can look at is not straight. On
/// Windows everything that leads somewhere else counts as a link, a junction too.
pub fn is_straight(base: &Path, path: &Path) -> bool {
    let is_plain = |path: &Path| match fs::symlink_metadata(path) {
        Ok(about) => !about.file_type().is_symlink(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    };
    path.starts_with(base) && path.ancestors().take_while(|folder| *folder != base).all(is_plain)
}

/// A file or a link that has the name of a folder of ours goes. What the link leads to stays.
pub fn clear_way(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        // On Windows a link to a folder goes the way of a folder.
        Ok(about) if !about.is_dir() => fs::remove_file(path).or_else(|_| fs::remove_dir(path)),
        _ => Ok(()),
    }
}

/// One that is not there yet. Of somebody else's it is not made our own.
pub fn private_new(path: &Path) -> io::Result<()> {
    fs::create_dir(path)?;
    private_folder(path)
}

pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let half = path.with_extension("half");
    let write = || {
        let mut file = private(OpenOptions::new().write(true).create(true).truncate(true)).open(&half)?;
        file.write_all(bytes)?;
        file.sync_all()
    };
    // A full disk keeps nothing of it.
    patiently(write).and_then(|()| put(&half, path)).inspect_err(|_| drop(fs::remove_file(&half)))?;
    sync_name(path)
}

/// What is not there is said at once.
pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    patiently(|| fs::read(path))
}

#[cfg(unix)]
pub fn private(options: &mut OpenOptions) -> &mut OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600)
}

#[cfg(not(unix))]
pub fn private(options: &mut OpenOptions) -> &mut OpenOptions {
    options
}

/// So that a name that was changed stays changed when the power goes.
pub fn sync_folder(path: &Path) -> io::Result<()> {
    if cfg!(unix) { fs::File::open(path)?.sync_all() } else { Ok(()) }
}

/// The same for one file that has just got its name. Windows has no such thing for a folder: there a file
/// that is written out takes along what the disk has noted of its name.
fn sync_name(path: &Path) -> io::Result<()> {
    if cfg!(unix) {
        return sync_folder(path.parent().unwrap_or(path));
    }
    // Somebody may be reading it by now, and it is whole in any case.
    let _ = OpenOptions::new().write(true).open(path).and_then(|file| file.sync_all());
    Ok(())
}

/// Whether a file of ours in this folder, which is ours too, is known as ours afterwards. A stick, a
/// drive on the network or a disk of Windows under Linux may not keep whose it is, and then nothing
/// that was written down there would be believed.
pub fn keeps_ours(folder: &Path) -> bool {
    let file = folder.join("ours");
    write_whole(&file, b"x").is_ok()
        && [folder, &file].into_iter().all(|path| matches!(is_mine(path), Ok(true)))
        && fs::File::open(&file).is_ok_and(|f| f.try_lock().is_ok())
}

/// Moves `from` over `to`, which is there in full at every moment.
pub fn put(from: &Path, to: &Path) -> io::Result<()> {
    patiently(|| fs::rename(from, to))
}

/// Whether the disk has no room for it, or this account may not have more. Waiting does not help.
pub fn is_full(why: &io::Error) -> bool {
    /// ERROR_HANDLE_DISK_FULL, which has no name of its own here.
    const FULL: i32 = 39;
    matches!(why.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded)
        || cfg!(windows) && why.raw_os_error() == Some(FULL)
}

/// On Windows nobody can have a file that somebody else has just opened: a virus scanner a new one,
/// the app and its helper the one they talk through. Linux starts no program that somebody can still write
/// to, and for a moment that is every process which was started while it was written.
pub fn patiently<T>(mut what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let passes = |e: &io::Error| match e.kind() {
        io::ErrorKind::ExecutableFileBusy => true,
        io::ErrorKind::NotFound => false,
        _ => cfg!(windows) && !is_full(e),
    };
    for _ in 0..100 {
        match what() {
            Err(e) if passes(&e) => std::thread::sleep(std::time::Duration::from_millis(30)),
            done => return done,
        }
    }
    what()
}

/// Whether this account made it and nobody else may change it. A link is never mine. An error is neither
/// yes nor no: nobody could look.
#[cfg(unix)]
pub fn is_mine(path: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let about = fs::symlink_metadata(path)?;
    // SAFETY: it only says who runs this.
    let me = unsafe { libc::geteuid() };
    let is_closed = about.uid() == me && about.mode() & 0o022 == 0;
    Ok(!is_forgotten(path) && !about.file_type().is_symlink() && is_closed)
}

/// Whether this account made it, or an administrator, and nobody else may change it. A link is never mine.
/// An error is neither yes nor no: nobody could look.
#[cfg(windows)]
pub fn is_mine(path: &Path) -> io::Result<bool> {
    let is_link = patiently(|| fs::symlink_metadata(path))?.file_type().is_symlink();
    Ok(!is_forgotten(path) && !is_link && patiently(|| rights::is_ours_alone(path))?)
}

/// Whether `private_folder` can make it mine, if it is not yet. On Unix nobody has opened a folder of ours
/// but by hand.
#[cfg(unix)]
pub fn can_be_mine(path: &Path) -> bool {
    is_mine(path).unwrap_or(false)
}

/// On Windows it has the rights of the folder around it when somebody else has made it, such as the setup
/// program.
#[cfg(windows)]
pub fn can_be_mine(path: &Path) -> bool {
    let is_link = || fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink());
    !is_forgotten(path) && !is_link() && rights::is_owned(path)
}

/// A test's disk that does not keep whose this file is, or whose any is.
fn is_forgotten(path: &Path) -> bool {
    let is_so = |name: std::ffi::OsString| name == "all" || path.file_name() == Some(&name);
    cfg!(feature = "trial") && std::env::var_os("AIM_TRIAL_FORGETS").is_some_and(is_so)
}

/// Two folders change places in one step.
#[cfg(target_os = "macos")]
pub fn swap(one: &Path, two: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let name = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(io::Error::other);
    let (one, two) = (name(one)?, name(two)?);
    // SAFETY: both names end in a zero and live through the call.
    match unsafe { libc::renamex_np(one.as_ptr(), two.as_ptr(), libc::RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Whether they are on one disk, so that they can change places, and one of them is there whenever the
/// other is.
#[cfg(unix)]
pub fn is_one_disk(one: &Path, two: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    Ok(!is_apart() && fs::symlink_metadata(one)?.dev() == fs::symlink_metadata(two)?.dev())
}

#[cfg(windows)]
pub fn is_one_disk(one: &Path, two: &Path) -> io::Result<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetVolumePathNameW;
    let disk = |path: &Path| {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut disk = vec![0; name.len() + 8];
        // SAFETY: the name ends in a zero, and the room for the answer is as long as said.
        match unsafe { GetVolumePathNameW(name.as_ptr(), disk.as_mut_ptr(), disk.len() as u32) } {
            0 => Err(io::Error::last_os_error()),
            _ => {
                disk.truncate(disk.iter().position(|letter| *letter == 0).unwrap_or(disk.len()));
                Ok(String::from_utf16_lossy(&disk).to_lowercase())
            }
        }
    };
    Ok(!is_apart() && disk(one)? == disk(two)?)
}

/// A test says that the app lies on another disk than the player's folder.
fn is_apart() -> bool {
    cfg!(feature = "trial") && std::env::var_os("AIM_TRIAL_APART").is_some()
}

/// A whole app, with its links and rights. On the disk of a Mac a copy takes no room.
#[cfg(target_os = "macos")]
pub fn copy_all(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (from, to, kind) = (entry.path(), to.join(entry.file_name()), entry.file_type()?);
        if kind.is_dir() {
            copy_all(&from, &to)?;
        } else if kind.is_symlink() {
            std::os::unix::fs::symlink(fs::read_link(&from)?, &to)?;
        } else {
            fs::copy(&from, &to)?;
            fs::File::open(&to)?.sync_all()?;
        }
    }
    sync_folder(to)
}

/// Only a Mac has an app that is a folder.
#[cfg(not(target_os = "macos"))]
mod elsewhere {
    use super::{Path, io};

    pub fn swap(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn copy_all(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
#[cfg(not(target_os = "macos"))]
pub use elsewhere::{copy_all, swap};

#[cfg(all(test, windows))]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Duration;

    use super::*;
    use crate::helper;
    use crate::home::Home;
    use crate::journal::Journal;
    use crate::testing::{Folder, install};

    /// Nobody else may do anything with it meanwhile.
    fn hold(path: &Path, how: impl FnOnce() + Send) {
        let file = OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
        std::thread::scope(|s| {
            s.spawn(move || {
                std::thread::sleep(Duration::from_millis(200));
                drop(file);
            });
            how();
        });
    }

    #[test]
    fn a_file_that_somebody_has_open_is_waited_for() {
        let folder = Folder::new("disk-held");
        let path = folder.0.join("journal.json");
        write_whole(&path, b"one").unwrap();
        hold(&path, || assert_eq!(read(&path).unwrap(), b"one"));
        hold(&path, || write_whole(&path, b"two").unwrap());
        assert_eq!(read(&path).unwrap(), b"two");
        hold(&path, || assert!(!Journal::is_over(&folder.0), "it is there"));
        hold(&path, || Journal::end(&folder.0).unwrap());
        assert!(Journal::is_over(&folder.0) && read(&path).is_err());
        // The one that is written first may be looked at as well.
        write_whole(&path, b"three").unwrap();
        let half = path.with_extension("half");
        fs::write(&half, "left").unwrap();
        hold(&half, || write_whole(&path, b"four").unwrap());
        assert_eq!(read(&path).unwrap(), b"four");
    }

    /// `FileOpen … a`, by which the setup program takes its turn: others may only read.
    #[test]
    fn a_setup_program_and_the_updater_keep_each_other_out() {
        let folder = Folder::new("disk-setup");
        let home = Home::of(&install(&folder.0, "Instagib", b"x"), &folder.0.join("updates")).unwrap();
        let setup = || {
            fs::create_dir_all(home.staging()).unwrap();
            let mut how = OpenOptions::new();
            how.read(true).write(true).create(true).truncate(false).share_mode(1).open(home.staging().join("lock"))
        };
        let first = setup().unwrap();
        assert!(helper::hold(&home).is_none() && setup().is_err());
        drop(first);
        let ours = helper::hold(&home).unwrap();
        assert!(setup().is_err());
        drop(ours);
        drop(setup().unwrap());
    }
}
