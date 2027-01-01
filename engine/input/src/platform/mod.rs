//! Which OS backend reads the mouse.

use std::fmt;

use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use crate::queue::{Receiver, Sender, queue};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    /// The best one that needs no extra rights.
    #[default]
    Auto,
    /// Linux only: read `/dev/input` directly. Works only where the user may
    /// already read it.
    Evdev,
}

/// How much of the mouse the game takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Mode {
    #[default]
    Off = 0,
    /// Motion only, while the pointer and its clicks stay the system's: for
    /// the menus to measure the mouse.
    Watch = 1,
    /// Every report, while the pointer and its clicks stay the system's: for a page that times
    /// presses.
    Click = 2,
    /// The same, and with every report where the pointer is, in pixels of the window: for a run that
    /// is played with the system's own. Where the backend cannot say, `set_mode` refuses, and the
    /// window's own events have to do.
    Point = 3,
    /// A run: every report, and the pointer is hidden.
    Hold = 4,
}

/// Why the mouse cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputError(pub String);

impl fmt::Display for InputError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InputError {}

/// The main thread's handle on the backend. Dropping it stops the backend.
///
/// Hiding and locking the pointer is the window's job.
pub trait Capture {
    fn set_mode(&mut self, mode: Mode) -> Result<(), InputError>;

    /// For the settings screen and bug reports.
    fn name(&self) -> &'static str;

    /// Whether what it delivers is the mouse's own counts. Runs on anything
    /// else are practice only.
    fn is_raw(&self) -> bool;

    /// Pixels of the window to each of the window system's own units. Only Wayland's places need it.
    fn scale(&mut self, _: f64) {}
}

/// Start reading the mouse for a window. Call on the main thread.
pub fn open(
    window: RawWindowHandle,
    display: RawDisplayHandle,
    backend: Backend,
) -> Result<(Box<dyn Capture>, Receiver), InputError> {
    let (sender, receiver) = queue();
    Ok((start(window, display, backend, sender)?, receiver))
}

#[cfg(windows)]
fn start(
    window: RawWindowHandle,
    _: RawDisplayHandle,
    _: Backend,
    sender: Sender,
) -> Result<Box<dyn Capture>, InputError> {
    Ok(Box::new(windows::RawInput::start(window, sender)?))
}

#[cfg(target_os = "macos")]
fn start(
    window: RawWindowHandle,
    _: RawDisplayHandle,
    _: Backend,
    sender: Sender,
) -> Result<Box<dyn Capture>, InputError> {
    Ok(Box::new(macos::AppleMouse::start(window, sender)?))
}

#[cfg(target_os = "linux")]
fn start(
    window: RawWindowHandle,
    display: RawDisplayHandle,
    backend: Backend,
    sender: Sender,
) -> Result<Box<dyn Capture>, InputError> {
    linux::start(window, display, backend, sender)
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn start(
    _: RawWindowHandle,
    _: RawDisplayHandle,
    _: Backend,
    _: Sender,
) -> Result<Box<dyn Capture>, InputError> {
    Err(InputError("no mouse backend for this system".into()))
}
