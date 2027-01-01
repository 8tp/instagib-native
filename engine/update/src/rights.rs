//! Whose a file is on Windows, and who else may change it. A file beside the app has the rights of the
//! folder it lies in, and under `C:\Games` every account of the computer may write.

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_ALL, GENERIC_WRITE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, EqualSid, GetAce, GetSecurityDescriptorDacl,
    GetTokenInformation, INHERIT_ONLY_ACE, IsWellKnownSid, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, TOKEN_QUERY, TOKEN_USER, TokenUser, UNPROTECTED_DACL_SECURITY_INFORMATION,
    WinBuiltinAdministratorsSid, WinCreatorOwnerRightsSid, WinLocalSystemSid,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_APPEND_DATA, FILE_DELETE_CHILD, FILE_WRITE_ATTRIBUTES, FILE_WRITE_DATA, WRITE_DAC, WRITE_OWNER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// With any of these somebody can change the file, put another one in its place or make a link of it.
const CHANGES: u32 = FILE_WRITE_DATA
    | FILE_APPEND_DATA
    | FILE_WRITE_ATTRIBUTES
    | FILE_DELETE_CHILD
    | DELETE
    | WRITE_DAC
    | WRITE_OWNER
    | GENERIC_WRITE
    | GENERIC_ALL;
/// The two plain kinds of a line in a list of rights.
const ALLOWS: u8 = 0;
const DENIES: u8 = 1;

/// Whether this account made it, or an administrator.
pub fn is_owned(path: &Path) -> bool {
    About::of(path).is_ok_and(|about| about.is_owned())
}

/// Whether, besides, nobody else may change it. An error: Windows does not say.
pub fn is_ours_alone(path: &Path) -> io::Result<bool> {
    About::of(path).map(|about| about.is_owned() && about.is_closed())
}

/// Takes it away from everybody but this account, the administrators and Windows itself, with all that will
/// ever lie in it. What the folder around it says does not count any more.
pub fn close(path: &Path) -> bool {
    let Some(me) = with_me(text_of).flatten() else { return false };
    set(path, &format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;{me})"))
}

/// Gives it the rights of the folder it lies in, and none of its own.
pub fn take_over(path: &Path) -> bool {
    // With no line of its own, Windows writes down the ones from around it.
    put(path, "D:", UNPROTECTED_DACL_SECURITY_INFORMATION)
}

/// The rights as Windows writes them in one line, and nothing from the folder around it.
pub fn set(path: &Path, rights: &str) -> bool {
    put(path, rights, PROTECTED_DACL_SECURITY_INFORMATION)
}

fn put(path: &Path, rights: &str, how: u32) -> bool {
    let (name, rights) = (wide(path.as_os_str()), wide(rights.as_ref()));
    let (mut all, mut list): (PSECURITY_DESCRIPTOR, *mut ACL) = (null_mut(), null_mut());
    let (mut is_there, mut is_usual) = (0, 0);
    // SAFETY: both texts end in a zero, and only the places for an answer are written to. The list lies in
    // `all`, which is freed once, after the last use.
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(rights.as_ptr(), SDDL_REVISION_1, &mut all, null_mut())
            == 0
        {
            return false;
        }
        let what = DACL_SECURITY_INFORMATION | how;
        let done = GetSecurityDescriptorDacl(all, &mut is_there, &mut list, &mut is_usual) != 0
            && SetNamedSecurityInfoW(name.as_ptr(), SE_FILE_OBJECT, what, null_mut(), null_mut(), list, null()) == 0;
        LocalFree(all);
        done
    }
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

/// What Windows knows of a file. The two others point into `all`.
struct About {
    all: PSECURITY_DESCRIPTOR,
    owner: PSID,
    rights: *mut ACL,
}

impl Drop for About {
    fn drop(&mut self) {
        // SAFETY: Windows gave it out to be freed in this way, and it is not used again.
        unsafe { LocalFree(self.all) };
    }
}

