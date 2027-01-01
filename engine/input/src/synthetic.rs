//! A mouse without a mouse: scripted motion and clicks at any report rate.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use aim_rt::clock::now_ns;
use aim_rt::wait::Waiter;

use crate::queue::{Kind, Report, Sender};

/// What the hand does at a time in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// Where the mouse is, in counts.
    pub x: f64,
    pub y: f64,
    /// Held buttons, bit 0 being the left one.
    pub buttons: u8,
}

pub struct Script<F> {
    pub rate_hz: f64,
    /// How far a report may stray from its slot, as a share of the interval.
    pub jitter: f64,
    pub seed: u32,
    pub hand: F,
}

/// The reports of a script, stamped from 0 in time order.
pub struct Reports<F> {
    script: Script<F>,
    index: u64,
    rng: u32,
    at: (f64, f64),
    buttons: u8,
    t: u64,
    /// Reports of the current slot still to hand out.
    pending: [Option<Report>; 9],
}

impl<F: FnMut(f64) -> Hand> Script<F> {
    pub fn reports(self) -> Reports<F> {
        let rng = self.seed | 1;
        Reports {
            script: self,
            index: 0,
            rng,
            at: (0.0, 0.0),
            buttons: 0,
            t: 0,
            pending: [None; 9],
        }
    }
}

/// Play reports in real time into a queue, their time 0 being `start`, until
/// they end or `stop` is set.
pub fn play(
    reports: impl Iterator<Item = Report> + Send + 'static,
    mut sender: Sender,
    start: u64,
    stop: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        aim_rt::thread::prioritize(aim_rt::thread::Role::Input);
        let mut waiter = Waiter::new();
        for report in reports {
            waiter.until(start + report.t);
            if stop.load(Ordering::Relaxed) {
                return;
            }
            // Stamped as an OS backend stamps: when the thread saw it.
            send(
                &mut sender,
                Report {
                    t: now_ns(),
                    ..report
                },
            );
        }
    })
}

pub fn send(sender: &mut Sender, report: Report) {
    sender.from(report.mouse);
    match report.kind {
        Kind::Motion { dx, dy } => sender.motion(report.t, dx as f64, dy as f64),
        Kind::Button { button, down } => sender.button(report.t, button, down),
        Kind::Place { x, y } => sender.place(report.t, x, y),
        Kind::Wheel { dy } => sender.wheel(report.t, dy as f64),
    }
}

impl<F: FnMut(f64) -> Hand> Reports<F> {
    /// -0.5..0.5
    fn noise(&mut self) -> f64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as f64 / u32::MAX as f64 - 0.5
    }

    fn fill(&mut self) {
        self.index += 1;
        let slot = self.index as f64 + self.noise() * self.script.jitter.clamp(0.0, 0.99);
        let t = (slot / self.script.rate_hz * 1e9) as u64;
        self.t = t.max(self.t + 1);
        let hand = (self.script.hand)(self.t as f64 / 1e9);
        // A mouse reports whole counts and keeps the rest.
        let (x, y) = (hand.x.round(), hand.y.round());
        let (dx, dy) = ((x - self.at.0) as f32, (y - self.at.1) as f32);
        if dx != 0.0 || dy != 0.0 {
            self.pending[8] = Some(Report {
                t: self.t,
                kind: Kind::Motion { dx, dy },
                mouse: 0,
            });
        }
        self.at = (x, y);
        let changed = hand.buttons ^ self.buttons;
        self.buttons = hand.buttons;
        for button in (0..8u8).filter(|b| changed & (1 << b) != 0) {
            let down = hand.buttons & (1 << button) != 0;
            self.pending[button as usize] = Some(Report {
                t: self.t,
                kind: Kind::Button { button, down },
                mouse: 0,
            });
        }
    }
}

impl<F: FnMut(f64) -> Hand> Iterator for Reports<F> {
    type Item = Report;

    fn next(&mut self) -> Option<Report> {
        loop {
            // Motion first: a click lands where the mouse is by then.
            if let Some(report) = self.pending.iter_mut().rev().find_map(Option::take) {
                return Some(report);
            }
            self.fill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_add_up_to_the_path() {
        let script = Script {
            rate_hz: 8000.0,
            jitter: 0.9,
            seed: 7,
            hand: |t: f64| Hand {
                x: 4000.0 * t,
                y: -900.0 * (t * 3.0).sin(),
                buttons: (t % 0.2 > 0.1) as u8,
            },
        };
        let (mut x, mut y, mut last, mut edges) = (0.0, 0.0, 0, 0);
        for r in script.reports().take_while(|r| r.t < 1_000_000_000) {
            assert!(r.t >= last);
            last = r.t;
            match r.kind {
                Kind::Motion { dx, dy } => {
                    assert!(dx.fract() == 0.0 && dy.fract() == 0.0);
                    x += dx as f64;
                    y += dy as f64;
                }
                Kind::Button { .. } => edges += 1,
                Kind::Place { .. } | Kind::Wheel { .. } => {}
            }
        }
        assert!((x - 4000.0).abs() <= 2.0, "{x}");
        assert!((y + 900.0 * 3f64.sin()).abs() <= 2.0, "{y}");
        assert_eq!(edges, 9);
    }
}
