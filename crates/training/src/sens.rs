//! `src/game/training/sens.ts`: is the sensitivity off? Only when thirty flicks say the same: the shots
//! stop short of the robot, or go past it. A person's scatter is large and a wrong tip is worse than
//! none, so everything here has to agree before a word is said.

use ig_sim::maths::round;

use crate::shots::Flick;

const ENOUGH: usize = 30;
/// Flicks looked at, the newest.
pub const KEEP: usize = 60;
/// Smaller than this is not worth changing, and no more than this in one step.
const LEAST: f64 = 0.03;
const MOST: f64 = 0.15;

fn median(list: impl Iterator<Item = f64>) -> f64 {
    let mut s: Vec<f64> = list.collect();
    s.sort_by(f64::total_cmp);
    let m = s.len() >> 1;
    if s.len() % 2 == 1 { s[m] } else { (s[m - 1] + s[m]) / 2.0 }
}

/// The change to offer: 0.08 is to turn 8 % faster. None: nothing to say.
pub fn tip(flicks: &[Flick]) -> Option<f64> {
    let n = flicks.len() as f64;
    if flicks.len() < ENOUGH {
        return None;
    }
    let off = || flicks.iter().map(|f| f.got - 1.0);
    let mid = median(off());
    if mid.abs() < LEAST {
        return None;
    }
    let side = mid.signum();
    // The middle of them is surely off, not just by luck (three standard errors of a median).
    let spread = median(off().map(|v| (v - mid).abs())) * 1.4826;
    if mid.abs() - (3.0 * 1.2533 * spread) / n.sqrt() < 0.005 {
        return None;
    }
    // Three in four lie on that side, and so do three in four of the misses: who shoots early on
    // purpose, at the near edge of the robot, still hits.
    let most = |on_side: usize, all: usize| on_side as f64 >= all as f64 * 0.75;
    if !most(off().filter(|v| v * side > 0.0).count(), flicks.len()) {
        return None;
    }
    let missed = || flicks.iter().filter(|f| !f.hit).map(|f| f.got - 1.0);
    let count = missed().count();
    if count < 6 || !most(missed().filter(|v| v * side > 0.0).count(), count) {
        return None;
    }
    let change = 1.0 / (1.0 + mid) - 1.0;
    Some(round(change.clamp(-MOST, MOST) * 100.0) / 100.0)
}
