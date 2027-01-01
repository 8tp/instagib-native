//! `src/game/carry.ts` and `floors.ts`: floors that take along whoever stands on them (the slides and
//! the car wash of the Drive-in), and floors that carry the sound of a step further.
//!
//! One walks on a belt as on any floor, only the floor moves; the speed one has on leaving it is
//! one's own.

use crate::boxes::{Aabb, Vec3};
use crate::constants::PLAYER_RADIUS;

/// A box that moves what stands on it, by its number, and how: x and z in m/s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belt {
    pub index: usize,
    pub by: [f64; 2],
}

/// Between the feet and the floor they stand on.
const ON: f64 = 0.02;
/// A slide is a stair of low boxes, and nobody hops down it: so far below, the next one still holds
/// one, until one jumps or boosts.
const HOLD: f64 = 0.45;

fn under(b: &Aabb, p: Vec3, r: f64) -> bool {
    p[0] - r < b.max[0] && p[0] + r > b.min[0] && p[2] - r < b.max[2] && p[2] + r > b.min[2]
}

fn by(belts: &[Belt], index: usize) -> Option<[f64; 2]> {
    belts.iter().find(|b| b.index == index).map(|b| b.by)
}

/// What the floor under these feet does. Half on it and half beside it: the box in the middle counts,
/// and without one there the first at the edge.
pub fn carry_under(boxes: &[Aabb], belts: &[Belt], feet: Vec3) -> Option<[f64; 2]> {
    let on = |b: &Aabb| (b.max[1] - feet[1]).abs() < ON && under(b, feet, PLAYER_RADIUS);
    if !belts.iter().any(|b| on(&boxes[b.index])) {
        return None;
    }
    let mut edge = None;
    for (i, b) in boxes.iter().enumerate() {
        if !on(b) {
            continue;
        }
        if under(b, feet, 0.0) {
            return by(belts, i);
        }
        edge = edge.or(Some(i));
    }
    by(belts, edge?)
}

/// The same for somebody else, whose place comes over the line and is rounded: nearly on it is on it.
pub fn carried_at(boxes: &[Aabb], belts: &[Belt], feet: Vec3) -> Option<[f64; 2]> {
    let on = |b: &Aabb| under(b, feet, 0.0) && feet[1] > b.max[1] - 0.1 && feet[1] < b.max[1] + 0.25;
    belts.iter().find(|b| on(&boxes[b.index])).map(|b| b.by)
}

/// The top of the next box of a slide right below the feet. None: another floor comes first, or none.
pub fn slide_below(boxes: &[Aabb], belts: &[Belt], feet: Vec3) -> Option<f64> {
    let below = |b: &Aabb| b.max[1] <= feet[1] + 1e-3 && under(b, feet, PLAYER_RADIUS);
    let mut top: Option<f64> = None;
    for belt in belts {
        let b = &boxes[belt.index];
        if below(b) && b.max[1] > feet[1] - HOLD && top.is_none_or(|top| b.max[1] > top) {
            top = Some(b.max[1]);
        }
    }
    let top = top?;
    (!boxes.iter().any(|b| b.max[1] > top && below(b))).then_some(top)
}

/// How far the steps on each box are heard against the usual, and the furthest of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Loud {
    pub boxes: Vec<f64>,
    pub most: f64,
}

impl Loud {
    /// The box under a pair of feet, if there is one within `drop`. Its tag says what it is made of.
    pub fn box_under(boxes: &[Aabb], at: Vec3, drop: f64) -> Option<usize> {
        let (mut top, mut found) = (f64::NEG_INFINITY, None);
        for (i, b) in boxes.iter().enumerate() {
            let y = b.max[1];
            if y <= top || y > at[1] + 0.1 || y < at[1] - drop {
                continue;
            }
            if at[0] < b.min[0] || at[0] > b.max[0] || at[2] < b.min[2] || at[2] > b.max[2] {
                continue;
            }
            (top, found) = (y, Some(i));
        }
        found
    }

    /// How far a step made there is heard by ears that hear the usual one `reach` metres away.
    /// `dist` saves the search for somebody too far off anyway.
    pub fn reach(&self, boxes: &[Aabb], at: Vec3, reach: f64, dist: f64) -> f64 {
        if dist >= reach * self.most {
            return 0.0;
        }
        reach * Loud::box_under(boxes, at, 0.6).map_or(1.0, |i| self.boxes[i])
    }
}
