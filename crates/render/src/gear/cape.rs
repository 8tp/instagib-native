//! Capes (`wearables/cape.ts`): a little cloth of points on springs in the world. Its upper edge is
//! pinned to the back; the rest hangs, lags behind, flutters, and stays off the back and the legs.

use ig_pack::{Pack, Part};
use serde::Deserialize;

use super::Head;
use crate::math::{Mat4, V3, cross, dot, minus, plus, unit};
use crate::robot::BODIES;

const GRAVITY: f32 = -9.8;
const STEP: f32 = 1.0 / 60.0;
const ROUGH_STEP: f32 = 1.0 / 30.0;
const DRAG: f32 = 1.15;
/// Of the speed, what is left after a sixtieth of a second.
const KEEPS: f32 = 0.988;
const PLEATS: f32 = 3.0;
const PLEAT: f32 = 0.016;
/// The back of the wearer, told by how far out it is: across and up from its lower end.
const WIDE: usize = 9;
const HIGH: usize = 25;
const CELL: f32 = 0.025;
const LOW: f32 = 0.86;
const CLEAR: f32 = 0.014;
/// The cloth goes no further back, and no further out than the shoulders.
const MOST_BACK: f32 = 0.46;
const MOST_ASIDE: f32 = 0.36;
/// Further from one picture to the next is being put somewhere else.
const TELEPORT: f32 = 1.5;
const MOST_POINTS: usize = 42;
const MOST_ACROSS: usize = 6;

#[derive(Debug, Deserialize)]
pub struct Written {
    nodes: [usize; 2],
    columns: Vec<f32>,
    rows: Vec<f32>,
    walls: [Part; BODIES],
    rest: [Part; BODIES],
}

/// What a cape is cut like.
#[derive(Debug)]
pub struct Cut {
    across: usize,
    down: usize,
    /// Where the corners that are drawn are between the points.
    columns: Vec<f32>,
    rows: Vec<f32>,
    fits: [Fit; BODIES],
}

#[derive(Debug)]
struct Fit {
    wall: Vec<f32>,
    /// From where things are worn on the back.
    rest: Vec<V3>,
}

impl Cut {
    pub(super) fn new(pack: &Pack<Head>, w: &Written) -> Cut {
        let [across, down] = w.nodes;
        assert!(across <= MOST_ACROSS && across * down <= MOST_POINTS, "the exporter knows no finer cape");
        let fit = |b: usize| Fit {
            wall: pack.floats(w.walls[b]).to_vec(),
            rest: pack.floats(w.rest[b]).as_chunks::<3>().0.to_vec(),
        };
        Cut { across, down, columns: w.columns.clone(), rows: w.rows.clone(), fits: std::array::from_fn(fit) }
    }
}

/// A ball that the cloth stays out of.
pub type Ball = (V3, f32);

/// One that hangs on somebody.
#[derive(Clone, Debug)]
pub struct Cape {
    at: [V3; MOST_POINTS],
    before: [V3; MOST_POINTS],
    pins: [V3; MOST_ACROSS],
    fresh: bool,
    rough: bool,
    time: f32,
    /// Seconds that were not worked out yet.
    owed: f32,
    /// As it is drawn: where each corner is from where it is worn, and its normal.
    pub corners: Vec<[[f32; 4]; 2]>,
}

fn through(m: &Mat4, p: V3) -> V3 {
    std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
}

/// Of a matrix that only turns and moves.
fn back_through(m: &Mat4, p: V3) -> V3 {
    let off = minus(p, [m[3][0], m[3][1], m[3][2]]);
    std::array::from_fn(|c| dot([m[c][0], m[c][1], m[c][2]], off))
}

impl Fit {
    fn back(&self, x: f32, y: f32) -> f32 {
        let u = (x / CELL).min(WIDE as f32 - 1.001);
        let v = ((y - LOW) / CELL).clamp(0.0, HIGH as f32 - 1.001);
        let (i, j) = (u as usize, v as usize);
        let (u, v) = (u - i as f32, v - j as f32);
        let row = |j: usize| {
            let w = &self.wall[j * WIDE + i..];
            w[0] + (w[1] - w[0]) * u
        };
        row(j) + (row(j + 1) - row(j)) * v
    }
}

