//! Bones: each one's turn from the one before it, and where that puts them all. At rest no bone is
//! turned and limbs hang straight down; up is +y and the robot looks along -z.

use super::People;
use crate::math::{Quat, STILL, V3, both, cross, dot, long, minus, plus, to_axes, turned, undone, unit};

pub const BONES: usize = 21;

pub(super) const NAMES: [&str; BONES] = [
    "root",
    "hips",
    "spine",
    "chest",
    "neck",
    "head",
    "clavicle.L",
    "upperArm.L",
    "foreArm.L",
    "hand.L",
    "clavicle.R",
    "upperArm.R",
    "foreArm.R",
    "hand.R",
    "thigh.L",
    "shin.L",
    "foot.L",
    "thigh.R",
    "shin.R",
    "foot.R",
    "crest",
];

/// Their numbers. Of pairs the left one comes first.
pub mod bone {
    pub const ROOT: usize = 0;
    pub const HIPS: usize = 1;
    pub const SPINE: usize = 2;
    pub const CHEST: usize = 3;
    pub const NECK: usize = 4;
    pub const HEAD: usize = 5;
    pub const CLAVICLE: [usize; 2] = [6, 10];
    pub const UPPER_ARM: [usize; 2] = [7, 11];
    pub const HAND: [usize; 2] = [9, 13];
    pub const THIGH: [usize; 2] = [14, 17];
    pub const SHIN: [usize; 2] = [15, 18];
    pub const FOOT: [usize; 2] = [16, 19];
    pub const CREST: usize = 20;
}

/// Where every bone is, as the robot sees it.
#[derive(Clone, Copy, Debug)]
pub struct Bones {
    pub at: [V3; BONES],
    pub turn: [Quat; BONES],
}

#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub turns: [Quat; BONES],
    pub root: V3,
    pub hips: V3,
    pub now: Bones,
}

impl Rig {
    pub fn new() -> Rig {
        let now = Bones { at: [[0.0; 3]; BONES], turn: [STILL; BONES] };
        Rig { turns: [STILL; BONES], root: [0.0; 3], hips: [0.0; 3], now }
    }

    /// Finds these bones from those before them. Every bone comes after the one it hangs on.
    pub fn solve(&mut self, people: &People, which: std::ops::Range<usize>) {
        for i in which {
            let off = people.from_parent[i];
            if i == 0 {
                self.now.at[0] = plus(off, self.root, 1.0);
                self.now.turn[0] = self.turns[0];
                continue;
            }
            let off = if i == bone::HIPS { plus(off, self.hips, 1.0) } else { off };
            let parent = people.parents[i];
            self.now.at[i] = plus(self.now.at[parent], turned(self.now.turn[parent], off), 1.0);
            self.now.turn[i] = both(self.now.turn[parent], self.turns[i]);
        }
    }

    /// Turns a bone so that it stands like this for the robot. What hangs on it is found later.
    pub fn stand(&mut self, people: &People, i: usize, turn: Quat) {
        self.turns[i] = both(undone(self.now.turn[people.parents[i]]), turn);
    }

    /// A limb of two bones whose end comes to `target`, its joint towards `pole`. `flex`: the side the
    /// second bone folds to: -1 forward for arms, 1 back for legs. The end's own turn is left.
    pub fn reach(&mut self, people: &People, upper: usize, target: V3, pole: V3, flex: f32) {
        let (lower, end) = (upper + 1, upper + 2);
        let (a, b) = (people.from_parent[lower][1].abs(), people.from_parent[end][1].abs());
        let from = self.now.at[upper];
        let way = minus(target, from);
        let far = long(way);
        let way = if far < 1e-5 { [0.0, -1.0, 0.0] } else { way.map(|v| v / far) };
        let far = far.clamp((a - b).abs() + 1e-3, a + b - 1e-4);
        let cos = ((a * a + far * far - b * b) / (2.0 * a * far)).clamp(-1.0, 1.0);
        let sin = (1.0 - cos * cos).sqrt();
        let square = |v: V3, to: V3| plus(v, to, -dot(v, to));
        let mut side = square(pole, way);
        if dot(side, side) < 1e-8 {
            side = square([0.0, 0.0, -flex], way);
            if dot(side, side) < 1e-8 {
                side = [1.0, 0.0, 0.0];
            }
        }
        let side = unit(side);
        let joint = plus(plus(from, way, a * cos), side, a * sin);
        let first = unit(minus(joint, from));
        let second = unit(minus(plus(from, way, far), joint));
        let mut bend = square(second, first);
        if dot(bend, bend) < 1e-6 {
            bend = plus(side.map(|v| -v), first, dot(side, first));
        }
        let z = unit(bend).map(|v| v * flex);
        let up = first.map(|v| -v);
        let hinge = unit(cross(up, z));
        self.stand(people, upper, to_axes(hinge, up, unit(cross(hinge, up))));
        self.solve(people, upper..upper + 1);
        let up = second.map(|v| -v);
        self.stand(people, lower, to_axes(hinge, up, unit(cross(hinge, up))));
        self.solve(people, lower..end + 1);
    }
}
