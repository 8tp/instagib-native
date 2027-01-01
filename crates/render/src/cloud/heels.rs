//! Afterburner: two short streaks off the heels of somebody who goes faster than anyone can run. It
//! never helps them: walls hide it, and a fifth of a second later it is gone.

use ig_pack::Rgb;

use super::{P3, Strips, times};
use crate::math::V3;

/// Metres a second: a run is 10.
const FROM: f64 = 11.5;
const FULL: f64 = 15.0;
/// Nothing moves that fast: somebody who began anew elsewhere.
const TELEPORT: f64 = 60.0;
const LIFE: f64 = 0.22;
/// Seconds between two points that are kept.
const STEP: f64 = 1.0 / 50.0;
const POINTS: usize = 13;
/// From the ankle.
pub(crate) const HEEL: V3 = [0.0, -0.055, 0.085];

#[derive(Clone, Copy, Debug, Default)]
struct Mark {
    at: [P3; 2],
    heat: f64,
    age: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Heels {
    /// The oldest first; the last one is where the heels are.
    marks: Vec<Mark>,
    heat: f64,
    since: f64,
    last: Option<P3>,
    pub strips: Strips,
}

impl Heels {
    /// Where they stand and their heels are now, and the colour of their trail if they have one.
    pub fn step(&mut self, feet: V3, heels: [V3; 2], color: Option<Rgb>, dt: f64) {
        let Some(color) = color else {
            self.strips.clear();
            return self.forget();
        };
        if dt <= 0.0 {
            return;
        }
        self.strips.clear();
        let at = feet.map(f64::from);
        let last = self.last.unwrap_or(at);
        let speed = (at[0] - last[0]).hypot(at[2] - last[2]) / dt;
        let gone = speed > TELEPORT || (at[1] - last[1]).abs() / dt > TELEPORT;
        if gone {
            self.forget();
        }
        self.last = Some(at);
        let want = if speed > TELEPORT { 0.0 } else { ((speed - FROM) / (FULL - FROM)).clamp(0.0, 1.0) };
        self.heat += (want - self.heat) * (1.0 - (-14.0 * dt).exp());
        self.marks.iter_mut().for_each(|m| m.age += dt);
        let old =
            self.marks.iter().take_while(|m| m.age > LIFE).count().max((self.marks.len() + 1).saturating_sub(POINTS));
        self.marks.drain(..old);
        if self.heat > 0.02 {
            self.follow(heels, dt);
        }
        if self.strips.most == 0 && !self.marks.is_empty() {
            self.strips = Strips::new([2, POINTS]);
        }
        let color = color.map(f64::from);
        for m in &self.marks {
            let f = (1.0 - m.age / LIFE).max(0.0);
            for (i, at) in m.at.into_iter().enumerate() {
                self.strips.push(i, at, times(color, 1.25 * f.powf(1.2) * m.heat), 0.02 + 0.13 * f.powf(2.2));
            }
        }
    }

    fn follow(&mut self, heels: [V3; 2], dt: f64) {
        self.since += dt;
        if self.since >= STEP || self.marks.is_empty() {
            self.since %= STEP;
            self.marks.push(Mark::default());
        }
        if let Some(now) = self.marks.last_mut() {
            *now = Mark { at: heels.map(|h| h.map(f64::from)), heat: self.heat, age: 0.0 };
        }
    }

    fn forget(&mut self) {
        self.marks.clear();
        (self.heat, self.last) = (0.0, None);
    }
}
