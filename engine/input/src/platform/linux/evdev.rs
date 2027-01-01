//! `/dev/input` read directly, for players who already may. It never asks for
//! rights and never grabs the device.

use std::fs::File;
use std::io::Read;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;

use aim_rt::clock::now_ns;

use super::super::{Capture, InputError};
use super::{IDLE_MS, Output, Reader, checked_stamp, poll, readable};
use crate::queue::Sender;

const EV_SYN: u16 = 0;
const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
/// The kernel's buffer was full, 2.6 ms at 8 kHz, and it threw events away.
const SYN_DROPPED: u16 = 3;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const REL_WHEEL: u16 = 8;
const BTN_LEFT: u16 = 0x110;
const CODES: [u8; 5] = [crate::LEFT, crate::RIGHT, crate::MIDDLE, 3, 4];
const EVENT: usize = size_of::<libc::input_event>();
/// Events taken per read.
const BATCH: usize = 64;

struct Mouse {
    file: File,
    dx: i32,
    dy: i32,
}

pub fn start(sender: Sender) -> Result<Box<dyn Capture>, InputError> {
    let mice = open_mice()?;
    // It knows counts and no pointer.
    Reader::spawn("evdev", false, sender, move |out| run(mice, out))
}

fn open_mice() -> Result<Vec<Mouse>, InputError> {
    let dir =
        std::fs::read_dir("/dev/input").map_err(|e| InputError(format!("/dev/input: {e}")))?;
    let mut mice = Vec::new();
    let mut refused = false;
    for entry in dir.flatten() {
        if !entry.file_name().to_string_lossy().starts_with("event") {
            continue;
        }
        let file = File::options()
            .read(true)
            .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
            .open(entry.path());
        match file {
            Ok(file) if is_mouse(file.as_raw_fd()) && use_our_clock(file.as_raw_fd()) => {
                mice.push(Mouse { file, dx: 0, dy: 0 });
            }
            Ok(_) => {}
            Err(_) => refused = true,
        }
    }
    match (mice.is_empty(), refused) {
        (false, _) => Ok(mice),
        (true, true) => Err(InputError("this user may not read /dev/input".into())),
        (true, false) => Err(InputError("no mouse in /dev/input".into())),
    }
}

/// The buttons that are down, a bit for each key code.
fn keys_down(fd: RawFd) -> Option<[u8; 96]> {
    let mut bits = [0u8; 96];
    let code = ioctl_code(2, 0x18, bits.len());
    // SAFETY: EVIOCGKEY writes at most the size encoded in the request.
    let ok = unsafe { libc::ioctl(fd, code as _, bits.as_mut_ptr()) } >= 0;
    ok.then_some(bits)
}

fn has(bits: &[u8; 96], code: u16) -> bool {
    bits[code as usize / 8] & (1 << (code % 8)) != 0
}

/// `_IOC(dir, 'E', number, size)`.
const fn ioctl_code(dir: u64, number: u64, size: usize) -> u64 {
    dir << 30 | (size as u64) << 16 | (b'E' as u64) << 8 | number
}

/// Whether the device has relative X and Y and a left button.
fn is_mouse(fd: RawFd) -> bool {
    let bits = |kind: u16| {
        let mut bits = [0u8; 96];
        let code = ioctl_code(2, 0x20 + kind as u64, bits.len());
        // SAFETY: EVIOCGBIT writes at most the size encoded in the request.
        let ok = unsafe { libc::ioctl(fd, code as _, bits.as_mut_ptr()) } >= 0;
        ok.then_some(bits)
    };
    let axes = bits(EV_REL).is_some_and(|b| has(&b, REL_X) && has(&b, REL_Y));
    axes && bits(EV_KEY).is_some_and(|b| has(&b, BTN_LEFT))
}

/// Have the kernel stamp events on CLOCK_MONOTONIC.
fn use_our_clock(fd: RawFd) -> bool {
    let clock: libc::c_int = libc::CLOCK_MONOTONIC;
    // SAFETY: EVIOCSCLOCKID reads one int.
    unsafe {
        libc::ioctl(
            fd,
            ioctl_code(1, 0xa0, size_of::<libc::c_int>()) as _,
            &clock,
        ) >= 0
    }
}

