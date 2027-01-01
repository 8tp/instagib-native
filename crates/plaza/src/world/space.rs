//! Places, turns and flat pictures in the world, in the renderer's own numbers.

use ig_render::plaza::{Flat, How, Sheet};
use ig_render::{Corner, Mat4, placed};
use ig_sim::Vec3;

use crate::tables::Sign;
use crate::view::{Shot, way_of};

pub type V3 = [f32; 3];

pub fn small(p: Vec3) -> V3 {
    p.map(|v| v as f32)
}

pub fn add(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

pub fn mixed(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

pub fn long(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn unit(a: V3) -> V3 {
    let l = long(a).max(1e-6);
    a.map(|v| v / l)
}

/// Standing there as it is, this much larger along each side.
pub fn sized(at: V3, [x, y, z]: V3) -> Mat4 {
    [[x, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0], [0.0, 0.0, z, 0.0], [at[0], at[1], at[2], 1.0]]
}

/// Turned on the spot.
pub fn turned(at: V3, yaw: f32, size: f32) -> Mat4 {
    placed(at, [0.0, yaw, 0.0], size)
}

pub fn point(m: &Mat4, p: V3) -> V3 {
    std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
}

/// Something flat that stands upright.
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    at: V3,
    right: V3,
    ahead: V3,
}

impl Wall {
    pub fn new(at: V3, yaw: f32) -> Wall {
        let (sin, cos) = yaw.sin_cos();
        Wall { at, right: [-cos, 0.0, sin], ahead: [-sin, 0.0, -cos] }
    }

    pub fn of(s: &Sign) -> Wall {
        Wall::new(small(s.at), s.yaw as f32)
    }

    /// So far to its right, up, and before it.
    pub fn point(&self, x: f32, y: f32, out: f32) -> V3 {
        let p = add(add(self.at, self.right, x), self.ahead, out);
        [p[0], p[1] + y, p[2]]
    }

    /// Four corners around such a place, as [`Pen::quad`] takes them.
    pub fn quad(&self, [x, y]: [f32; 2], [w, h]: [f32; 2], out: f32) -> [V3; 4] {
        let corner = |a: f32, b: f32| self.point(x + a * w / 2.0, y + b * h / 2.0, out);
        [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)]
    }
}

/// Who looks: where from, and what is to the right, up and ahead of them.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: V3,
    pub right: V3,
    pub up: V3,
    pub ahead: V3,
}

impl Eye {
    pub fn new(shot: Shot) -> Eye {
        let ahead = small(way_of(shot.yaw, shot.pitch));
        let right = [shot.yaw.cos() as f32, 0.0, -shot.yaw.sin() as f32];
        Eye { at: small(shot.at), right, up: cross(right, ahead), ahead }
    }

    pub fn far(&self, p: V3) -> f32 {
        long(add(p, self.at, -1.0))
    }
}

/// Where a picture is on its sheet, from its top left: the left, the top, the right and the lower edge.
pub type Cut = [f32; 4];

/// What flat things are drawn with.
#[derive(Clone, Copy, Debug)]
pub struct Pen {
    pub sheet: Sheet,
    pub how: How,
    pub order: u8,
}

impl Pen {
    /// A colour alone.
    pub fn plain(how: How, order: u8) -> Pen {
        Pen { sheet: Sheet::Corner, how, order }
    }

    pub fn three(self, out: &mut Vec<Flat>, at: [V3; 3], color: [f32; 4]) {
        let corners = at.map(|at| Corner { at, color, uv: Corner::PLAIN });
        out.push(Flat { sheet: self.sheet, how: self.how, order: self.order, corners });
    }

    /// Four corners in a row around it, each with a colour of its own.
    pub fn blend(self, out: &mut Vec<Flat>, four: [(V3, V3); 4]) {
        for three in [[0, 1, 2], [0, 2, 3]] {
            let corners = three.map(|i| Corner { at: four[i].0, color: solid(four[i].1), uv: Corner::PLAIN });
            out.push(Flat { sheet: self.sheet, how: self.how, order: self.order, corners });
        }
    }

