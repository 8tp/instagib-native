//! Shows an address in the system's browser.

use std::io::{self, ErrorKind};

pub fn open(url: &str) -> io::Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://127.0.0.1:") {
        return Err(io::Error::new(ErrorKind::InvalidInput, "no address of the web"));
    }
    start(url)
}

#[cfg(windows)]
pub(crate) fn start(url: &str) -> io::Result<()> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (verb, url, none) = (wide("open"), wide(url), std::ptr::null());
    // SAFETY: both strings end in a zero and outlive the call.
    let code = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), url.as_ptr(), none, none, SW_SHOWNORMAL) };
    // Above 32 is success, by the function's own rule.
    if code as usize > 32 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(not(windows))]
pub(crate) fn start(url: &str) -> io::Result<()> {
    use std::process::{Command, Stdio};
    let program = if cfg!(target_os = "macos") { "/usr/bin/open" } else { "xdg-open" };
    let mut command = Command::new(program);
    command.arg(url).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = command.spawn()?;
    // It can live as long as the browser; waiting keeps it from lingering.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn nothing_but_pages_is_opened() {
        for url in ["file:///etc/passwd", "javascript:1", "-a Calculator", "http://elsewhere", ""] {
            assert!(super::open(url).is_err(), "{url}");
        }
    }
}
