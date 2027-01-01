//! Our own robots who live there. Their bodies are everybody's, but what they do is made of layers: legs
//! that walk or stand, what goes on all the time over them, and now and then something else on top.

use crate::figure::Figure;
use crate::math::{Quat, V3, both, cross, dot, eased, minus, plus, set, turned, unit, yxz};
use crate::plaza::Files;
use crate::robot::gait::{Gait, Motion, wrapped};
use crate::robot::posture::{Spec, solve};
use crate::robot::{PropKind, bone, people};

/// Where a stick lies in a hand, from the wrist.
const PALM: V3 = [0.0, -0.065, -0.012];
/// How the broom stands beside one who only holds it.
const UPRIGHT: V3 = [0.1, 1.0, 0.12];
/// So far over the floor it is then.
const LIFT: f32 = 0.05;
/// Arms swing against the legs: so much of a step.
const SWING: f32 = 0.45;
const SWEEPS: f32 = 9.0;
/// Cup and saucer in their hands: as in the taunt with them.
const TEA: [(PropKind, usize, V3, V3); 2] = [
    (PropKind::Teacup, bone::HAND[1], [-0.06, -0.06, 0.035], [-std::f32::consts::FRAC_PI_2, 0.0, 0.0]),
    (PropKind::Saucer, bone::HAND[0], [0.062, -0.09, -0.01], [0.0, 0.0, -std::f32::consts::FRAC_PI_2]),
];

/// What one never puts down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kept {
    #[default]
    Nothing,
    Tea,
    Broom,
}

/// What one does, from the bottom up. The numbers are of the clips in `plaza/folk.pack`.
#[derive(Clone, Copy, Debug)]
pub struct Layers<'a> {
    /// Over legs that walk, not over a stance.
    pub legs: bool,
    pub always: &'a [u16],
    pub once: Option<u16>,
    /// How many seconds into `once`.
    pub since: f32,
    /// The head turns to the side and up as well.
    pub head: [f32; 2],
    pub sweeps: bool,
}

/// A moment in which one is seen.
#[derive(Clone, Copy, Debug)]
pub struct Moment<'a> {
    pub feet: V3,
    pub yaw: f32,
    pub does: Layers<'a>,
    /// What it did before, while it is still on its way from there: 0 to 1.
    pub from: Option<(Layers<'a>, f32)>,
    pub eye: V3,
    /// A clock that only goes forward, and seconds since the last of these.
    pub time: (f32, f32),
    pub calm: bool,
}

/// Somebody the town draws itself. Who is no resident is moved as [`Figure`] has it.
#[derive(Clone, Debug)]
pub struct Local {
    pub figure: Figure,
    pub shown: bool,
    /// Near enough for the sun to throw a shadow.
    pub casts: bool,
    pub keeps: Kept,
    gait: Gait,
    before: Option<(V3, f32)>,
    speed: f32,
    sweeps: f32,
}

impl Local {
    pub fn new(figure: Figure, keeps: Kept) -> Local {
        let gait = Gait::new();
        Local { figure, shown: true, casts: true, keeps, gait, before: None, speed: 0.0, sweeps: 0.0 }
    }

    /// Nobody has seen it for a while: it need not come from anywhere.
    pub fn forget(&mut self) {
        (self.gait, self.before) = (Gait::new(), None);
    }

    /// The legs walk as far as it went.
    fn walks(&mut self, m: &Moment) -> Spec {
        let (now, dt) = m.time;
        let (feet, yaw) = self.before.replace((m.feet, m.yaw)).unwrap_or((m.feet, m.yaw));
        let mut motion = Motion { dt, grounded: true, time: now, ..Motion::default() };
        if dt > 0.0 {
            let (sin, cos) = m.yaw.sin_cos();
            let (x, z) = ((m.feet[0] - feet[0]) / dt, (m.feet[2] - feet[2]) / dt);
            motion.vel = [x * cos - z * sin, x * sin + z * cos];
            self.speed += (x.hypot(z) - self.speed) * eased(10.0, dt);
            motion.turning = wrapped(m.yaw - yaw) / dt;
        }
        motion.speed = self.speed;
        let mut legs = people().stand;
        self.gait.step(&motion, &mut legs);
        for s in 0..2 {
            legs.hand[s][2] += legs.foot[1 - s][2] * SWING;
        }
        legs
    }

