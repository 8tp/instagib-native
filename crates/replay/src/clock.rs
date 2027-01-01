//! How long the killcam stays. The server runs the same clock for the shield of whoever watches.

use ig_sim::Vec3;

use crate::vec::sub;

/// `KILLCAM_DURATION_SEC`.
pub const KILLCAM: f64 = 2.4;
/// Of it, once they have finished their taunt.
const LAST: f64 = 0.25;
/// Longer at most, to see it.
const TAUNT: f64 = 1.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Killcam {
    pub left: f64,
    extra: f64,
}

impl Default for Killcam {
    fn default() -> Killcam {
        Killcam { left: KILLCAM, extra: TAUNT }
    }
}

impl Killcam {
    /// `dt` goes by. How much of it the clock stood still, because the killer is in the middle of a
    /// taunt.
    pub fn step(&mut self, dt: f64, taunting: bool) -> f64 {
        let held = if taunting && self.left <= LAST { dt.min(self.extra) } else { 0.0 };
        self.extra -= held;
        self.left -= dt - held;
        held
    }
}

/// Whoever walks or jumps away from their taunt has ended it.
pub fn strayed(now: Vec3, from: Vec3) -> bool {
    let d = sub(now, from);
    d[0].hypot(d[2]) > 0.6 || d[1] > 0.5
}
