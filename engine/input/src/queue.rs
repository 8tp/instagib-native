//! The queue from the input thread to the game thread. Motion is never lost:
//! when the queue is nearly full, further motion is summed on the side and
//! handed over as one report.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};

use aim_rt::spsc;

use crate::stats::Stats;

/// Two seconds of an 8 kHz mouse.
const CAPACITY: usize = 16_384;
/// Slots only buttons and the wheel may use, so a click survives a flood.
const RESERVE: usize = 512;
/// Fractions of a count kept in the overflow sums. Wayland's finest step.
const FRACTION: f64 = 256.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Counts, y positive towards the player.
    Motion {
        dx: f32,
        dy: f32,
    },
    Button {
        button: u8,
        down: bool,
    },
    /// Where the system's pointer is, in pixels of the window from its left and its top: in
    /// [`crate::Mode::Point`]. It comes before the button that went down there, at the same time.
    Place {
        x: f32,
        y: f32,
    },
    /// Notches, positive away from the player.
    Wheel {
        dy: f32,
    },
}

/// One thing the mouse did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    /// When it happened, on `aim_rt::clock`, as well as the OS can tell.
    pub t: u64,
    pub kind: Kind,
    /// Which mouse moved, a number for as long as the app runs.
    pub mouse: u8,
}

/// Motion that did not fit in the ring.
#[derive(Default)]
struct Overflow {
    pending: AtomicBool,
    dx: AtomicI64,
    dy: AtomicI64,
    last_t: AtomicU64,
    coalesced: AtomicU64,
    /// The newest place that did not fit, as two `f32`, and when. The older ones are worth nothing.
    place: AtomicU64,
    place_t: AtomicU64,
    /// Reads that came late, and the age of the oldest report in any.
    late_reads: AtomicU64,
    latest_read: AtomicU64,
    /// Set when even the reserve ran out: the buttons held, to resync from.
    lost_buttons: AtomicBool,
    held: AtomicU32,
}

/// The input thread's end.
pub struct Sender {
    ring: spsc::Producer<Report>,
    overflow: Arc<Overflow>,
    held: u32,
    /// The mouse the next motion is from.
    mouse: u8,
}

/// The game thread's end.
pub struct Receiver {
    ring: spsc::Consumer<Report>,
    overflow: Arc<Overflow>,
    held: u32,
    stats: Stats,
}

pub fn queue() -> (Sender, Receiver) {
    queue_of(CAPACITY)
}

fn queue_of(capacity: usize) -> (Sender, Receiver) {
    let (tx, rx) = spsc::channel(capacity + RESERVE);
    let overflow = Arc::new(Overflow::default());
    (
        Sender {
            ring: tx,
            overflow: overflow.clone(),
            held: 0,
            mouse: 0,
        },
        Receiver {
            ring: rx,
            overflow,
            held: 0,
            stats: Stats::default(),
        },
    )
}

impl Sender {
    /// What follows is from this mouse, where the system tells them apart.
    #[inline]
    pub fn from(&mut self, mouse: u8) {
        self.mouse = mouse;
    }

    #[inline]
    pub fn motion(&mut self, t: u64, dx: f64, dy: f64) {
        // Once some motion waits on the side, later motion must follow it.
        if self.overflow.pending.load(Ordering::Acquire) || self.ring.free() <= RESERVE {
            return self.spill(t, dx, dy);
        }
        let report = Report {
            t,
            kind: Kind::Motion {
                dx: dx as f32,
                dy: dy as f32,
            },
            mouse: self.mouse,
        };
        if self.ring.push(report).is_err() {
            self.spill(t, dx, dy);
        }
    }

    #[cold]
    fn spill(&mut self, t: u64, dx: f64, dy: f64) {
        let o = &self.overflow;
        o.dx.fetch_add((dx * FRACTION).round() as i64, Ordering::Relaxed);
        o.dy.fetch_add((dy * FRACTION).round() as i64, Ordering::Relaxed);
        o.last_t.store(t, Ordering::Relaxed);
        o.coalesced.fetch_add(1, Ordering::Relaxed);
        o.pending.store(true, Ordering::Release);
    }

