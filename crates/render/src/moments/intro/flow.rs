//! What flies about in an intro: pieces that fall and bounce, and smoke. Chance had its turn when it
//! was recorded; from there on both move here, by the intro's own clock (`Bits` and `Smoke` in
//! `intros/set.ts`).

use bytemuck::{Pod, Zeroable};
use ig_pack::Rgb;

use super::script::{How, Puff, Thrown};
use crate::math::{Quat, V3, about, both, cross, dot, lerp, long, minus, plus, rows, set, smooth, unit};

/// `Bit` in intro_set.wgsl: three rows, and its colour; w: which of the things it belongs to.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Bit {
    pub rows: [[f32; 4]; 3],
    pub color: [f32; 4],
}

/// `Quad` in intro_set.wgsl: something that is always seen from the front.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Quad {
    /// w: how far it is turned.
    pub at: [f32; 4],
    /// Width, height, its shape, and which of the things it belongs to.
    pub size: [f32; 4],
    pub color: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
struct Piece {
    at: V3,
    vel: V3,
    /// Radians a second.
    turn: V3,
    way: Quat,
    size: V3,
    life: f32,
    full: f32,
    color: Rgb,
}

const NONE: Piece = Piece {
    at: [0.0; 3],
    vel: [0.0; 3],
    turn: [0.0; 3],
    way: [0.0, 0.0, 0.0, 1.0],
    size: [0.0; 3],
    life: 0.0,
    full: 1.0,
    color: [0.0; 3],
};

impl Piece {
    fn step(&mut self, how: &How, i: f32, dt: f32) {
        self.life -= dt;
        let drag = (-how.drag * dt).exp();
        self.vel = self.vel.map(|v| v * drag);
        self.vel[1] -= how.gravity * dt;
        if how.flutter > 0.0 {
            self.vel[0] += (self.life * 5.0 + i).sin() * how.flutter * dt;
            self.vel[2] += (self.life * 4.0 + i * 2.0).cos() * how.flutter * dt;
        }
        self.at = plus(self.at, self.vel, dt);
        if self.at[1] < how.floor + 0.01 && self.vel[1] < 0.0 {
            self.at[1] = how.floor + 0.01;
            self.vel = [self.vel[0] * 0.6, -self.vel[1] * how.bounce, self.vel[2] * 0.6];
            self.turn = self.turn.map(|v| v * 0.5);
        }
        let fast = long(self.turn);
        if how.streak == 0.0 && fast > 1e-3 {
            self.way = both(about(self.turn.map(|v| v / fast), fast * dt), self.way);
        }
    }
}

/// Pieces of one kind.
#[derive(Debug)]
pub struct Pieces {
    how: How,
    /// The number of the thing they are.
    pub thing: usize,
    all: Vec<Piece>,
}

impl Pieces {
    pub fn new(how: How, thing: usize, count: usize) -> Pieces {
        Pieces { how, thing, all: vec![NONE; count] }
    }

    pub fn clear(&mut self) {
        self.all.fill(NONE);
    }

    /// `own`: the colour of the wearer; `late`: this many seconds ago.
    pub fn throw(&mut self, t: &Thrown, own: Rgb, late: f32) {
        let color = std::array::from_fn(|i| t.color[i] + t.share[i] * own[i]);
        let (at, vel, turn, way, size) = (t.at, t.vel, t.turn, t.way, t.size);
        self.all[t.place] = Piece { at, vel, turn, way, size, life: t.life, full: t.life, color };
        self.all[t.place].step(&self.how, t.place as f32, late);
    }

    /// `dt` seconds of the intro's clock.
    pub fn step(&mut self, dt: f32) {
        for (i, p) in self.all.iter_mut().enumerate().filter(|p| p.1.life > 0.0) {
            p.step(&self.how, i as f32, dt);
        }
    }

    /// Those that are still there. Nothing big flies into the lens, which is at `eye`.
    pub fn show(&self, eye: V3, to: &mut Vec<Bit>) {
        let how = self.how;
        for p in self.all.iter().filter(|p| p.life > 0.0) {
            let left = (p.life / p.full).clamp(0.0, 1.0);
            let near = smooth(0.5, 1.9, long(minus(p.at, eye)));
            let place = if how.streak > 0.0 {
                let fast = long(p.vel);
                let thin = p.size[0] * (left * 3.0).min(1.0);
                streak(
                    p.at,
                    if fast > 0.0 { p.vel.map(|v| v / fast) } else { [0.0, 0.0, 1.0] },
                    thin * near,
                    thin.max(fast * how.streak) * near,
                )
            } else {
                let size = (left * 5.0).min(1.0) * near;
                let mut m = set(p.at, p.way, 1.0);
                for (axis, long) in m.iter_mut().zip(p.size) {
                    *axis = axis.map(|v| v * long * size);
                }
                rows(&m)
            };
            let light = if how.fade { 0.15 + 0.85 * left * left } else { 1.0 };
            let [r, g, b] = p.color.map(|v| v * light);
            to.push(Bit { rows: place, color: [r, g, b, self.thing as f32] });
        }
    }
}

/// `long` along `way`, and as thin as it is wide.
fn streak(at: V3, way: V3, thin: f32, long: f32) -> [[f32; 4]; 3] {
    let aside = if way[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let x = unit(cross(aside, way));
    let y = cross(way, x);
    std::array::from_fn(|r| [x[r] * thin, y[r] * thin, way[r] * long, at[r]])
}

fn drift(p: &mut Puff, dt: f32) {
    p.age += dt;
    if p.age >= 0.0 {
        p.vel = p.vel.map(|v| v * (-1.6 * dt).exp());
        p.at = plus(p.at, p.vel, dt);
    }
}

/// The smoke of one kind.
#[derive(Debug)]
pub struct Smoke {
    pub thing: usize,
    most: usize,
    all: Vec<Puff>,
    /// Of its own clock.
    pub time: f32,
    order: Vec<(f32, usize)>,
}

impl Smoke {
    pub fn new(thing: usize, most: usize) -> Smoke {
        Smoke { thing, most, all: Vec::with_capacity(most * 2), time: 0.0, order: Vec::with_capacity(most * 2) }
    }

    pub fn clear(&mut self) {
        self.all.clear();
        self.time = 0.0;
    }

    /// One that came `late` seconds ago.
    pub fn puff(&mut self, p: &Puff, late: f32) {
        let mut p = *p;
        drift(&mut p, late);
        self.all.push(p);
    }

    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        for p in &mut self.all {
            drift(p, dt);
        }
        self.all.retain(|p| p.age < p.life);
    }

    /// The farthest first.
    pub fn show(&mut self, eye: V3, to: &mut Vec<Quad>) {
        self.order.clear();
        let far = |p: &Puff| {
            let way = minus(p.at, eye);
            dot(way, way)
        };
        self.order.extend(self.all.iter().enumerate().filter(|p| p.1.age >= 0.0).map(|(i, p)| (far(p), i)));
        self.order.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (_, i) in self.order.iter().take(self.most) {
            let p = &self.all[*i];
            let u = p.age / p.life;
            let size = lerp(p.size[0], p.size[1], 1.0 - (1.0 - u).powi(3));
            let thick = p.k * smooth(0.0, 0.08, u) * (1.0 - smooth(0.45, 1.0, u));
            let [x, y, z] = p.at;
            to.push(Quad {
                at: [x, y, z, 0.0],
                size: [size, size, 0.0, self.thing as f32],
                color: [p.spot[0], p.spot[1], 1.0, thick],
            });
        }
    }
}