    pub fn step(&mut self, files: &Files, m: &Moment) {
        let list = people();
        let legs = self.walks(m);
        let (now, dt) = m.time;
        let written = |l: &Layers| {
            let mut to = if l.legs { legs } else { list.taunting };
            let clip = |n: &u16| files.clips.get(usize::from(*n));
            for c in l.always.iter().filter_map(clip) {
                c.write(now, &mut to);
            }
            if let Some(c) = l.once.as_ref().and_then(clip) {
                c.write(l.since, &mut to);
            }
            let [aside, up] = l.head;
            to.add(bone::NECK, [up * 0.35, aside * 0.4, 0.0]);
            to.add(bone::HEAD, [up * 0.65, aside * 0.6, 0.0]);
            to
        };
        let is = written(&m.does);
        let rig = &mut self.figure.animator.rig;
        match m.from {
            Some((was, k)) if k < 1.0 => solve(list, rig, &written(&was), Some((&is, k))),
            _ => solve(list, rig, &is, None),
        }
        let root = (m.feet, yxz([0.0, m.yaw, 0.0]));
        self.figure.settle(root, false, m.eye, m.calm, dt);
        self.holds(m.does.sweeps, root, dt);
    }

    /// What is in its hands, over what a taunt would put there.
    fn holds(&mut self, sweeps: bool, root: (V3, Quat), dt: f32) {
        let bones = self.figure.animator.rig.now;
        let world = |at: V3, turn: Quat| set(plus(root.0, turned(root.1, at), 1.0), both(root.1, turn), 1.0);
        match self.keeps {
            Kept::Nothing => {}
            Kept::Tea => {
                for (held, (what, on, at, turn)) in self.figure.held.iter_mut().zip(TEA) {
                    let at = plus(bones.at[on], turned(bones.turn[on], at), 1.0);
                    *held = Some((what, world(at, both(bones.turn[on], yxz(turn)))));
                }
            }
            Kept::Broom => {
                self.sweeps += (f32::from(u8::from(sweeps)) - self.sweeps) * eased(SWEEPS, dt);
                let [left, right] = bone::HAND.map(|i| plus(bones.at[i], turned(bones.turn[i], PALM), 1.0));
                let (at, turn) = broom(left, right, self.sweeps);
                self.figure.held[0] = Some((PropKind::Broom, world(at, turn)));
            }
        }
    }
}

/// Where the broom is: through both hands while it sweeps, else upright in the right one. It always
/// reaches the floor: the hands may slip along the stick a little.
fn broom(left: V3, right: V3, sweeps: f32) -> (V3, Quat) {
    let mut stick = unit(UPRIGHT);
    let between = unit(minus(left, right));
    if sweeps > 0.01 && between[1] > 0.3 {
        stick = unit(crate::math::mixed(stick, between, sweeps));
    }
    let lift = LIFT * (1.0 - sweeps);
    (plus(right, stick, (lift - right[1]) / stick[1]), towards(stick))
}

/// The shortest turn from upright to there.
fn towards(way: V3) -> Quat {
    let up = [0.0, 1.0, 0.0];
    let [x, y, z] = cross(up, way);
    let w = 1.0 + dot(up, way);
    let l = (x * x + y * y + z * z + w * w).sqrt().max(1e-6);
    [x / l, y / l, z / l, w / l]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_broom_reaches_the_floor() {
        for (sweeps, floor) in [(0.0, LIFT), (1.0, 0.0), (0.5, LIFT / 2.0)] {
            let (at, turn) = broom([0.04, 1.27, -0.26], [0.28, 0.93, -0.32], sweeps);
            assert!((at[1] - floor).abs() < 1e-5, "{sweeps}: {at:?}");
            // … and it goes through the right hand.
            let along = turned(turn, [0.0, 1.0, 0.0]);
            let hand = plus(at, along, (0.93 - at[1]) / along[1]);
            assert!(crate::math::long(minus(hand, [0.28, 0.93, -0.32])) < 1e-4, "{hand:?}");
        }
    }
}