impl Cape {
    pub fn new(cut: &Cut, body: u8, rough: bool) -> Cape {
        let corners = vec![[[0.0; 4]; 2]; cut.columns.len() * cut.rows.len()];
        let none = [[0.0; 3]; MOST_POINTS];
        let mut cape = Cape {
            at: none,
            before: none,
            pins: [[0.0; 3]; MOST_ACROSS],
            fresh: true,
            rough,
            time: 0.0,
            owed: 0.0,
            corners,
        };
        let rest = &cut.fits[usize::from(body)].rest;
        cape.at[..rest.len()].copy_from_slice(rest);
        cape.draw(cut, body, [0.0; 3], &crate::math::set([0.0; 3], crate::math::STILL, 1.0));
        cape
    }

    pub fn rough(&self) -> bool {
        self.rough
    }

    /// Begins again from how it hangs at rest.
    pub fn forget(&mut self) {
        self.fresh = true;
    }

    /// `on`: where it is worn, in the world; `origin`: the same on the resting body. Between two
    /// steps of the cloth it rides the back as it is.
    pub fn step(
        &mut self,
        cut: &Cut,
        body: u8,
        (on, origin): (&Mat4, V3),
        balls: &[Ball],
        (going, calm): (V3, bool),
        dt: f32,
    ) {
        let fit = &cut.fits[usize::from(body)];
        let (across, count) = (cut.across, cut.across * cut.down);
        let mut pins = self.pins;
        for (pin, rest) in pins.iter_mut().zip(&fit.rest[..across]) {
            *pin = through(on, *rest);
        }
        let moved = minus(pins[0], self.pins[0]);
        if self.fresh || dot(moved, moved) > TELEPORT * TELEPORT {
            for (i, rest) in fit.rest.iter().enumerate() {
                self.at[i] = through(on, *rest);
            }
            (self.before, self.pins, self.fresh) = (self.at, pins, false);
            self.owed = STEP;
        }
        self.owed += dt.clamp(0.0, 0.1);
        // A cloth that is worked out a hundred and forty times a second looks no smoother for more.
        if self.owed < 1.0 / 144.0 {
            return;
        }
        let dt = std::mem::take(&mut self.owed);
        let steps = (dt / if self.rough { ROUGH_STEP } else { STEP } - 1e-6).ceil().max(1.0);
        let h = dt / steps;
        let keeps = KEEPS.powf(h * 60.0);
        let flutter = if calm { 0.15 } else { 0.55 };
        for s in 1..=steps as u32 {
            self.time += h;
            for n in across..count {
                let vel = minus(self.at[n], self.before[n]).map(|v| v * keeps);
                self.before[n] = self.at[n];
                let air = plus(vel.map(|v| v / h), going, 1.0);
                let (row, column) = ((n / across) as f32, (n % across) as f32);
                let fast = dot(air, air).sqrt().min(14.0);
                let wave = (self.time * 11.0 + column * 1.9 + row * 2.7).sin();
                let f = fast * flutter * (row / (cut.down - 1) as f32) * wave;
                let pull = [-DRAG * air[0] + f * 0.5, GRAVITY - DRAG * air[1] + f, -DRAG * air[2]];
                self.at[n] = plus(plus(self.at[n], vel, 1.0), pull, h * h);
            }
            for (i, pin) in pins[..across].iter().enumerate() {
                self.at[i] = crate::math::mixed(self.pins[i], *pin, s as f32 / steps);
                self.before[i] = self.at[i];
            }
            for _ in 0..if self.rough { 2 } else { 3 } {
                self.tighten(cut, fit);
                self.keep_off(fit, across..count, on, origin, balls);
            }
        }
        self.pins = pins;
        self.draw(cut, body, origin, on);
    }

    /// Every point back to how far it is from those beside it. The upper edge does not give.
    fn tighten(&mut self, cut: &Cut, fit: &Fit) {
        let (across, down) = (cut.across, cut.down);
        let mut link = |a: usize, b: usize| {
            let long = crate::math::long(minus(fit.rest[a], fit.rest[b]));
            let way = minus(self.at[b], self.at[a]);
            let far = crate::math::long(way).max(1e-6);
            let off = (far - long) / far;
            if a < across {
                self.at[b] = plus(self.at[b], way, -off);
            } else {
                self.at[a] = plus(self.at[a], way, off * 0.5);
                self.at[b] = plus(self.at[b], way, -off * 0.5);
            }
        };
        for j in 1..down {
            for i in 0..across - 1 {
                link(j * across + i, j * across + i + 1);
            }
        }
        for a in 0..across * (down - 1) {
            link(a, a + across);
        }
    }

