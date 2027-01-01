//! At the cars people sell from: which spot is before us, and the picture while its window is open: the
//! open trunk from behind, over the window.

use ig_sim::{Aabb, Vec3};

use super::swing::Swing;
use super::trade::{Free, OVER_THE_WINDOW, Side, in_the_way, pair_shot};
use super::{Shot, flat, raised};
use crate::tables::{Spot, tables};

/// From the spot to the middle of what is in the trunk.
const TRUNK: f64 = 1.9;
/// How far off one may look, and a little farther once it is before us: cosines.
const TOWARDS: f64 = 0.5;
const STAYS: f64 = 0.15;
/// Not from a roof.
const LEVEL: f64 = 1.2;

/// From the spot towards the car. (Its yaw is where the trunk opens to: from the car to whoever stands
/// there.)
fn ahead(s: &Spot, m: f64) -> Vec3 {
    [s.at[0] + s.yaw.sin() * m, s.at[1], s.at[2] + s.yaw.cos() * m]
}

/// The nearest one we look at. `was`: the one of the frame before.
pub fn spot_before(feet: Vec3, yaw: f64, spots: &[Spot], was: Option<usize>) -> Option<usize> {
    let (mut best, mut least) = (None, f64::INFINITY);
    for (n, s) in spots.iter().enumerate() {
        if flat(s.at, feet) > tables().cars.reach || (s.at[1] - feet[1]).abs() > LEVEL {
            continue;
        }
        let t = ahead(s, TRUNK);
        let (x, z) = (t[0] - feet[0], t[2] - feet[2]);
        let d = x.hypot(z).max(0.01);
        let facing = (-yaw.sin() * x - yaw.cos() * z) / d;
        let same = was == Some(n);
        if facing < TOWARDS - if same { STAYS } else { 0.0 } {
            continue;
        }
        let off = d - facing - if same { 0.4 } else { 0.0 };
        if off < least {
            (best, least) = (Some(n), off);
        }
    }
    best
}

/// Half of the car, and from the price tags up to the sign, a little from above.
const HALF: f64 = 1.0;
const LOW: f64 = 0.3;
const FREE: Free = Free { top: 0.02, tall: 2.5, low: 1.7, ..OVER_THE_WINDOW };
/// Radians off straight behind it.
const TURNS: [f64; 3] = [0.28, -0.28, 0.0];

fn car_shot(s: &Spot, boxes: &[Aabb], aspect: f64) -> (Shot, [Vec3; 2]) {
    let tail = ahead(s, 1.0);
    // As one looks at it.
    let (x, z) = (-s.yaw.cos() * HALF, s.yaw.sin() * HALF);
    let ends = [-1.0, 1.0].map(|k| [tail[0] + x * k, s.at[1] + LOW, tail[2] + z * k]);
    let car = ahead(s, TRUNK + 1.7);
    let other = |b: &&Aabb| {
        b.max[0] < car[0] - 1.4 || b.min[0] > car[0] + 1.4 || b.max[2] < car[2] - 2.7 || b.min[2] > car[2] + 2.7
    };
    let others: Vec<Aabb> = super::near(boxes, tail, 16.0).iter().filter(other).copied().collect();
    let (mut best, mut most) = (Shot::default(), f64::NEG_INFINITY);
    for turn in TURNS {
        let shot = pair_shot(ends[0], ends[1], Side { turn, rise: 0.0 }, &others, aspect, &FREE);
        let far = flat(shot.at, tail);
        if far > most + 0.05 {
            (best, most) = (shot, far);
        }
    }
    (best, ends)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CarView {
    pub swing: Swing,
    spot: Option<usize>,
    /// For this shape of the picture.
    shot: Option<(f64, Shot, [Vec3; 2])>,
}

impl CarView {
    pub fn start(&mut self, spot: usize) {
        self.swing.on = true;
        (self.spot, self.shot) = (Some(spot), None);
    }

    /// Once a frame. `from`: the picture as it would be without the window.
    pub fn place(&mut self, from: &Shot, boxes: &[Aabb], aspect: f64, dt: f64, still: bool) -> Shot {
        let Some(spot) = self.spot.and_then(|n| tables().places.stalls.get(n)) else { return *from };
        if self.shot.is_none_or(|(a, ..)| a != aspect) {
            let (shot, ends) = car_shot(spot, boxes, aspect);
            self.shot = Some((aspect, shot, ends));
        }
        let Some((_, shot, _)) = self.shot else { return *from };
        let now = self.swing.swing(from, &shot, raised(ahead(spot, 1.0), 1.4), boxes, dt, still);
        if !self.swing.active() {
            *self = CarView::default();
        }
        now
    }

    pub fn covers(&self, feet: Vec3) -> bool {
        let Some((_, shot, [a, b])) = &self.shot else { return false };
        self.swing.out > 0.3 && in_the_way(feet, shot, *a, *b, false)
    }
}
