//! One pipe to a program on this computer, and a bell that wakes who waits on it. Both systems have
//! the same four things: `alarm`, `Alarm::wait`, `Line` and `places`.

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use unix::{Alarm, Bell, Line, alarm, places};
#[cfg(windows)]
pub use windows::{Alarm, Bell, Line, alarm, places};

use std::time::{Duration, Instant};

/// Discord's pipes have this name and a number from 0 to 9.
pub const NAME: &str = "discord-ipc-";
/// Read at once.
const PIECE: usize = 4096;

/// Whole milliseconds until then, never too few. -1 for ever, as both systems have it.
fn millis(until: Option<Instant>) -> i32 {
    let Some(until) = until else { return -1 };
    let left = until.saturating_duration_since(Instant::now());
    let left = left + Duration::from_micros(999);
    i32::try_from(left.as_millis()).unwrap_or(i32::MAX)
}
