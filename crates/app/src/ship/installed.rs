//! What "Installed apps" says about a copy the setup program put here. An update changes the program
//! and nothing else, so the program itself says which version it is.

use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW,
    RegOpenKeyExW, RegSetValueExW,
};

/// Written by `tools/windows-setup/setup.nsi`.
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Instagib Arena";
const MOST_LETTERS: usize = 1024;

pub fn tell_version(version: &str) {
    let program = std::env::current_exe().unwrap_or_default();
    if let Some(folder) = program.parent() {
        tell(KEY, folder, version);
    }
}

/// Another copy, as from the zip, says nothing about the one that is installed.
fn tell(key: &str, folder: &Path, version: &str) {
    let Some(key) = Key::open(key) else { return };
    if key.get("InstallLocation").is_some_and(|at| PathBuf::from(at) == folder)
        && key.get("DisplayVersion").is_some_and(|said| said != version)
    {
        key.set("DisplayVersion", version);
    }
}

struct Key(HKEY);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

impl Key {
    fn open(name: &str) -> Option<Key> {
        let (name, mut key) = (wide(name), null_mut());
        // SAFETY: the name ends in a zero, and the key is ours to close.
        let done =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, name.as_ptr(), 0, KEY_QUERY_VALUE | KEY_SET_VALUE, &mut key) };
        (done == ERROR_SUCCESS).then_some(Key(key))
    }

    fn get(&self, name: &str) -> Option<String> {
        let (name, mut text) = (wide(name), [0u16; MOST_LETTERS]);
        let mut bytes = size_of_val(&text) as u32;
        // SAFETY: the buffer is ours and as long as said; what comes back ends in a zero.
        let done = unsafe {
            RegGetValueW(self.0, null(), name.as_ptr(), RRF_RT_REG_SZ, null_mut(), text.as_mut_ptr().cast(), &mut bytes)
        };
        let long = (bytes as usize / 2).checked_sub(1)?;
        (done == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..long]))
    }

    fn set(&self, name: &str, value: &str) {
        let (name, value) = (wide(name), wide(value));
        // SAFETY: both end in a zero, and the length counts it. A refusal leaves the old text.
        unsafe {
            RegSetValueExW(self.0, name.as_ptr(), 0, REG_SZ, value.as_ptr().cast(), size_of_val(&value[..]) as u32)
        };
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: open since `open`, and closed once.
        unsafe { RegCloseKey(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Registry::{RegCreateKeyW, RegDeleteKeyW};

    #[test]
    fn only_the_installed_copy_says_its_version() {
        let name = format!(r"Software\instagib-test-{}", std::process::id());
        let mut made = null_mut();
        // SAFETY: the name ends in a zero, and the key is closed below.
        assert_eq!(unsafe { RegCreateKeyW(HKEY_CURRENT_USER, wide(&name).as_ptr(), &mut made) }, ERROR_SUCCESS);
        let key = Key(made);
        let folder = Path::new(r"C:\Users\a player\AppData\Local\Programs\Instagib Arena");
        tell(&name, folder, "0.0.3");
        assert_eq!(key.get("DisplayVersion"), None, "nothing is installed");
        key.set("InstallLocation", &folder.display().to_string());
        key.set("DisplayVersion", "0.0.2");
        tell(&name, Path::new(r"D:\Instagib Arena"), "0.0.3");
        assert_eq!(key.get("DisplayVersion").as_deref(), Some("0.0.2"));
        tell(&name, folder, "0.0.3");
        assert_eq!(key.get("DisplayVersion").as_deref(), Some("0.0.3"));
        drop(key);
        // SAFETY: as above; it is this test's own key.
        unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, wide(&name).as_ptr()) };
    }
}
