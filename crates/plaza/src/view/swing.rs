//! From where we looked before to another picture, and back: a bend that goes through no wall, else a cut.

use ig_sim::{Aabb, Vec3};

use super::{Shot, mix, mixed, near, round};

const SWING_SEC: f64 = 0.8;
const STEPS: u32 = 24;
const GAP: f64 = 0.15;

fn bend(a: Vec3, via: Vec3, b: Vec3, s: f64) -> Vec3 {
    let (p, q, r) = ((1.0 - s) * (1.0 - s), 2.0 * s * (1.0 - s), s * s);
    std::array::from_fn(|i| p * a[i] + q * via[i] + r * b[i])
}

/// What the way goes past. None: every one goes through a wall.
pub fn way(from: Vec3, to: Vec3, mid: Vec3, boxes: &[Aabb]) -> Option<Vec3> {
    let close = near(boxes, mid, 14.0);
    let free = |p: Vec3| !close.iter().any(|b| (0..3).all(|i| p[i] > b.min[i] - GAP && p[i] < b.max[i] + GAP));
    let half = mixed(from, to, 0.5);
    // Round the outside.
    let back: Vec3 = std::array::from_fn(|i| half[i] * 2.0 - mid[i]);
    [0.0, 0.5, 1.0, -0.5, -1.0].into_iter().find_map(|k: f64| {
        let via = mixed(half, if k < 0.0 { back } else { mid }, k.abs());
        let clear = (1..STEPS).all(|i| free(bend(from, via, to, f64::from(i) / f64::from(STEPS))));
        clear.then_some(via)
    })
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Swing {
    pub on: bool,
    /// 0: where we looked from before, 1: the other picture.
    pub out: f64,
    /// None: a cut.
    via: Option<Vec3>,
    /// The way it was looked for.
    going: bool,
}

impl Swing {
    /// One that has just set out.
    pub fn begun() -> Swing {
        Swing { on: true, ..Swing::default() }
    }

    pub fn active(&self) -> bool {
        self.on || self.out > 0.0
    }

    /// Once a frame. `mid`: what it goes round. `still`: no moving there, for who wants it calm.
    pub fn swing(&mut self, from: &Shot, to: &Shot, mid: Vec3, boxes: &[Aabb], dt: f64, still: bool) -> Shot {
        if self.going != self.on {
            self.going = self.on;
            self.via = way(from.at, to.at, mid, boxes);
        }
        let step = if still || self.via.is_none() { 1.0 } else { dt / SWING_SEC };
        self.out = (self.out + if self.on { step } else { -step }).clamp(0.0, 1.0);
        if self.out == 0.0 {
            *self = Swing::default();
            return *from;
        }
        let Some(via) = self.via.filter(|_| self.out < 1.0) else { return *to };
        let s = self.out.powi(3) * (self.out * (self.out * 6.0 - 15.0) + 10.0);
        Shot {
            at: bend(from.at, via, to.at, s),
            yaw: from.yaw + round(to.yaw - from.yaw) * s,
            pitch: mix(from.pitch, to.pitch, s),
            fov: mix(from.fov, to.fov, s),
        }
    }
}