fn run(mut mice: Vec<Mouse>, mut out: Output) {
    let mut fds: Vec<libc::pollfd> = mice.iter().map(|m| readable(m.file.as_raw_fd())).collect();
    let mut buffer = [0u8; EVENT * BATCH];
    while !out.stopped() {
        poll(&mut fds, IDLE_MS);
        for i in (0..mice.len()).rev() {
            if fds[i].revents == 0 {
                continue;
            }
            match mice[i].file.read(&mut buffer) {
                Ok(n) => {
                    if let Some(sender) = out.open() {
                        sender.from(i as u8);
                    }
                    mice[i].take(&buffer[..n], &mut out);
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                // Unplugged.
                Err(_) => {
                    mice.remove(i);
                    fds.remove(i);
                }
            }
        }
        if mice.is_empty() {
            return;
        }
    }
}

/// A press or a release may be among what was thrown away: without this a
/// button stays down. The sender passes on only what changes.
fn resync(t: u64, down: &[u8; 96], out: &mut Output) {
    let Some(sender) = out.open_to_buttons() else {
        return;
    };
    for (code, button) in (BTN_LEFT..).zip(CODES) {
        sender.button(t, button, has(down, code));
    }
}

impl Mouse {
    fn take(&mut self, bytes: &[u8], out: &mut Output) {
        let now = now_ns();
        for chunk in bytes.as_chunks::<EVENT>().0 {
            // SAFETY: the kernel wrote a whole input_event here; every bit
            // pattern is valid and the read allows any alignment.
            let e = unsafe { chunk.as_ptr().cast::<libc::input_event>().read_unaligned() };
            let stamp = e.time.tv_sec as u64 * 1_000_000_000 + e.time.tv_usec as u64 * 1000;
            let t = checked_stamp(stamp, now);
            self.event(t, e.type_, e.code, e.value, out);
            if (e.type_, e.code) == (EV_SYN, SYN_DROPPED)
                && let Some(down) = keys_down(self.file.as_raw_fd())
            {
                resync(t, &down, out);
            }
        }
    }

    fn event(&mut self, t: u64, kind: u16, code: u16, value: i32, out: &mut Output) {
        match (kind, code) {
            (EV_REL, REL_X) => self.dx += value,
            (EV_REL, REL_Y) => self.dy += value,
            (EV_REL, REL_WHEEL) => {
                if let Some(sender) = out.open_to_buttons() {
                    sender.wheel(t, value as f64);
                }
            }
            // 2 is key repeat.
            (EV_KEY, _) if value != 2 => {
                let button = code
                    .checked_sub(BTN_LEFT)
                    .and_then(|i| CODES.get(i as usize));
                if let (Some(button), Some(sender)) = (button, out.open_to_buttons()) {
                    sender.button(t, *button, value == 1);
                }
            }
            (EV_SYN, _) => {
                let (dx, dy) = (std::mem::take(&mut self.dx), std::mem::take(&mut self.dy));
                if (dx, dy) != (0, 0)
                    && let Some(sender) = out.open()
                {
                    sender.motion(t, dx as f64, dy as f64);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::{Kind, queue};

    #[test]
    fn a_release_the_kernel_threw_away_is_made_up_for() {
        let (sender, mut receiver) = queue();
        let mut out = Output::for_tests(sender);
        let mut mouse = Mouse {
            file: File::open("/dev/null").unwrap(),
            dx: 0,
            dy: 0,
        };
        mouse.event(1, EV_KEY, BTN_LEFT, 1, &mut out);
        let mut down = [0; 96];
        down[BTN_LEFT as usize / 8] |= 1 << ((BTN_LEFT + 1) % 8);
        resync(2, &down, &mut out);
        let mut seen = Vec::new();
        receiver.drain(3, |r| seen.push(r.kind));
        let button = |button, down| Kind::Button { button, down };
        assert_eq!(
            seen,
            [
                button(crate::LEFT, true),
                button(crate::LEFT, false),
                button(crate::RIGHT, true)
            ]
        );
    }
}