    /// Four corners: lower left, lower right, upper right, upper left.
    pub fn quad(self, out: &mut Vec<Flat>, at: [V3; 4], [u0, v0, u1, v1]: Cut, color: [f32; 4]) {
        let uv = [[u0, v1], [u1, v1], [u1, v0], [u0, v0]];
        let corner = |i: usize| Corner { at: at[i], color, uv: uv[i] };
        for three in [[0, 1, 2], [0, 2, 3]] {
            out.push(Flat { sheet: self.sheet, how: self.how, order: self.order, corners: three.map(corner) });
        }
    }

    /// One that always faces us.
    pub fn facing(self, out: &mut Vec<Flat>, eye: &Eye, at: V3, [w, h]: [f32; 2], cut: Cut, color: [f32; 4]) {
        let corner = |a: f32, b: f32| add(add(at, eye.right, a * w / 2.0), eye.up, b * h / 2.0);
        self.quad(out, [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)], cut, color);
    }
}

/// A colour as it is written for a screen, as light.
pub fn light(hex: &str) -> V3 {
    let n = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0xff_ffff);
    light_of(n)
}

pub const fn bytes(hex: u32) -> [u8; 3] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8]
}

pub fn light_of(hex: u32) -> V3 {
    bytes(hex).map(|v| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

pub fn times(c: V3, k: f32) -> V3 {
    c.map(|v| v * k)
}

pub fn solid([r, g, b]: V3) -> [f32; 4] {
    [r, g, b, 1.0]
}

pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// A spring that is damped, solved exactly for each step: it lands the same however often it is asked.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub to: f32,
    hz: f32,
    damp: f32,
}

impl Spring {
    pub fn new(x: f32, hz: f32, damp: f32) -> Spring {
        Spring { x, v: 0.0, to: x, hz, damp: damp.min(0.999) }
    }

    pub fn to(mut self, to: f32) -> Spring {
        self.to = to;
        self
    }

    pub fn step(&mut self, dt: f32) -> f32 {
        let (w, z) = (self.hz * std::f32::consts::TAU, self.damp);
        let wd = w * (1.0 - z * z).sqrt();
        let (e, (s, c)) = ((-z * w * dt).exp(), (wd * dt).sin_cos());
        let from = self.x - self.to;
        let b = (self.v + z * w * from) / wd;
        self.v = e * ((b * wd - z * w * from) * c - (from * wd + z * w * b) * s);
        self.x = self.to + e * (from * c + b * s);
        self.x
    }

    pub fn snap(&mut self, x: f32) {
        (self.x, self.to, self.v) = (x, x, 0.0);
    }
}

/// Chance, for what is only to look at.
#[derive(Clone, Copy, Debug)]
pub struct Chance(crate::battle::reel::Dice);

impl Default for Chance {
    fn default() -> Chance {
        Chance(crate::battle::reel::Dice(0x51_7cc1))
    }
}

impl Chance {
    /// 0 to 1.
    pub fn next(&mut self) -> f32 {
        self.0.roll() as f32
    }

    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }

    pub fn side(&mut self) -> f32 {
        if self.next() < 0.5 { -1.0 } else { 1.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_faces_us_stands_upright_before_us() {
        let eye = Eye::new(Shot { at: [0.0, 1.6, 0.0], yaw: 0.0, pitch: 0.0, fov: 73.0 });
        assert!(long(add(eye.up, [0.0, 1.0, 0.0], -1.0)) < 1e-6 && long(add(eye.ahead, [0.0, 0.0, -1.0], -1.0)) < 1e-6);
        let mut out = Vec::new();
        Pen::plain(How::Veil, 1).facing(&mut out, &eye, [0.0, 1.6, -5.0], [2.0, 1.0], [0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        assert_eq!(out[0].corners[0].at, [-1.0, 1.1, -5.0]);
        assert_eq!(out[0].corners[0].uv, [0.0, 1.0], "the lower left corner of the picture");
    }

    #[test]
    fn a_spring_lands_the_same_however_often_it_is_asked() {
        let (mut a, mut b) = (Spring::new(0.0, 2.8, 0.5).to(1.0), Spring::new(0.0, 2.8, 0.5).to(1.0));
        a.step(0.5);
        (0..50).for_each(|_| _ = b.step(0.01));
        assert!((a.x - b.x).abs() < 1e-4 && (a.v - b.v).abs() < 1e-3);
    }
}
