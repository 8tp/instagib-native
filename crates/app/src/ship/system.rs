//! What each system is asked for: its name, a folder or a text in front of the player, and a box when
//! there is no window.

use std::path::Path;

/// Shows a folder, or a text in whatever the player reads texts with.
pub fn open(path: &Path) {
    if let Err(e) = crate::browser::start(&path.to_string_lossy()) {
        eprintln!("{} could not be opened: {e}", path.display());
    }
}

/// The game is over and has no window any more. `note`: the text that lies there about it.
pub fn tell(head: &str, text: &str, note: Option<&Path>) {
    eprintln!("{head}: {text}");
    let ask = note.map_or(String::new(), |_| "\n\nA note of it lies on this computer. Show its folder?".into());
    let wants = show(head, &format!("{text}{ask}"), note.is_some());
    if let Some(folder) = note.and_then(Path::parent).filter(|_| wants) {
        open(folder);
    }
}

/// The system's own box, until it is closed. True: the player said yes.
#[cfg(windows)]
fn show(head: &str, text: &str, asks: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MB_YESNO, MessageBoxW,
    };
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (head, text) = (wide(head), wide(text));
    let buttons = if asks { MB_YESNO | MB_DEFBUTTON2 } else { MB_OK };
    // SAFETY: both texts end in a zero and outlive the call.
    let said = unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), head.as_ptr(), buttons | MB_ICONERROR | MB_SETFOREGROUND)
    };
    said == IDYES
}

#[cfg(target_os = "macos")]
fn show(head: &str, text: &str, asks: bool) -> bool {
    // The texts are handed over as they are and are never read as a script.
    let buttons = if asks { "{\"No\", \"Yes\"} default button 1" } else { "{\"OK\"}" };
    let mut command = std::process::Command::new("/usr/bin/osascript");
    command.args(["-e", "on run argv"]).arg("-e");
    command.arg(format!("display alert (item 1 of argv) message (item 2 of argv) as critical buttons {buttons}"));
    command.args(["-e", "end run", head, text]);
    command.output().is_ok_and(|done| String::from_utf8_lossy(&done.stdout).trim_end().ends_with(":Yes"))
}

#[cfg(target_os = "linux")]
fn show(head: &str, text: &str, asks: bool) -> bool {
    let title = format!("--title={head}");
    let zenity = if asks { ["--question", "--default-cancel"] } else { ["--error", "--no-wrap"] };
    let kdialog = if asks { "--yesno" } else { "--error" };
    let text_of = format!("--text={text}");
    let run = |program: &str, args: &[&str]| std::process::Command::new(program).args(args).output().ok();
    // Above 1: it knows an option not, or has no display.
    let answer = run("zenity", &[zenity[0], zenity[1], "--no-markup", &title, &text_of])
        .filter(|done| done.status.code().is_some_and(|code| code < 2))
        .or_else(|| run("kdialog", &["--title", head, kdialog, text]));
    asks && answer.is_some_and(|done| done.status.success())
}

/// Whether our window is the one in front, where nobody else says so: on Windows a window hears nothing of
/// being covered or minimised.
pub fn is_in_front() -> Option<bool> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsIconic};
        let mut process = 0;
        // SAFETY: plain calls; the number is ours, and a window that is gone belongs to nobody.
        let shown = unsafe {
            let window = GetForegroundWindow();
            GetWindowThreadProcessId(window, &mut process);
            IsIconic(window) == 0
        };
        Some(shown && process == std::process::id())
    }
    #[cfg(not(windows))]
    None
}

/// A program with a window has no console. When it was started from one, it writes there.
pub fn attach_console() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE,
        };
        // SAFETY: plain calls; a refusal leaves us without a console, as before.
        unsafe {
            if GetStdHandle(STD_OUTPUT_HANDLE).is_null() {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
}

/// As in `Windows 11 (26100)`: the number says which of the many it is.
#[cfg(windows)]
pub fn name() -> String {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut v = OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    // SAFETY: the struct is ours and says its size.
    unsafe { RtlGetVersion(&mut v) };
    // The newest calls itself 10 as well.
    let name = if v.dwBuildNumber >= 22_000 { 11 } else { v.dwMajorVersion };
    format!("Windows {name} ({})", v.dwBuildNumber)
}

/// As in `macOS 15.2`.
#[cfg(target_os = "macos")]
pub fn name() -> String {
    let (mut text, mut long) = ([0u8; 32], 32);
    let about = c"kern.osproductversion".as_ptr();
    // SAFETY: the name ends in a zero, and the buffer is as long as said.
    let done = unsafe { libc::sysctlbyname(about, text.as_mut_ptr().cast(), &mut long, std::ptr::null_mut(), 0) };
    let text = std::ffi::CStr::from_bytes_until_nul(&text).ok().filter(|_| done == 0);
    format!("macOS {}", text.unwrap_or_default().to_string_lossy())
}

/// As in `Ubuntu 24.04, x11`.
#[cfg(target_os = "linux")]
pub fn name() -> String {
    let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let value = |key: &str| {
        let line = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
        line.unwrap_or_default().trim().trim_matches(['"', '\'']).to_string()
    };
    // A system that is always the newest has no number.
    let name = format!("{} {}", value("NAME"), value("VERSION_ID"));
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    format!("Linux, {}, {session}", name.trim()).trim_end_matches([',', ' ']).into()
}

#[test]
fn the_system_has_a_name_and_a_number() {
    let name = name();
    assert!(name.contains(|c: char| c.is_ascii_digit()) && !name.contains(['\n', '\0']), "{name:?}");
}
