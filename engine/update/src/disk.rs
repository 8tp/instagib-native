//! Files that are either the old version or the new one, in a folder of this user alone.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// Makes the folder. On Windows the user's profile keeps other accounts out already.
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
    Ok(())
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
    let mut file = private(OpenOptions::new().write(true).create(true).truncate(true)).open(&half)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    put(&half, path)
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

/// So that a name that was changed stays changed when the power goes. Windows sees to it itself.
pub fn sync_folder(path: &Path) -> io::Result<()> {
    if cfg!(unix) { fs::File::open(path)?.sync_all() } else { Ok(()) }
}

/// Whether a file of ours in this folder, which is ours too, is known as ours afterwards. A stick, a
/// drive on the network or a disk of Windows under Linux may not keep whose it is, and then nothing
/// that was written down there would be believed.
pub fn keeps_ours(folder: &Path) -> bool {
    let file = folder.join("ours");
    write_whole(&file, b"x").is_ok()
        && is_mine(folder)
        && is_mine(&file)
        && fs::File::open(&file).is_ok_and(|f| f.try_lock().is_ok())
}

/// Moves `from` over `to`, which is there in full at every moment.
pub fn put(from: &Path, to: &Path) -> io::Result<()> {
    patiently(|| fs::rename(from, to))
}

/// On Windows nobody can have a file that somebody else has just opened: a virus scanner a new one,
/// the app and its helper the one they talk through.
pub fn patiently<T>(what: impl Fn() -> io::Result<T>) -> io::Result<T> {
    let mut tries = if cfg!(windows) { 100 } else { 1 };
    loop {
        tries -= 1;
        match what() {
            Err(e) if tries > 0 && e.kind() != io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            done => return done,
        }
    }
}

/// Whether this account made it and nobody else may change it. A link is never mine.
#[cfg(unix)]
pub fn is_mine(path: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    if is_forgotten(path) {
        return false;
    }
    // SAFETY: it only says who runs this.
    let me = unsafe { libc::geteuid() };
    fs::symlink_metadata(path).is_ok_and(|m| !m.file_type().is_symlink() && m.uid() == me && m.mode() & 0o022 == 0)
}

/// Whether this account made it, or an administrator. Who else may change it is up to the app's own
/// folder around it, and whoever may do that can change the program as well.
#[cfg(windows)]
pub fn is_mine(path: &Path) -> bool {
    !is_forgotten(path) && !fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) && owner::is_ours(path)
}

/// A test's disk that does not keep whose this file is, or whose any is.
fn is_forgotten(path: &Path) -> bool {
    let is_so = |name: std::ffi::OsString| name == "all" || path.file_name() == Some(&name);
    cfg!(feature = "trial") && std::env::var_os("AIM_TRIAL_FORGETS").is_some_and(is_so)
}

#[cfg(windows)]
mod owner {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree};
    use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows_sys::Win32::Security::{
        EqualSid, GetTokenInformation, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PSID, TOKEN_QUERY, TOKEN_USER,
        TokenUser, WinBuiltinAdministratorsSid,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    pub fn is_ours(path: &Path) -> bool {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let (mut owner, mut all) = (null_mut(), null_mut());
        // SAFETY: the name ends in a zero, and only the two places for an answer are written to.
        let failed = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION,
                &mut owner,
                null_mut(),
                null_mut(),
                null_mut(),
                &mut all,
            )
        };
        if failed != 0 {
            return false;
        }
        // SAFETY: the owner is good for as long as `all` is, which is freed once and not used again. A
        // disk that keeps no owner names none.
        unsafe {
            let ours = !owner.is_null() && (IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0 || is_me(owner));
            LocalFree(all);
            ours
        }
    }

    /// # Safety
    /// `owner` is a valid SID.
    unsafe fn is_me(owner: PSID) -> bool {
        let mut token = null_mut();
        // Room for the head and the longest SID there is.
        let mut about = [0u64; 16];
        let mut long = 0;
        // SAFETY: this process's own token, closed again; the room is as long as said and aligned
        // for what comes into it.
        unsafe {
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let room = size_of_val(&about) as u32;
            let known = GetTokenInformation(token, TokenUser, about.as_mut_ptr().cast(), room, &mut long) != 0;
            CloseHandle(token);
            known && EqualSid(owner, (*about.as_ptr().cast::<TOKEN_USER>()).User.Sid) != 0
        }
    }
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

/// Whether they are on one disk, so that they can change places.
#[cfg(target_os = "macos")]
pub fn is_one_disk(one: &Path, two: &Path) -> io::Result<bool> {
    use std::os::unix::fs::MetadataExt;
    let apart = cfg!(feature = "trial") && std::env::var_os("AIM_TRIAL_APART").is_some();
    Ok(!apart && fs::symlink_metadata(one)?.dev() == fs::symlink_metadata(two)?.dev())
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

    pub fn is_one_disk(_: &Path, _: &Path) -> io::Result<bool> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub fn copy_all(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
#[cfg(not(target_os = "macos"))]
pub use elsewhere::{copy_all, is_one_disk, swap};

#[cfg(all(test, windows))]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Duration;

    use super::*;
    use crate::journal::Journal;
    use crate::testing::Folder;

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
    }
}
