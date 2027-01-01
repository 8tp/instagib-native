//! The colour behind a thing: a star, cut out, in the colour of its tier; two of them turn against each
//! other for the rare ones. And the light it throws: on the ground, and around the thing itself. Both come
//! and go softly; nothing flashes. `screens/case/burst.ts` and `hub/battle-burst.ts`.

use std::f32::consts::TAU;

use ig_render::plaza::{Flat, How, Sheet};

use super::space::{Eye, Pen, Spring, V3, add, light_of, solid, times};

/// Over the marks on the lot.
const OVER: f32 = 0.07;
/// Each second.
const COMES: f32 = 14.0;
const GOES: f32 = 3.5;

/// A star of so many points, turned so far: how deep it is cut, and how large it is.
fn star(
    out: &mut Vec<Flat>,
    eye: &Eye,
    at: V3,
    (points, inner): (u32, f32),
    turn: f32,
    size: f32,
    (order, color): (u8, V3),
) {
    let corner = |i: u32| {
        let a = i as f32 / (points * 2) as f32 * TAU + turn;
        let r = size * if i % 2 == 1 { inner } else { 1.0 };
        add(add(at, eye.right, a.cos() * r), eye.up, a.sin() * r)
    };
    let pen = Pen::plain(How::Veil, order);
    for i in 0..points * 2 {
        pen.three(out, [at, corner(i), corner(i + 1)], solid(color));
    }
}

#[derive(Debug)]
pub struct Star {
    size: Spring,
    color: V3,
    two: bool,
    t: f32,
}

impl Default for Star {
    fn default() -> Star {
        Star { size: Spring::new(0.0, 2.6, 0.55), color: [0.0; 3], two: false, t: 0.0 }
    }
}

impl Star {
    pub fn show(&mut self, color: u32, rank: u8) {
        (self.color, self.two) = (light_of(color), rank >= 2);
        (self.size.to, self.size.v) = (0.5 + f32::from(rank) * 0.035, 2.0);
    }

    pub fn hide(&mut self) {
        self.size.to = 0.0;
    }

    pub fn step(&mut self, out: &mut Vec<Flat>, eye: &Eye, at: V3, dt: f32) {
        let size = self.size.step(dt);
        if size <= 0.01 {
            return;
        }
        self.t += dt;
        let at = add(at, eye.ahead, 0.35);
        if self.two {
            star(out, eye, at, (12, 0.62), -self.t * 0.24, size * 1.32, (4, times(self.color, 0.4)));
        }
        star(out, eye, at, (9, 0.74), self.t * 0.35, size, (5, times(self.color, 0.86)));
    }
}

#[derive(Debug, Default)]
pub struct Light {
    k: f32,
    to: f32,
    size: f32,
    color: V3,
}

impl Light {
    pub fn show(&mut self, color: u32, rank: u8, more: f32) {
        self.color = light_of(color);
        self.to = (0.4 + f32::from(rank) * 0.1) * more;
        self.size = (2.0 + f32::from(rank) * 0.35) * more.sqrt();
    }

    pub fn hide(&mut self) {
        self.to = 0.0;
    }

    /// `at`: on the ground; `up`: how far over it the thing is; `fine`: around that, too.
    pub fn step(&mut self, out: &mut Vec<Flat>, eye: &Eye, at: V3, up: f32, (dt, fine): (f32, bool)) {
        let rate = if self.to > self.k { COMES } else { GOES };
        self.k += (self.to - self.k) * (1.0 - (-rate * dt).exp());
        if self.k <= 0.01 {
            return;
        }
        let pen = Pen { sheet: Sheet::Corner, how: How::Glow, order: 3 };
        let all = [0.0, 0.0, 1.0, 1.0];
        let half = self.size * 1.3 / 2.0;
        let corner = |x: f32, z: f32| [at[0] + x * half, at[1] + OVER, at[2] + z * half];
        let ground = [corner(-1.0, 1.0), corner(1.0, 1.0), corner(1.0, -1.0), corner(-1.0, -1.0)];
        pen.quad(out, ground, all, solid(times(self.color, self.k * 1.3)));
        if fine {
            let air = add([at[0], at[1] + up, at[2]], eye.ahead, 0.6);
            // (It has faded out where it meets the ground.)
            let size = (self.size * 1.4).min(up * 2.6);
            pen.facing(out, eye, air, [size; 2], all, solid(times(self.color, self.k * 0.8)));
        }
    }
}
