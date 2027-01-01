//! XInput2 raw events on a connection of our own. X stamps them in whole
//! milliseconds, so the arrival time is the better stamp, unless the event
//! was read late (`ServerClock`).
//!
//! In `Mode::Point` every read asks the server where the pointer is by now. All
//! that comes before the answer is in it, all that comes behind is not.

use std::os::fd::AsRawFd;
use std::sync::atomic::Ordering;

use aim_rt::clock::now_ns;
use raw_window_handle::RawWindowHandle;
use x11rb::connection::{Connection, SequenceNumber};
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{
    self, ConnectionExt, DeviceClassData, DeviceId, EventMask, Fp3232, RawMotionEvent,
    ValuatorMode, XIEventMask,
};
use x11rb::protocol::xproto::{ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

use super::super::{Capture, InputError};
use super::{IDLE_MS, Output, Reader, poll, readable};
use crate::pointer::Trail;
use crate::queue::Sender;
use crate::server_clock::{LATE, ServerClock};

const ALL_DEVICES: DeviceId = 0;
const ALL_MASTERS: DeviceId = 1;
/// The most events of one read.
const MOST: usize = 512;

struct State {
    out: Output,
    /// Tablets and virtual machine mice, which send positions.
    absolute: Vec<DeviceId>,
    last: Option<(f64, f64)>,
    clock: ServerClock,
    /// The read at hand, and the times of its events.
    events: Vec<Event>,
    times: Vec<(u32, u64)>,
    /// It came behind the answer about the pointer, so it belongs to the next read.
    later: Option<Event>,
    trail: Trail,
    game: Game,
    /// The pointer was over the game when this read was asked about.
    over: bool,
}

/// The game's window, and the window manager's around it, once it was looked up.
struct Game {
    window: Window,
    frame: Window,
    /// The master pointer's number.
    pointer: DeviceId,
}

type Failed = Box<dyn std::error::Error>;

pub fn start(game: RawWindowHandle, sender: Sender) -> Result<Box<dyn Capture>, InputError> {
    let window = match game {
        RawWindowHandle::Xlib(game) => game.window as Window,
        RawWindowHandle::Xcb(game) => game.window.get(),
        _ => return Err(InputError("this is no window of X11".into())),
    };
    let failed = |e| InputError(format!("XInput2: {e}"));
    let (connection, absolute) = connect().map_err(failed)?;
    let pointer = master(&connection).map_err(failed)?;
    Reader::spawn("XInput2", true, sender, move |out| {
        let mut state = State {
            out,
            absolute,
            last: None,
            clock: ServerClock::new(now_ns()),
            events: Vec::with_capacity(MOST),
            times: Vec::with_capacity(MOST),
            later: None,
            trail: Trail::default(),
            game: Game { window, frame: window, pointer },
            over: false,
        };
        // Ends when the server goes away, and so does the window.
        let _ = run(&connection, &mut state);
    })
}

/// The pointer that belongs to this client.
fn master(connection: &RustConnection) -> Result<DeviceId, Failed> {
    Ok(connection.xinput_xi_get_client_pointer(x11rb::NONE)?.reply()?.deviceid)
}

fn connect() -> Result<(RustConnection, Vec<DeviceId>), Failed> {
    let (connection, screen) = x11rb::connect(None)?;
    let version = connection.xinput_xi_query_version(2, 2)?.reply()?;
    if (version.major_version, version.minor_version) < (2, 1) {
        // Before 2.1 raw events stop while the pointer is grabbed.
        return Err("needs version 2.1".into());
    }
    let mask =
        XIEventMask::RAW_MOTION | XIEventMask::RAW_BUTTON_PRESS | XIEventMask::RAW_BUTTON_RELEASE;
    let root = connection.setup().roots[screen].root;
    let masks = [EventMask {
        deviceid: ALL_MASTERS,
        mask: vec![mask],
    }];
    connection.xinput_xi_select_events(root, &masks)?.check()?;
    let absolute = absolute_devices(&connection)?;
    Ok((connection, absolute))
}

fn absolute_devices(connection: &RustConnection) -> Result<Vec<DeviceId>, Failed> {
    let devices = connection
        .xinput_xi_query_device(ALL_DEVICES)?
        .reply()?
        .infos;
    let sends_positions = |device: &xinput::XIDeviceInfo| {
        device.classes.iter().any(|class| {
            matches!(&class.data, DeviceClassData::Valuator(v) if v.number == 0 && v.mode == ValuatorMode::ABSOLUTE)
        })
    };
    Ok(devices
        .iter()
        .filter(|d| sends_positions(d))
        .map(|d| d.deviceid)
        .collect())
}

fn run(connection: &RustConnection, state: &mut State) -> Result<(), Failed> {
    let fd = connection.stream().as_raw_fd();
    let mut some = true;
    while !state.out.stopped() {
        if some && let Some(t) = state.out.turn() {
            state.clock.not_before(t);
        }
        state.gather(connection, SequenceNumber::MAX)?;
        let empty = state.events.len() < MOST;
        let now = now_ns();
        let asked = state.ask(connection)?;
        state.hand_on();
        // The connection may have read more while it waited for an answer, where `poll` cannot see it.
        if empty && !asked {
            state.clock.not_before(now);
            some = poll(&mut [readable(fd)], IDLE_MS);
        }
    }
    Ok(())
}

impl Game {
    /// The window of ours that lies in the root window. A window manager puts its own around the game's.
    fn outer(&self, connection: &RustConnection) -> Result<Window, Failed> {
        let mut at = self.window;
        loop {
            let tree = connection.query_tree(at)?.reply()?;
            if tree.parent == tree.root || tree.parent == x11rb::NONE {
                return Ok(at);
            }
            at = tree.parent;
        }
    }

    /// Whether the pointer is over the game and nothing lies above it. `child`: what it is over in the root.
    fn is_under(&mut self, connection: &RustConnection, child: Window) -> Result<bool, Failed> {
        if child != self.frame && child != x11rb::NONE {
            self.frame = self.outer(connection)?;
        }
        Ok(child == self.frame)
    }
}

impl State {
    /// Every event there is, up to the answer to this request.
    fn gather(&mut self, connection: &RustConnection, answer: SequenceNumber) -> Result<(), Failed> {
        if let Some(event) = self.later.take() {
            self.keep(now_ns(), event);
        }
        while self.events.len() < MOST
            && let Some((event, after)) = connection.poll_for_event_with_sequence()?
        {
            if after >= answer {
                self.later = Some(event);
                break;
            }
            self.keep(now_ns(), event);
        }
        Ok(())
    }

    /// Where the pointer is after the events at hand. False: nobody wants to know.
    fn ask(&mut self, connection: &RustConnection) -> Result<bool, Failed> {
        if self.out.open_to_places().is_none() {
            self.trail = Trail::default();
            return Ok(false);
        }
        if self.events.is_empty() && self.trail.last().is_some() {
            return Ok(false);
        }
        let asked = connection.xinput_xi_query_pointer(self.game.window, self.game.pointer)?;
        let answer = asked.sequence_number();
        let there = asked.reply()?;
        self.gather(connection, answer)?;
        let pixels = |v: i32| (f64::from(v) / 65_536.0) as f32;
        self.trail.read([pixels(there.win_x), pixels(there.win_y)], self.events.iter().map(counts));
        if self.events.is_empty() {
            self.place(now_ns(), [0.0; 2]);
        }
        if self.events.iter().any(|e| matches!(e, Event::XinputRawButtonPress(_))) {
            let root = connection.xinput_xi_query_pointer(there.root, self.game.pointer)?.reply()?;
            self.over = self.game.is_under(connection, root.child)?;
        }
        Ok(true)
    }

    fn place(&mut self, t: u64, counts: [f64; 2]) {
        if let Some(sender) = self.out.open_to_places()
            && let Some([x, y]) = self.trail.step(counts)
        {
            sender.place(t, x, y);
        }
    }

    fn keep(&mut self, now: u64, event: Event) {
        let ms = match &event {
            Event::XinputRawMotion(e) => e.time,
            Event::XinputRawButtonPress(e) | Event::XinputRawButtonRelease(e) => e.time,
            _ => return,
        };
        self.events.push(event);
        self.times.push((ms, now));
    }

    /// Stamp the events of the read and send them.
    fn hand_on(&mut self) {
        let read = self.times.first().map_or(0, |e| e.1);
        self.clock.stamp(&mut self.times);
        let age = read - self.times.first().map_or(0, |e| e.1);
        if age >= LATE
            && let Some(sender) = self.out.open()
        {
            sender.read_late(age);
        }
        let mut events = std::mem::take(&mut self.events);
        for (i, event) in events.drain(..).enumerate() {
            let t = self.times[i].1;
            self.place(t, counts(&event));
            match event {
                Event::XinputRawMotion(e) => self.motion(t, &e),
                Event::XinputRawButtonPress(e) => self.button(t, e.detail, true),
                Event::XinputRawButtonRelease(e) => self.button(t, e.detail, false),
                _ => {}
            }
        }
        self.events = events;
        self.times.clear();
    }

    fn motion(&mut self, now: u64, e: &RawMotionEvent) {
        if let Some(sender) = self.out.open() {
            sender.from(e.sourceid as u8);
        }
        if self.absolute.contains(&e.sourceid) {
            return self.absolute_motion(now, e);
        }
        let (dx, dy) = first_two(&e.valuator_mask, &e.axisvalues_raw);
        let (dx, dy) = (dx.unwrap_or(0.0), dy.unwrap_or(0.0));
        if (dx, dy) == (0.0, 0.0) {
            return;
        }
        if let Some(sender) = self.out.open() {
            sender.motion(now, dx, dy);
        }
    }

    fn absolute_motion(&mut self, now: u64, e: &RawMotionEvent) {
        self.out.gate.absolute.store(true, Ordering::Relaxed);
        let (x, y) = first_two(&e.valuator_mask, &e.axisvalues);
        let last = self.last.unwrap_or((x.unwrap_or(0.0), y.unwrap_or(0.0)));
        let at = (x.unwrap_or(last.0), y.unwrap_or(last.1));
        self.last = Some(at);
        if let Some(sender) = self.out.open() {
            sender.motion(now, at.0 - last.0, at.1 - last.1);
        }
    }

    fn button(&mut self, now: u64, detail: u32, down: bool) {
        let elsewhere = down && !self.over && self.out.open_to_places().is_some();
        let Some(sender) = self.out.open_to_buttons().filter(|_| !elsewhere) else {
            return;
        };
        match detail {
            1..=3 => sender.button(now, detail as u8 - 1, down),
            4 if down => sender.wheel(now, 1.0),
            5 if down => sender.wheel(now, -1.0),
            8 | 9 => sender.button(now, detail as u8 - 5, down),
            _ => {}
        }
    }
}

/// The counts of an event, only to share out the pointer's way.
fn counts(event: &Event) -> [f64; 2] {
    let Event::XinputRawMotion(e) = event else { return [0.0; 2] };
    let (dx, dy) = first_two(&e.valuator_mask, &e.axisvalues_raw);
    [dx.unwrap_or(0.0), dy.unwrap_or(0.0)]
}

/// Valuators 0 and 1. An event carries only those that changed.
fn first_two(mask: &[u32], values: &[Fp3232]) -> (Option<f64>, Option<f64>) {
    let mask = mask.first().copied().unwrap_or(0);
    let value = |i: usize| {
        values
            .get(i)
            .map(|v| v.integral as f64 + v.frac as f64 / 4_294_967_296.0)
    };
    let has_x = mask & 1 != 0;
    let x = if has_x { value(0) } else { None };
    let y = if mask & 2 != 0 {
        value(has_x as usize)
    } else {
        None
    };
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_axis_does_not_shift_the_other() {
        let v = |integral| Fp3232 { integral, frac: 0 };
        assert_eq!(first_two(&[0b11], &[v(3), v(-4)]), (Some(3.0), Some(-4.0)));
        assert_eq!(first_two(&[0b10], &[v(-4)]), (None, Some(-4.0)));
        assert_eq!(first_two(&[0b1100], &[v(1), v(1)]), (None, None));
    }
}
