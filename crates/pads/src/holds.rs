//! Where a stick rests, how it walks, and when a trigger is down: `src/pad/look.ts` of the web game.

use crate::stick::push;

/// Of the way: worn sticks do not get further.
const FULL: f64 = 0.92;
/// The rest of an old stick is at most so far off the middle ([`crate::kind::Make::rests_within`]) …
const NEAR: f64 = 0.12;
/// … and it moves no more than this …
const STILL: f64 = 0.008;
/// … for so many seconds. A thumb is never that still.
const WAIT: f64 = 1.0;

/// Where a stick rests. Old ones do not come back to the middle: whenever one lies still near it for a
/// second, that is the middle.
#[derive(Clone, Copy, Debug)]
pub struct Rest {
    pub at: [f64; 2],
    from: [f64; 2],
    t: f64,
    near: f64,
}

impl Default for Rest {
    fn default() -> Rest {
        Rest { at: [0.0; 2], from: [0.0; 2], t: 0.0, near: NEAR }
    }
}

impl Rest {
    /// Some come from the shop further off the middle.
    pub fn within(near: f64) -> Rest {
        Rest { near, ..Rest::default() }
    }

    pub fn see(&mut self, [x, y]: [f64; 2], dt: f64) {
        let moved = (x - self.from[0]).abs() > STILL || (y - self.from[1]).abs() > STILL;
        if moved || x.hypot(y) > self.near {
            (self.from, self.t) = ([x, y], 0.0);
            return;
        }
        self.t += dt;
        if self.t >= WAIT {
            self.at = self.from;
        }
    }
}

/// A whole push is so many steps, so that the same push is the same number everywhere.
pub const WALK_STEPS: f64 = 127.0;

/// To the right and forward: a true direction, all the way from about 90 % on.
pub fn walk(x: f64, y: f64, dead: f64) -> [f64; 2] {
    let far = x.hypot(y);
    let k = push(x, y, dead, FULL) / if far > 0.0 { far } else { 1.0 };
    // A half goes up, as JavaScript rounds.
    let whole = |v: f64| (v * k * WALK_STEPS + 0.5).floor() / WALK_STEPS;
    [whole(x), 0.0 - whole(y)]
}

/// A trigger is down from `point` on and up again a good way before it, so that a slow or a trembling
/// finger shoots once.
pub fn pressed(value: f64, was: bool, point: f64) -> bool {
    value >= if was { (point * 0.65).max(0.02) } else { point }
}
