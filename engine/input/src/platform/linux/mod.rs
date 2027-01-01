//! Linux: Wayland's relative pointer, X11's raw events, or evdev when asked.
//! Each reads on a thread of its own.

mod evdev;
mod wayland;
mod x11;

use std::os::fd::RawFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::thread::JoinHandle;

use aim_rt::clock::now_ns;
use aim_rt::thread::{Role, prioritize};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};

use super::{Backend, Capture, InputError, Mode};
use crate::queue::Sender;

/// How often an idle thread looks whether it should end.
const IDLE_MS: i32 = 200;
/// A stamp older than this is on another clock.
const OLDEST_STAMP: u64 = 1_000_000_000;

pub fn start(
    window: RawWindowHandle,
    display: RawDisplayHandle,
    backend: Backend,
    sender: Sender,
) -> Result<Box<dyn Capture>, InputError> {
    match (backend, display) {
        (Backend::Evdev, _) => evdev::start(sender),
        (Backend::Auto, RawDisplayHandle::Wayland(handle)) => wayland::start(window, handle, sender),
        (Backend::Auto, RawDisplayHandle::Xlib(_) | RawDisplayHandle::Xcb(_)) => x11::start(window, sender),
        _ => Err(InputError("this display server is not supported".into())),
    }
}

/// What the main thread tells the reader.
struct Gate {
    /// A `Mode`.
    mode: AtomicU8,
    /// Bumped on every change of it.
    epoch: AtomicU32,
    stop: AtomicBool,
    /// The device sends positions, not counts.
    absolute: AtomicBool,
    /// Pixels of the window to each of the compositor's units, as the bits of an `f64`.
    scale: AtomicU64,
}

impl Gate {
    fn new(mode: Mode) -> Arc<Gate> {
        Arc::new(Gate {
            mode: AtomicU8::new(mode as u8),
            epoch: AtomicU32::new(0),
            stop: AtomicBool::new(false),
            absolute: AtomicBool::new(false),
            scale: AtomicU64::new(1.0f64.to_bits()),
        })
    }
}

struct Reader {
    name: &'static str,
    gate: Arc<Gate>,
    thread: Option<JoinHandle<()>>,
    /// It can say where the pointer is.
    points: bool,
}

impl Reader {
    fn spawn(
        name: &'static str,
        points: bool,
        sender: Sender,
        body: impl FnOnce(Output) + Send + 'static,
    ) -> Result<Box<dyn Capture>, InputError> {
        let gate = Gate::new(Mode::Off);
        let output = Output {
            sender,
            gate: gate.clone(),
            epoch: 0,
        };
        let thread = std::thread::Builder::new()
            .name("raw-mouse".into())
            .spawn(move || {
                prioritize(Role::Input);
                body(output);
            });
        let thread = thread.map_err(|e| InputError(format!("mouse thread: {e}")))?;
        Ok(Box::new(Reader {
            name,
            gate,
            thread: Some(thread),
            points,
        }))
    }
}

impl Capture for Reader {
    fn set_mode(&mut self, mode: Mode) -> Result<(), InputError> {
        if mode == Mode::Point && !self.points {
            return Err(InputError("the pointer's place comes with the window's events".into()));
        }
        if self.thread.as_ref().is_none_or(|t| t.is_finished()) {
            return Err(InputError(format!(
                "{}: the mouse thread has ended",
                self.name
            )));
        }
        self.gate.mode.store(mode as u8, Ordering::Relaxed);
        self.gate.epoch.fetch_add(1, Ordering::Release);
        Ok(())
    }

    fn name(&self) -> &'static str {
        self.name
    }

    fn is_raw(&self) -> bool {
        !self.gate.absolute.load(Ordering::Relaxed)
    }

    fn scale(&mut self, scale: f64) {
        self.gate.scale.store(scale.to_bits(), Ordering::Relaxed);
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.gate.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The sender, as the reader threads use it: shut while the game does not
/// want it, and with no button left over from an earlier run.
struct Output {
    sender: Sender,
    gate: Arc<Gate>,
    epoch: u32,
}

impl Output {
    #[cfg(test)]
    fn for_tests(sender: Sender) -> Output {
        let gate = Gate::new(Mode::Hold);
        Output {
            sender,
            gate,
            epoch: 0,
        }
    }

    /// For motion, which the menus watch too.
    fn open(&mut self) -> Option<&mut Sender> {
        self.open_for(Mode::Watch)
    }

    /// For buttons and the wheel, which a page that times presses takes too.
    fn open_to_buttons(&mut self) -> Option<&mut Sender> {
        self.open_for(Mode::Click)
    }

    /// After a change of the mode no button stays held. When that was.
    fn turn(&mut self) -> Option<u64> {
        let epoch = self.gate.epoch.load(Ordering::Acquire);
        if epoch == self.epoch {
            return None;
        }
        self.epoch = epoch;
        let now = now_ns();
        self.sender.release_buttons(now);
        Some(now)
    }

    fn open_for(&mut self, least: Mode) -> Option<&mut Sender> {
        self.turn();
        (self.gate.mode.load(Ordering::Relaxed) >= least as u8).then_some(&mut self.sender)
    }

    /// The sender, while places are wanted.
    fn open_to_places(&mut self) -> Option<&mut Sender> {
        self.turn();
        (self.gate.mode.load(Ordering::Relaxed) == Mode::Point as u8).then_some(&mut self.sender)
    }

    fn scale(&self) -> f64 {
        f64::from_bits(self.gate.scale.load(Ordering::Relaxed))
    }

    fn stopped(&self) -> bool {
        self.gate.stop.load(Ordering::Relaxed)
    }
}

/// The device's own stamp when it is on our clock, else the arrival time.
fn checked_stamp(stamp: u64, now: u64) -> u64 {
    if stamp <= now && now - stamp < OLDEST_STAMP {
        stamp
    } else {
        now
    }
}

/// Wait until one of the files has something to read. False on a timeout.
fn poll(fds: &mut [libc::pollfd], timeout_ms: i32) -> bool {
    // SAFETY: a live slice of the length given.
    unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout_ms) > 0 }
}

fn readable(fd: RawFd) -> libc::pollfd {
    libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mode_lets_through_what_it_says() {
        let (sender, _reports) = crate::queue::queue();
        let mut out = Output::for_tests(sender);
        for (mode, motion, buttons, places) in [
            (Mode::Off, false, false, false),
            (Mode::Watch, true, false, false),
            (Mode::Click, true, true, false),
            (Mode::Point, true, true, true),
            (Mode::Hold, true, true, false),
        ] {
            out.gate.mode.store(mode as u8, Ordering::Relaxed);
            let open = (out.open().is_some(), out.open_to_buttons().is_some(), out.open_to_places().is_some());
            assert_eq!(open, (motion, buttons, places), "{mode:?}");
        }
    }

    #[test]
    fn a_stamp_from_another_clock_is_replaced() {
        let now = 10_000_000_000;
        assert_eq!(checked_stamp(now - 5_000, now), now - 5_000);
        assert_eq!(checked_stamp(now + 1, now), now);
        assert_eq!(checked_stamp(1, now), now);
    }
}
