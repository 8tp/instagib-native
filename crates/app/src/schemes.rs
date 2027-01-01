//! Tells the system that links such as `instagib://join/KJ4PX` are ours, and Discord's own for the game:
//! with that one it starts us when somebody presses Join there. On macOS the app's `Info.plist` says so,
//! and the links come to the running app: `window.rs`.

use std::path::Path;

/// What the program is started with for a link. Nothing behind the one word that follows is read, so a
/// link cannot bring options of its own.
pub const OPTION: &str = "--link";

/// Ours, and Discord's for this number.
pub fn names(discord: &str) -> Vec<String> {
    let theirs = ig_presence::is_application(discord).then(|| format!("discord-{discord}"));
    std::iter::once("instagib".to_owned()).chain(theirs).collect()
}

/// For this player alone, and only what is not there yet. Takes a moment: not for the game's thread.
pub fn register(program: &Path, discord: &str) -> std::io::Result<()> {
    system::register(program, &names(discord))
}

/// Takes back what leads to this program, and leaves what leads to another copy.
pub fn forget(program: &Path, discord: &str) -> std::io::Result<()> {
    system::forget(program, &names(discord))
}

#[cfg(windows)]
mod system {
    use std::io;
    use std::path::Path;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn path(scheme: &str) -> String {
        format!("Software\\Classes\\{scheme}")
    }

    fn command(program: &Path) -> String {
        // No name of a file has a quote in it on Windows.
        format!("\"{}\" {} \"%1\"", program.display(), super::OPTION)
    }

    fn read(key: &str, name: &str) -> Option<String> {
        let (key, name, mut text) = (wide(key), wide(name), vec![0u16; 1024]);
        let mut bytes = (text.len() * 2) as u32;
        // SAFETY: both names end in a zero, and the buffer is as long as said.
        let code = unsafe {
            let (to, none) = (text.as_mut_ptr().cast(), std::ptr::null_mut());
            RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, none, to, &mut bytes)
        };
        let end = text.iter().position(|c| *c == 0)?;
        (code == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&text[..end]))
    }

    fn write(key: &str, name: &str, value: &str) -> io::Result<()> {
        let (key, name, value) = (wide(key), wide(name), wide(value));
        // SAFETY: all three end in a zero and outlive the call; the length is in bytes, the zero with it.
        let code = unsafe {
            let (from, bytes) = (value.as_ptr().cast(), (value.len() * 2) as u32);
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, from, bytes)
        };
        if code == ERROR_SUCCESS { Ok(()) } else { Err(io::Error::from_raw_os_error(code as i32)) }
    }

    pub fn register(program: &Path, schemes: &[String]) -> io::Result<()> {
        for scheme in schemes {
            let (key, command) = (path(scheme), command(program));
            let open = format!("{key}\\shell\\open\\command");
            if read(&open, "").as_deref() == Some(&command) {
                continue;
            }
            write(&key, "", "URL:Instagib Arena")?;
            write(&key, "URL Protocol", "")?;
            write(&format!("{key}\\DefaultIcon"), "", &format!("\"{}\",0", program.display()))?;
            // Last, for it is what says that all of it is there.
            write(&open, "", &command)?;
        }
        Ok(())
    }

    pub fn forget(program: &Path, schemes: &[String]) -> io::Result<()> {
        for scheme in schemes {
            let key = path(scheme);
            if read(&format!("{key}\\shell\\open\\command"), "").as_deref() != Some(&command(program)) {
                continue;
            }
            // SAFETY: the name ends in a zero.
            let code = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&key).as_ptr()) };
            if code != ERROR_SUCCESS && code != ERROR_FILE_NOT_FOUND {
                return Err(io::Error::from_raw_os_error(code as i32));
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    /// An entry of its own that no menu shows, so that it is the same however the game was installed.
    const FILE: &str = "instagib-link.desktop";

    fn folder() -> Option<PathBuf> {
        let var = |name| std::env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let data = var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?;
        Some(data.join("applications"))
    }

    /// As one word of a command, and then as a value of such a file, which reads `\` for itself first.
    fn word(path: &str) -> String {
        let mut word = String::from("\"");
        for c in path.chars() {
            match c {
                '"' | '`' | '$' | '\\' => word.extend(['\\', c]),
                '%' => word.push_str("%%"),
                _ => word.push(c),
            }
        }
        (word + "\"").replace('\\', "\\\\")
    }

    fn entry(program: &Path, schemes: &[String]) -> Option<String> {
        let program = program.to_str().filter(|p| !p.contains(['\n', '\r']))?;
        let kinds: String = schemes.iter().map(|s| format!("x-scheme-handler/{s};")).collect();
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=Instagib Arena\nNoDisplay=true\nTerminal=false\n\
             Exec={} {} %u\nMimeType={kinds}\n",
            word(program),
            super::OPTION
        ))
    }

    pub fn register(program: &Path, schemes: &[String]) -> io::Result<()> {
        let odd = || io::Error::new(io::ErrorKind::InvalidInput, "there is no place for it");
        let folder = folder().ok_or_else(odd)?;
        let (file, entry) = (folder.join(FILE), entry(program, schemes).ok_or_else(odd)?);
        if std::fs::read_to_string(&file).is_ok_and(|old| old == entry) {
            return Ok(());
        }
        std::fs::create_dir_all(&folder)?;
        for scheme in schemes {
            let mut ask = Command::new("xdg-mime");
            ask.args(["default", FILE, &format!("x-scheme-handler/{scheme}")]);
            // Without it the entry alone still counts on most desktops.
            let _ = ask.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
        std::fs::write(file, entry)
    }

    pub fn forget(program: &Path, schemes: &[String]) -> io::Result<()> {
        let Some(file) = folder().map(|f| f.join(FILE)) else { return Ok(()) };
        let ours = std::fs::read_to_string(&file).ok() == entry(program, schemes);
        if ours && file.exists() { std::fs::remove_file(file) } else { Ok(()) }
    }

    #[test]
    fn an_entry_says_who_opens_what() {
        let schemes = super::names("123456789012345678");
        let text = entry(Path::new("/home/a player/50% $new/instagib"), &schemes).unwrap();
        assert!(text.contains("\nExec=\"/home/a player/50%% \\\\$new/instagib\" --link %u\n"), "{text}");
        let kinds = "x-scheme-handler/instagib;x-scheme-handler/discord-123456789012345678;";
        assert!(text.ends_with(&format!("\nMimeType={kinds}\n")), "{text}");
        assert!(entry(Path::new("/home/a\nExec=b"), &schemes).is_none());
    }
}

#[cfg(target_os = "macos")]
mod system {
    use std::io;
    use std::path::Path;

    pub fn register(_: &Path, _: &[String]) -> io::Result<()> {
        Ok(())
    }

    pub fn forget(_: &Path, _: &[String]) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn discords_own_scheme_needs_a_number() {
    assert_eq!(names(""), ["instagib"]);
    assert_eq!(names("123456789012345678"), ["instagib", "discord-123456789012345678"]);
}
