//! Somebody picked from the list is too far away to be asked: a chip leads the way until they are in
//! reach.

use ig_sim::Vec3;

use crate::tables::tables;
use crate::wire::Who;

/// Seconds, then it was forgotten.
const LONG: f64 = 90.0;
/// Metres up or down that still count as being there.
const LEVEL: f64 = 1.5;

/// Where they are from where we look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub right: f64,
    pub ahead: f64,
    /// Whole metres.
    pub far: u32,
}

#[derive(Debug, Default)]
pub struct Guide {
    pub to: Option<Who>,
    /// None: they are not to be seen just now.
    pub way: Option<Way>,
    until: f64,
}

impl Guide {
    pub fn lead(&mut self, to: Option<Who>, now: f64) {
        self.until = now + LONG;
        if self.to != to {
            (self.to, self.way) = (to, None);
        }
    }

    /// Once a frame. `feet`: of whom it leads to; `off`: something else is on.
    pub fn step(&mut self, feet: Option<Vec3>, me: Vec3, yaw: f64, off: bool, now: f64) {
        if self.to.is_none() {
            return;
        }
        let way = feet.map(|f| {
            let (x, z) = (f[0] - me[0], f[2] - me[2]);
            let (sin, cos) = yaw.sin_cos();
            let far = x.hypot(z);
            let there = far < tables().ask.reach && (f[1] - me[1]).abs() < LEVEL;
            (Way { right: x * cos - z * sin, ahead: -x * sin - z * cos, far: far.round() as u32 }, there)
        });
        if off || now > self.until || way.is_some_and(|(_, there)| there) {
            return self.lead(None, now);
        }
        self.way = way.map(|(w, _)| w);
    }
}
