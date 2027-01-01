//! The person we are looking at: the one within reach whom we could mean now. It stays with one while
//! two stand side by side.

use ig_sim::{Aabb, Vec3};

use super::{PI, clear_line, len, minus, raised, way_of};
use crate::tables::tables;

/// Somebody who stands there. `bot`: one of our own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Person<'a> {
    pub id: &'a str,
    pub bot: bool,
    pub feet: Vec3,
}

const DEG: f64 = PI / 180.0;
/// Metres more to stay with somebody than to begin with them.
const STAY: f64 = 0.4;
/// From the middle of the picture to their edge: to begin, and to stay.
const BEGIN_VIEW: f64 = 12.0 * DEG;
const STAY_VIEW: f64 = 24.0 * DEG;
/// Half a robot.
const WIDE: f64 = 0.35;
/// From the floor to the top of the head: looking at any of it counts.
const FEET: f64 = 0.25;
const HEAD: f64 = 1.75;
/// Metres that a radian off the middle counts for: who is nearer, and who is more in view.
const TURN: f64 = 2.5;
/// Somebody else has to be this many metres better for this long.
const BETTER: f64 = 0.5;
const SURE: f64 = 0.15;
/// A jump or a glance aside doesn't lose them.
const GRACE: f64 = 0.3;

#[derive(Clone, Debug, Default)]
pub struct Facing {
    /// Who, and whether it is one of ours.
    pub at: Option<(String, bool)>,
    lost: f64,
    rival: String,
    rival_for: f64,
}

/// Where we stand and where we look.
#[derive(Clone, Copy, Debug)]
pub struct Looker {
    pub feet: Vec3,
    /// Where the picture is taken from.
    pub from: Vec3,
    pub yaw: f64,
    pub pitch: f64,
}

impl Facing {
    pub fn is(&self, id: &str) -> bool {
        self.at.as_ref().is_some_and(|(at, _)| at == id)
    }

    fn take(&mut self, who: Option<Person>) {
        if who.is_none_or(|p| !self.is(p.id)) {
            self.at = who.map(|p| (p.id.into(), p.bot));
        }
    }

    pub fn clear(&mut self) {
        self.at = None;
        self.rival.clear();
    }

    pub fn update<'a>(&mut self, me: &Looker, people: impl Iterator<Item = Person<'a>>, boxes: &[Aabb], dt: f64) {
        let look = way_of(me.yaw, me.pitch);
        let eye = raised(me.feet, super::EYE);
        let (mut best, mut held) = (None::<(Person, f64)>, None::<(Person, f64)>);
        let mut there = false;
        for p in people {
            let had = self.is(p.id);
            there |= had;
            let reach = tables().ask.reach + if had { STAY } else { 0.0 };
            let away = minus(p.feet, me.feet);
            let far = len(away);
            let level = away[0].hypot(away[2]);
            let level = if level == 0.0 { 1.0 } else { level };
            let ahead = (-me.yaw.sin() * away[0] - me.yaw.cos() * away[2]) / level;
            // (In third person the camera sees behind us.)
            if far > reach || ahead < if had { 0.0 } else { 0.3 } {
                continue;
            }
            let off = off_middle(me.from, look, p.feet);
            if off > if had { STAY_VIEW } else { BEGIN_VIEW } {
                continue;
            }
            if ![1.2, 1.7].iter().any(|h| clear_line(boxes, eye, raised(p.feet, *h))) {
                continue;
            }
            // One of ours is only meant when nobody else is.
            let cost = far + TURN * off + if p.bot { (tables().ask.reach + STAY) * 2.0 } else { 0.0 };
            if had {
                held = Some((p, cost));
            }
            if best.is_none_or(|(_, least)| cost < least) {
                best = Some((p, cost));
            }
        }
        let Some((held, mine)) = held else {
            self.lost += dt;
            if self.at.is_some() && there && self.lost < GRACE && best.is_none() {
                return;
            }
            self.rival.clear();
            return self.take(best.map(|(p, _)| p));
        };
        self.lost = 0.0;
        match best {
            Some((p, least)) if p.id != held.id && mine - least > BETTER => {
                self.rival_for = if self.rival == p.id { self.rival_for + dt } else { 0.0 };
                if self.rival != p.id {
                    p.id.clone_into(&mut self.rival);
                }
                if self.rival_for >= SURE {
                    self.take(Some(p));
                    self.rival.clear();
                }
            }
            _ => self.rival.clear(),
        }
    }
}

/// The angle from the middle of the picture to the edge of a body standing at `feet`.
fn off_middle(from: Vec3, look: Vec3, feet: Vec3) -> f64 {
    let (x, z) = (feet[0] - from[0], feet[2] - from[2]);
    let floor = x.hypot(z);
    // The height at which the look passes them, or the end of them that is nearest to it.
    let level = look[0].hypot(look[2]);
    let rise = look[1] / if level == 0.0 { 1e-6 } else { level };
    let y = (from[1] + rise * floor).clamp(feet[1] + FEET, feet[1] + HEAD) - from[1];
    let far = floor.hypot(y).max(1e-6);
    let cos = (look[0] * x + look[1] * y + look[2] * z) / far;
    (cos.clamp(-1.0, 1.0).acos() - WIDE.atan2(far)).max(0.0)
}
