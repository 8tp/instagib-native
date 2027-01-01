//! `src/game/doors/doors.ts`: a black doorway that lets one out of another one across the map, still
//! moving as one was relative to the frame.
//!
//! A door is an opening in a thick wall with a shallow recess behind it. The recess is ordinary solid
//! boxes, so a shot that goes in stops there and nothing else has to know. The moment the middle of a
//! body is a little way inside the wall it stands as far out of the other door, turned by the angle
//! between the two. Nobody is told of it: two places a tick apart say it all.

use std::f64::consts::PI;

use crate::boxes::Vec3;
use crate::maths::{atan2, cos, hypot3, max, min, round, sin};

/// Half the width of the opening, its height, and how deep the recess is: no speed reaches its back
/// wall in one tick.
pub const HALF: f64 = 1.2;
pub const HEIGHT: f64 = 3.2;
pub const DEPTH: f64 = 1.4;
/// How far in the change happens.
pub const SILL: f64 = 0.1;
/// Two places of one body further apart than this were not walked. Every pair of doors is much
/// further apart, and nobody covers it between two ticks.
pub const JUMP: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Door {
    /// The middle of the threshold: on the surface of the wall, at the height of the floor.
    pub at: Vec3,
    /// The way one walks out of it, along x and z: one of them is 0, the other 1 or -1.
    pub out: [f64; 2],
}

impl Door {
    /// How far out of the door's wall a point is.
    pub fn out_of(&self, p: Vec3) -> f64 {
        (p[0] - self.at[0]) * self.out[0] + (p[2] - self.at[2]) * self.out[1]
    }

    fn along(&self, p: Vec3) -> f64 {
        (p[0] - self.at[0]) * self.out[1] - (p[2] - self.at[2]) * self.out[0]
    }

    fn in_frame(&self, p: Vec3, slack: f64) -> bool {
        self.along(p).abs() <= HALF + slack && p[1] >= self.at[1] - 0.2 - slack && p[1] <= self.at[1] + HEIGHT + slack
    }
}

/// In at one door and out at the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DoorWay {
    /// Its number on this map. The way back is the one with the last bit turned over.
    pub index: usize,
    pub from: Door,
    pub to: Door,
    /// How far the view turns.
    pub turn: f64,
    cos: f64,
    sin: f64,
}

/// Every way through, both directions of each pair.
pub fn door_ways(pairs: &[[Door; 2]]) -> Vec<DoorWay> {
    let ways = pairs.iter().flat_map(|[a, b]| [(*a, *b), (*b, *a)]);
    ways.enumerate().map(|(index, (from, to))| way(index, from, to)).collect()
}

fn way(index: usize, from: Door, to: Door) -> DoorWay {
    let ([ax, az], [bx, bz]) = (from.out, to.out);
    let mut turn = atan2(bx, bz) - atan2(-ax, -az);
    while turn > PI {
        turn -= PI * 2.0;
    }
    while turn <= -PI {
        turn += PI * 2.0;
    }
    // Quarter turns: exact, so that going there and back is free of rounding.
    DoorWay { index, from, to, turn, cos: round(cos(turn)), sin: round(sin(turn)) }
}

impl DoorWay {
    /// A direction carried through, x and z.
    pub fn turned(&self, [x, z]: [f64; 2]) -> [f64; 2] {
        [x * self.cos + z * self.sin, -x * self.sin + z * self.cos]
    }

    /// A point carried through, on either side of the wall.
    pub fn carried(&self, p: Vec3) -> Vec3 {
        let ([ax, az], [bx, bz]) = (self.from.out, self.to.out);
        let (from, to) = (self.from.at, self.to.at);
        let [x, z] = self.turned([p[0] - (from[0] - ax * SILL), p[2] - (from[2] - az * SILL)]);
        [to[0] - bx * SILL + x, p[1] + (to[1] - from[1]), to[2] - bz * SILL + z]
    }
}

/// After a step that left a body at `p`: the way it has just gone through. Whoever asks moves it
/// (`carried`) and turns its speed and view.
pub fn door_at(ways: &[DoorWay], p: Vec3) -> Option<&DoorWay> {
    ways.iter().find(|w| {
        let out = w.from.out_of(p);
        out < -SILL && out > -DEPTH - 0.5 && w.from.in_frame(p, 0.0)
    })
}

/// Somebody went through a door between two places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transit {
    pub way: DoorWay,
    /// The distance really covered, in the directions of the first room.
    pub moved: Vec3,
    /// 0 to 1 along it: where the threshold was.
    pub t: f64,
    /// The threshold on the way in, and the same spot on the way out.
    pub at: Vec3,
    pub out: Vec3,
}

/// Whether somebody at `from` and then at `to` went through a door in between. `slack` widens the
/// frame a little for news that skipped a tick: the web uses 0.15 to check and 0.4 to draw.
pub fn transit(ways: &[DoorWay], from: Vec3, to: Vec3, slack: f64) -> Option<Transit> {
    if ways.is_empty() || hypot3(to[0] - from[0], to[1] - from[1], to[2] - from[2]) < JUMP {
        return None;
    }
    let mut best = None;
    let mut shortest = 12.0; // Further than any gap between two places can bridge.
    for (i, w) in ways.iter().enumerate() {
        let d0 = w.from.out_of(from);
        // (Somebody who coasted a little way in between two places counts as well.)
        if d0 < -DEPTH - 0.5 {
            continue;
        }
        // Where `to` would be had the first room gone on behind the wall.
        let there = ways[i ^ 1].carried(to);
        let d1 = w.from.out_of(there);
        if d1 > -SILL + 1e-3 {
            continue;
        }
        let moved = [there[0] - from[0], there[1] - from[1], there[2] - from[2]];
        let len = hypot3(moved[0], moved[1], moved[2]);
        if len >= shortest {
            continue;
        }
        let t = if d0 - d1 > 1e-6 { max(0.0, min(1.0, (d0 + SILL) / (d0 - d1))) } else { 0.0 };
        let at = [from[0] + moved[0] * t, from[1] + moved[1] * t, from[2] + moved[2] * t];
        if !w.from.in_frame(at, slack) {
            continue;
        }
        best = Some(Transit { way: *w, moved, t, at, out: w.carried(at) });
        shortest = len;
    }
    best
}

/// A body between two places, `f` of the way from `a` to `b`: in at one door and out at the other. A
/// place and where it looks. None: there is no door between the two, so it is the straight line.
pub fn between(ways: &[DoorWay], a: (Vec3, f64), b: (Vec3, f64), f: f64) -> Option<(Vec3, f64)> {
    let t = transit(ways, a.0, b.0, 0.4)?;
    let p = [a.0[0] + t.moved[0] * f, a.0[1] + t.moved[1] * f, a.0[2] + t.moved[2] * f];
    let turn = t.way.turn;
    let mut by = b.1 - turn - a.1;
    while by > PI {
        by -= PI * 2.0;
    }
    while by < -PI {
        by += PI * 2.0;
    }
    let yaw = a.1 + by * f;
    Some(if f < t.t { (p, yaw) } else { (t.way.carried(p), yaw + turn) })
}