    fn keep_off(&mut self, fit: &Fit, which: std::ops::Range<usize>, on: &Mat4, origin: V3, balls: &[Ball]) {
        for p in &mut self.at[which] {
            let [x, y, z] = plus(back_through(on, *p), origin, 1.0);
            let aside = x.abs();
            let wall = if y > LOW { fit.back(aside, y) + CLEAR } else { 0.1 };
            let back = if aside < 0.2 { z.max(wall) } else { z }.min(MOST_BACK);
            let inside = x.clamp(-MOST_ASIDE, MOST_ASIDE);
            if back != z || inside != x {
                *p = through(on, minus([inside, y, back], origin));
            }
            for (at, r) in balls {
                let off = minus(*p, *at);
                let d2 = dot(off, off);
                if d2 < r * r && d2 > 1e-10 {
                    *p = plus(*at, off, r / d2.sqrt());
                }
            }
        }
    }

    /// The corners between the points, with pleats, and over the back, never in it.
    fn draw(&mut self, cut: &Cut, body: u8, origin: V3, on: &Mat4) {
        let fit = &cut.fits[usize::from(body)];
        let (across, down) = (cut.across, cut.down);
        let mut normals = [[0.0f32; 3]; MOST_POINTS];
        for (n, normal) in normals[..across * down].iter_mut().enumerate() {
            let (i, j) = (n % across, n / across);
            let at = |i: usize, j: usize| self.at[j * across + i];
            let wide = minus(at((i + 1).min(across - 1), j), at(i.saturating_sub(1), j));
            let high = minus(at(i, (j + 1).min(down - 1)), at(i, j.saturating_sub(1)));
            let out = cross(wide, high);
            *normal = if dot(out, out) > 0.0 { unit(out) } else { out };
        }
        let columns = cut.columns.len();
        for (r, &v) in cut.rows.iter().enumerate() {
            let fv = v * (down - 1) as f32;
            let j = (fv as usize).min(down - 2);
            let deep = v.powf(0.7);
            for (c, &u) in cut.columns.iter().enumerate() {
                let fu = u * (across - 1) as f32;
                let i = (fu as usize).min(across - 2);
                let (tu, tv) = (fu - i as f32, fv - j as f32);
                let of = |from: &[V3; MOST_POINTS]| -> V3 {
                    let n = j * across + i;
                    let (a, b) = (from[n], from[n + 1]);
                    let (c, d) = (from[n + across], from[n + across + 1]);
                    crate::math::mixed(crate::math::mixed(a, b, tu), crate::math::mixed(c, d, tu), tv)
                };
                let pleat = PLEAT * (u * std::f32::consts::TAU * PLEATS).cos() * deep;
                let [x, y, mut z] = back_through(on, plus(of(&self.at), of(&normals), pleat));
                let (aside, up) = ((x + origin[0]).abs(), y + origin[1]);
                if v > 0.0 && up > LOW && aside < 0.2 {
                    z = z.max(fit.back(aside, up) + 0.008 - origin[2]);
                }
                self.corners[r * columns + c][0] = [x, y, z, 0.0];
            }
        }
        self.shade(cut);
    }

    /// Two rows or columns that meet where the colour changes count as one.
    fn shade(&mut self, cut: &Cut) {
        fn beside(list: &[f32], i: usize) -> [usize; 2] {
            let last = list.len() - 1;
            let (mut low, mut high) = (i.saturating_sub(1), (i + 1).min(last));
            if low > 0 && list[i] - list[low] < 1e-6 {
                low -= 1;
            }
            if high < last && list[high] - list[i] < 1e-6 {
                high += 1;
            }
            [low, high]
        }
        let columns = cut.columns.len();
        for r in 0..cut.rows.len() {
            let [up, down] = beside(&cut.rows, r);
            for c in 0..columns {
                let [left, right] = beside(&cut.columns, c);
                let at = |r: usize, c: usize| {
                    let p = self.corners[r * columns + c][0];
                    [p[0], p[1], p[2]]
                };
                let out = cross(minus(at(down, c), at(up, c)), minus(at(r, right), at(r, left)));
                let [x, y, z] = if dot(out, out) > 0.0 { unit(out) } else { out };
                self.corners[r * columns + c][1] = [x, y, z, 0.0];
            }
        }
    }
}