impl About {
    fn of(path: &Path) -> io::Result<About> {
        let name = wide(path.as_os_str());
        let mut about = About { all: null_mut(), owner: null_mut(), rights: null_mut() };
        // SAFETY: the name ends in a zero, and only the places for an answer are written to.
        let failed = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut about.owner,
                null_mut(),
                &mut about.rights,
                null_mut(),
                &mut about.all,
            )
        };
        if failed == 0 { Ok(about) } else { Err(io::Error::from_raw_os_error(failed as i32)) }
    }

    /// A disk that keeps no owner names none.
    fn is_owned(&self) -> bool {
        // SAFETY: where there is an owner, it is a valid SID for as long as this lives.
        !self.owner.is_null() && unsafe { is_one_of_us(self.owner) }
    }

    /// Nobody else may change it. Without a list everybody may do everything.
    fn is_closed(&self) -> bool {
        // SAFETY: null, or a list that is valid for as long as this lives.
        let Some(list) = (unsafe { self.rights.as_ref() }) else { return false };
        (0..u32::from(list.AceCount)).all(|n| {
            let mut line = null_mut();
            // SAFETY: the list is valid. Every line begins with such a head, and the plain kinds have a SID
            // from `SidStart` on.
            unsafe {
                if GetAce(list, n, &mut line) == 0 {
                    return false;
                }
                let head = &*line.cast::<ACE_HEADER>();
                if head.AceType == DENIES || u32::from(head.AceFlags) & INHERIT_ONLY_ACE != 0 {
                    return true;
                }
                let line = line.cast::<ACCESS_ALLOWED_ACE>();
                // One with conditions is not looked into.
                head.AceType == ALLOWS
                    && ((*line).Mask & CHANGES == 0 || is_one_of_us((&raw mut (*line).SidStart).cast()))
            }
        })
    }
}

/// This account, whoever owns the file, or those who may do everything anyway.
///
/// # Safety
/// `who` is a valid SID.
unsafe fn is_one_of_us(who: PSID) -> bool {
    // SAFETY: as the caller says.
    unsafe {
        [WinBuiltinAdministratorsSid, WinLocalSystemSid, WinCreatorOwnerRightsSid]
            .into_iter()
            .any(|known| IsWellKnownSid(who, known) != 0)
            || with_me(|me| EqualSid(who, me) != 0).unwrap_or(false)
    }
}

/// Hands over the SID of the account this runs in.
fn with_me<T>(what: impl FnOnce(PSID) -> T) -> Option<T> {
    let mut token = null_mut();
    // Room for the head and the longest SID there is.
    let mut about = [0u64; 16];
    let mut long = 0;
    // SAFETY: this process's own token, closed again; the room is as long as said and aligned for what comes
    // into it, and it lives through the call of `what`.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let room = size_of_val(&about) as u32;
        let known = GetTokenInformation(token, TokenUser, about.as_mut_ptr().cast(), room, &mut long) != 0;
        CloseHandle(token);
        known.then(|| what((*about.as_ptr().cast::<TOKEN_USER>()).User.Sid))
    }
}

/// "S-1-5-21-…"
fn text_of(who: PSID) -> Option<String> {
    let mut text = null_mut();
    // SAFETY: a valid SID from `with_me`. What comes back ends in a zero and is freed once.
    unsafe {
        if ConvertSidToStringSidW(who, &mut text) == 0 {
            return None;
        }
        let long = (0..).take_while(|n| *text.add(*n) != 0).count();
        let said = String::from_utf16(std::slice::from_raw_parts(text, long)).ok();
        LocalFree(text.cast());
        said
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk;
    use crate::testing::Folder;

    fn is_mine(path: &Path) -> bool {
        disk::is_mine(path).unwrap()
    }

    /// As a folder under `C:\Games` comes: whoever has an account may put files into it.
    #[test]
    fn a_folder_that_others_can_write_to_is_closed_or_not_believed() {
        let folder = Folder::new("rights");
        // Under Wine nothing takes over the rights of the folder around it.
        let is_windows = std::env::var_os("WINEPREFIX").is_none();
        let (open, file) = (folder.0.join("open"), folder.0.join("open/journal.json"));
        std::fs::create_dir(&open).unwrap();
        assert!(set(&open, "D:P(A;OICI;FA;;;WD)"), "everybody");
        std::fs::write(&file, "x").unwrap();
        assert!(is_owned(&open) && !is_ours_alone(&open).unwrap() && !is_mine(&open));
        assert_eq!((is_owned(&file), is_mine(&file)), (true, !is_windows));
        assert!(set(&open, "D:P(A;OICI;FRFX;;;WD)(A;OICI;FA;;;OW)"), "others may look");
        assert!(is_ours_alone(&open).unwrap());
        assert!(set(&open, "D:P(A;OICI;FA;;;WD)"));
        disk::private_folder(&open).unwrap();
        std::fs::write(open.join("new"), "x").unwrap();
        assert!([&open, &open.join("new")].into_iter().all(|path| is_mine(path)));
        assert!(disk::is_mine(&open.join("none")).is_err(), "nobody knows whose that is");
        // What moves out of it is everybody's again, like all that lies there.
        let around = folder.0.join("app");
        std::fs::create_dir(&around).unwrap();
        assert!(set(&around, "D:P(A;OICI;FA;;;WD)"));
        let moved = around.join("program");
        std::fs::rename(open.join("new"), &moved).unwrap();
        assert!(is_mine(&moved), "it keeps its rights");
        disk::open_as_around(&moved);
        assert!(!is_windows || is_owned(&moved) && !is_mine(&moved));
    }
}
