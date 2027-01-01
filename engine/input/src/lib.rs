//! Raw mouse input on its own thread, stamped and queued for the game thread.
//!
//! [`open`] starts the OS backend. The main thread keeps the [`Capture`] and
//! says how much of the mouse the game takes; the game thread keeps the
//! [`Receiver`] and drains it.

#[cfg(any(windows, test))]
mod batch;
mod platform;
#[cfg(any(windows, target_os = "linux", test))]
mod pointer;
mod poll;
mod queue;
#[cfg(any(target_os = "linux", test))]
mod server_clock;
mod stats;
pub mod synthetic;

pub use platform::{Backend, Capture, InputError, Mode, open};
pub use poll::{EVERY_REPORT, Pace, PollWatch, Polling};
pub use queue::{Kind, Receiver, Report, Sender, queue};
pub use stats::{BINS, LiveStats, Stats};

/// Button numbers, as the browser and the tape count them.
pub const LEFT: u8 = 0;
pub const MIDDLE: u8 = 1;
pub const RIGHT: u8 = 2;

/// `Report::mouse` of what no mouse did but a program: one that makes a mouse of a controller,
/// for one. It counts like any other.
pub const NO_DEVICE: u8 = u8::MAX;