    /// The pointer is here, in pixels of the window.
    #[inline]
    pub fn place(&mut self, t: u64, x: f32, y: f32) {
        let report = Report { t, kind: Kind::Place { x, y }, mouse: self.mouse };
        if self.ring.free() <= RESERVE || self.ring.push(report).is_err() {
            let o = &self.overflow;
            o.place.store(u64::from(x.to_bits()) << 32 | u64::from(y.to_bits()), Ordering::Relaxed);
            o.place_t.store(t, Ordering::Release);
        }
    }

    pub fn button(&mut self, t: u64, button: u8, down: bool) {
        let bit = 1u32 << (button & 31);
        if down == (self.held & bit != 0) {
            return;
        }
        self.held ^= bit;
        self.overflow.held.store(self.held, Ordering::Relaxed);
        if self
            .ring
            .push(Report {
                t,
                kind: Kind::Button { button, down },
                mouse: self.mouse,
            })
            .is_err()
        {
            self.overflow.lost_buttons.store(true, Ordering::Release);
        }
    }

    /// One read found a report this old, in nanoseconds: the input thread
    /// did not get a processor in time.
    #[cold]
    pub fn read_late(&mut self, age: u64) {
        self.overflow.late_reads.fetch_add(1, Ordering::Relaxed);
        self.overflow.latest_read.fetch_max(age, Ordering::Relaxed);
    }

    pub fn wheel(&mut self, t: u64, dy: f64) {
        // A lost notch during a two-second stall harms nothing.
        let _ = self.ring.push(Report {
            t,
            kind: Kind::Wheel { dy: dy as f32 },
            mouse: self.mouse,
        });
    }

    /// Let go of every button, as when capture ends with one held.
    pub fn release_buttons(&mut self, t: u64) {
        for button in 0..32 {
            if self.held & (1 << button) != 0 {
                self.button(t, button, false);
            }
        }
    }
}

impl Receiver {
    /// Take everything queued, oldest first. `now` is the time of the read.
    #[inline]
    pub fn drain(&mut self, now: u64, mut each: impl FnMut(Report)) {
        while let Some(report) = self.ring.pop() {
            match report.kind {
                Kind::Motion { dx, dy } => {
                    self.stats.motion(report.t, now, [dx, dy], report.mouse);
                }
                Kind::Button { button, down } => {
                    let bit = 1u32 << (button & 31);
                    self.held = if down {
                        self.held | bit
                    } else {
                        self.held & !bit
                    };
                }
                Kind::Place { .. } | Kind::Wheel { .. } => {}
            }
            each(report);
        }
        if self.overflow.place_t.load(Ordering::Relaxed) > 0 {
            self.take_place(now, &mut each);
        }
        if self.overflow.pending.load(Ordering::Relaxed) {
            self.take_overflow(now, &mut each);
        }
        if self.overflow.lost_buttons.swap(false, Ordering::Acquire) {
            self.resync_buttons(now, &mut each);
        }
        self.stats.roll(now, &self.overflow.coalesced);
    }

    /// Reads since the start that came late, and the age of the oldest report
    /// in any of them. Only where the reader has to tell the times itself.
    pub fn late_reads(&self) -> (u64, u64) {
        let o = &self.overflow;
        let [reads, age] = [&o.late_reads, &o.latest_read].map(|v| v.load(Ordering::Relaxed));
        (reads, age)
    }

    #[cold]
    fn take_overflow(&mut self, now: u64, each: &mut impl FnMut(Report)) {
        let o = &self.overflow;
        // Cleared first: motion added from here on raises it again.
        o.pending.swap(false, Ordering::AcqRel);
        let dx = o.dx.swap(0, Ordering::Relaxed) as f64 / FRACTION;
        let dy = o.dy.swap(0, Ordering::Relaxed) as f64 / FRACTION;
        if dx != 0.0 || dy != 0.0 {
            let t = o.last_t.load(Ordering::Relaxed).min(now);
            self.stats.count_turn([dx as f32, dy as f32]);
            each(Report {
                t,
                kind: Kind::Motion {
                    dx: dx as f32,
                    dy: dy as f32,
                },
                mouse: 0,
            });
        }
    }

    #[cold]
    fn take_place(&mut self, now: u64, each: &mut impl FnMut(Report)) {
        let t = self.overflow.place_t.swap(0, Ordering::Acquire);
        let place = self.overflow.place.load(Ordering::Relaxed);
        let (x, y) = (f32::from_bits((place >> 32) as u32), f32::from_bits(place as u32));
        each(Report { t: t.min(now), kind: Kind::Place { x, y }, mouse: 0 });
    }

    #[cold]
    fn resync_buttons(&mut self, now: u64, each: &mut impl FnMut(Report)) {
        let held = self.overflow.held.load(Ordering::Relaxed);
        for button in 0..32u8 {
            let bit = 1u32 << button;
            if (held ^ self.held) & bit != 0 {
                each(Report {
                    t: now,
                    kind: Kind::Button {
                        button,
                        down: held & bit != 0,
                    },
                    mouse: 0,
                });
            }
        }
        self.held = held;
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read everything, one millisecond after the clock began.
    fn sum(rx: &mut Receiver) -> (f64, f64, usize) {
        let (mut x, mut y, mut n) = (0.0, 0.0, 0);
        rx.drain(1_000_000, |r| {
            if let Kind::Motion { dx, dy } = r.kind {
                x += dx as f64;
                y += dy as f64;
            }
            n += 1;
        });
        (x, y, n)
    }

    #[test]
    fn a_flood_is_summed_and_clicks_survive_it() {
        let (mut tx, mut rx) = queue_of(1024);
        for i in 0..50_000u64 {
            tx.motion(i, 1.0, -0.25);
            if i == 40_000 {
                tx.button(i, 0, true);
            }
        }
        let mut pressed = false;
        let (mut x, mut y) = (0.0, 0.0);
        rx.drain(60_000, |r| match r.kind {
            Kind::Motion { dx, dy } => {
                x += dx as f64;
                y += dy as f64;
            }
            Kind::Button { button: 0, down } => pressed = down,
            _ => {}
        });
        assert_eq!((x, y), (50_000.0, -12_500.0));
        assert!(pressed);
        // Back to normal afterwards.
        tx.motion(60_001, 3.0, 0.0);
        assert_eq!(sum(&mut rx), (3.0, 0.0, 1));
    }

    #[test]
    fn of_too_many_places_the_newest_stays() {
        let (mut tx, mut rx) = queue_of(64);
        for i in 1..=5_000u64 {
            tx.place(i, i as f32, -(i as f32));
        }
        let mut last = None;
        rx.drain(5_000, |r| last = Some((r.t, r.kind)));
        assert_eq!(last, Some((5_000, Kind::Place { x: 5_000.0, y: -5_000.0 })));
        rx.drain(5_001, |_| panic!("once"));
    }

    #[test]
    fn buttons_past_the_reserve_are_resynced() {
        let (mut tx, mut rx) = queue_of(2);
        for i in 0..4001u64 {
            tx.button(i, 0, i % 2 == 0);
        }
        let mut held = false;
        rx.drain(5000, |r| {
            if let Kind::Button { down, .. } = r.kind {
                held = down;
            }
        });
        assert!(held);
    }

    #[test]
    fn late_reads_are_counted_and_the_latest_is_kept() {
        let (mut tx, rx) = queue();
        for age in [2_000_000, 7_000_000, 1_000_000] {
            tx.read_late(age);
        }
        assert_eq!(rx.late_reads(), (3, 7_000_000));
    }

    #[test]
    fn a_repeated_press_is_one_press() {
        let (mut tx, mut rx) = queue();
        tx.button(1, 0, true);
        tx.button(2, 0, true);
        tx.release_buttons(3);
        assert_eq!(sum(&mut rx).2, 2);
    }

    #[test]
    fn no_motion_is_lost_under_load() {
        const N: u64 = 300_000;
        let (mut tx, mut rx) = queue_of(64);
        let producer = std::thread::spawn(move || {
            for i in 0..N {
                tx.motion(i, 1.0, 2.0);
            }
        });
        let (mut x, mut y) = (0.0, 0.0);
        while !producer.is_finished() {
            let got = sum(&mut rx);
            x += got.0;
            y += got.1;
        }
        producer.join().unwrap();
        let got = sum(&mut rx);
        assert_eq!((x + got.0, y + got.1), (N as f64, 2.0 * N as f64));
    }
}
