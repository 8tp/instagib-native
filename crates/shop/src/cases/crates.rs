//! The case itself: a picture that falls in, knocks and shakes, until it is shot to pieces. The
//! pieces are boxes that fly and come to rest: `src/screens/case/crate.ts`, `crate-shape.ts`.

use std::sync::LazyLock;

use aim_ui::draw::{Ink, Painter};
use aim_ui::prelude::*;

use super::eye::{Standing, V3, View, add, times};
use super::solid::{lay, of, shaded, solid, turn};
use super::spring::{Dice, Spring, in_out};
use crate::known::{color, known};

/// Its width, height and depth, before it is made larger.
const SIZE: V3 = [1.0, 0.72, 0.78];
/// How large it stands there alone, and how it is turned. Its picture is taken so.
pub const LARGE: f32 = 1.12;
const YAW: f32 = -0.32;
const INK: Color = Color::hex(0x241630);
const METAL: Color = Color::hex(0xE0A51F);
const DEEP: Color = Color::hex(0xB87608);
const CREAM: Color = Color::hex(0xFBF0DC);

struct Piece {
    at: V3,
    turn: V3,
    v: V3,
    spin: V3,
    half: V3,
    color: Color,
    /// The badge: a round one, held by the air.
    coin: bool,
    rest: bool,
}

pub struct Crate {
    kind: String,
    at: V3,
    size: f32,
    yaw: f32,
    squash: Spring,
    tilt: Spring,
    /// How high over the ground it is, while it falls.
    y: f32,
    vy: f32,
    falling: bool,
    pieces: Option<Vec<Piece>>,
    fade: f32,
    fading: bool,
}

/// What came of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    Nothing,
    /// Just now.
    Landed,
    Gone,
}

impl Crate {
    pub fn new(kind: &str, at: V3, size: f32, yaw: f32) -> Crate {
        Crate {
            kind: kind.to_owned(),
            at,
            size,
            yaw: YAW + yaw,
            squash: Spring::new(1.0, 4.6, 0.34),
            tilt: Spring::new(0.0, 7.0, 0.2),
            y: 0.0,
            vy: 0.0,
            falling: false,
            pieces: None,
            fade: 1.0,
            fading: false,
        }
    }

    /// Falls in from above and lands with weight.
    pub fn drop(mut self, from: f32) -> Crate {
        (self.y, self.falling) = (from, true);
        self
    }

    pub fn falling(&self) -> bool {
        self.falling
    }

    pub fn centre(&self) -> V3 {
        add(self.at, [0.0, self.y + SIZE[1] * 0.55 * self.size, 0.0])
    }

    /// Something inside wants out.
    pub fn rattle(&mut self, power: f32, dice: &mut Dice) {
        self.tilt.v += if dice.one() < 0.5 { -2.6 } else { 2.6 } * power;
        self.squash.v += 1.7 * power;
    }

    /// The rubble shrinks away.
    pub fn clear(&mut self) {
        self.fading = true;
    }

    /// Shot: everything flies, away from where the beam came from.
    pub fn burst(&mut self, dir: V3, dice: &mut Dice) {
        if self.pieces.is_some() {
            return;
        }
        let paint = known().crates.get(&self.kind);
        let body = paint.map_or(DEEP, |c| color(&c.body));
        let trim = paint.map_or(CREAM, |c| color(&c.trim));
        let home = turn([0.0, self.yaw, 0.0]);
        let middle = self.centre();
        let mut all = Vec::with_capacity(32);
        for (at, size, paint, coin) in parts() {
            let place = of(self.at, &home, times(at, self.size));
            let mut out = add(place, times(middle, -1.0));
            out[1] += 0.12;
            let long = out.iter().map(|x| x * x).sum::<f32>().sqrt().max(0.01);
            let mut v = add(times(out, (1.6 + dice.one() * 2.6) / long), times(dir, 1.2 + dice.one() * 1.8));
            v[1] += 1.8 + dice.one() * 2.4;
            if v[2] > 0.0 {
                v[2] *= 0.25; // Not into the camera.
            }
            let mut spin = [dice.off() * 16.0, dice.off() * 12.0, dice.off() * 16.0];
            if coin {
                // It goes off like a coin, before everything else: up, and to the side the beam went.
                let (sin, cos) = self.yaw.sin_cos();
                let along = dir[0] * cos - dir[2] * sin;
                let side = if along.abs() > 0.3 { along.signum() } else { 1.0 };
                v = [side * 4.0 * cos + 3.0 * sin, 12.0, 3.0 * cos - side * 4.0 * sin];
                spin = [-13.0, side * 2.0, 0.0];
            }
            let color = match paint {
                Paint::Body => body,
                Paint::Trim => trim,
                Paint::Ink => INK,
                Paint::Metal => METAL,
            };
            let half = times(size, 0.5 * self.size);
            all.push(Piece { at: place, turn: [0.0, self.yaw, 0.0], v, spin, half, color, coin, rest: false });
        }
        self.pieces = Some(all);
    }

    pub fn step(&mut self, dt: f32) -> Came {
        let mut came = Came::Nothing;
        if self.falling {
            self.vy -= 20.0 * dt;
            self.y += self.vy * dt;
            if self.y <= 0.0 {
                (self.y, self.falling) = (0.0, false);
                self.squash.v -= 6.0;
                self.tilt.v += 1.1;
                came = Came::Landed;
            }
        }
        if self.fading {
            self.fade = (self.fade - dt * 3.2).max(0.0);
            if self.fade <= 0.0 {
                return Came::Gone;
            }
        }
        let Some(pieces) = &mut self.pieces else {
            self.squash.step(dt);
            self.tilt.step(dt);
            return came;
        };
        for p in pieces.iter_mut().filter(|p| !p.rest) {
            p.v[1] -= 12.0 * dt;
            if p.coin {
                p.v = times(p.v, (-5.0 * dt).exp());
            }
            p.at = add(p.at, times(p.v, dt));
            p.turn = add(p.turn, times(p.spin, dt));
            let low = self.at[1] + if p.coin { 0.07 } else { 0.04 };
            if p.at[1] < low && p.v[1] < 0.0 {
                p.at[1] = low;
                if p.v[1] > -1.1 {
                    p.rest = true;
                } else {
                    p.v = [p.v[0] * 0.6, p.v[1] * -0.34, p.v[2] * 0.6];
                    p.spin = times(p.spin, 0.45);
                }
            }
        }
        came
    }

    /// Where a `Doll` of it stands while it is whole, and how far that is turned.
    pub fn place(&self, view: &View) -> Option<(Rect, f32)> {
        if self.pieces.is_some() {
            return None;
        }
        let (foot, metre) = view.on(self.at);
        let (w, h) = (SIZE[0] * 1.2 * self.size * metre, (SIZE[1] + 0.2) * self.size * metre * self.fade);
        Some((rect(foot.x - w / 2.0, foot.y - self.y * metre - h, w, h), self.yaw - YAW))
    }

    /// `near`: what lies nearer than this, or farther.
    pub fn show(&self, p: &mut Painter, view: &View, picture: Option<Standing>, light: f32, near: Option<(f32, bool)>) {
        let here = |z: f32| near.is_none_or(|(at, yes)| (z > at) == yes);
        if let Some(pieces) = &self.pieces {
            for one in pieces.iter().filter(|o| here(o.at[2])) {
                one.show(p, view, self.fade, light);
            }
            return;
        }
        let Some(picture) = picture.filter(|_| here(self.at[2])) else { return };
        let (foot, metre) = view.on(self.at);
        let s = self.squash.x.clamp(0.6, 1.4);
        let f = in_out(self.fade);
        let tilt = self.tilt.x * 0.1;
        // Its shadow stays on the ground.
        let (wide, flat) = (0.66 * self.size * metre * f, 0.13 * self.size * metre * f);
        let high = (1.0 - self.y / 3.4).clamp(0.25, 1.0);
        let round = rect(foot.x - wide, foot.y - flat * 1.5, 2.0 * wide, 2.0 * flat);
        let shadow = Shadow { color: INK.alpha(0.5 * high), blur: flat, spread: -flat * 0.4, offset: vec2(0.0, 0.0) };
        p.shadow(round, Corners::round(flat), shadow);
        let up = self.y + tilt.sin().abs() * SIZE[0] * 0.5 * self.size;
        let m =
            Affine::translate(foot.x, foot.y - up * metre) * Affine::rotate(tilt) * Affine::scale(f / s.sqrt(), s * f);
        p.transformed(m, |p| picture.show_at(p, vec2(0.0, 0.0), metre * self.size / LARGE, 1.0));
    }
}

impl Piece {
    fn show(&self, p: &mut Painter, view: &View, fade: f32, light: f32) {
        let t = turn(self.turn);
        let half = times(self.half, fade);
        if !self.coin {
            return solid(p, view, self.at, &t, half, shaded(self.color, light));
        }
        if view.deep(self.at) < 0.4 {
            return;
        }
        // Three discs over each other: an edge, a rim, a field, and the bolt on its front.
        let eye = add(view.pos, times(self.at, -1.0));
        let front = t[2][0] * eye[0] + t[2][1] * eye[1] + t[2][2] * eye[2] > 0.0;
        let r = half[0];
        let mut disc = |r: f32, z: f32, c: Color, bolt: bool| {
            let on = |x: f32, y: f32| view.on(of(self.at, &t, [x * r, y * r, z])).0;
            let m = lay(on(-1.0, 1.0), on(1.0, 1.0), on(-1.0, -1.0), 128.0, 128.0);
            p.transformed(m, |p| {
                p.shape(rect(0.0, 0.0, 128.0, 128.0), Corners::round(64.0), shaded(c, light), None);
                if bolt {
                    p.path(&BOLT, vec2(64.0, 64.0), Ink::Fill, shaded(CREAM, light));
                }
            });
        };
        let deep = half[2];
        if front {
            disc(r, 0.0, INK, false);
            disc(r * 0.93, deep, METAL, false);
            disc(r * 0.72, deep, shaded(DEEP, 1.1), true);
        } else {
            disc(r, deep, INK, false);
            disc(r * 0.97, 0.0, INK, false);
            disc(r * 0.88, 0.0, DEEP, false);
        }
    }
}

/// The bolt of the coin.
static BOLT: LazyLock<Path> = LazyLock::new(|| {
    let all = [(146.0, 58.0), (58.0, 166.0), (107.0, 177.0), (101.0, 251.0), (195.0, 142.0), (143.0, 132.0)];
    Path::polygon(all.map(|(x, y): (f32, f32)| vec2((x - 128.0) * 0.44, (y - 153.0) * 0.44)))
});

#[derive(Clone, Copy)]
enum Paint {
    Body,
    Trim,
    Ink,
    Metal,
}

/// Where each part is on the closed case, how large, and its paint. True: the badge.
fn parts() -> Vec<(V3, V3, Paint, bool)> {
    use Paint::*;
    let [w, h, d] = SIZE;
    let (t, bh) = (0.07, h / 3.0);
    let mut all = Vec::with_capacity(32);
    for i in 0..3 {
        let y = bh * (i as f32 + 0.5);
        for side in [-1.0, 1.0] {
            all.push(([0.0, y, side * (d - t) / 2.0], [w, bh - 0.004, t], Body, false));
            all.push(([side * (w - t) / 2.0, y, 0.0], [t, bh - 0.004, d - t * 2.0], Body, false));
        }
    }
    all.push(([0.0, 0.04, 0.0], [w - t * 2.0, 0.06, d - t * 2.0], Ink, false));
    for s in [-0.32, 0.32] {
        for side in [-1.0, 1.0] {
            all.push(([s, h / 2.0, side * (d / 2.0 + 0.012)], [0.13, h + 0.01, 0.03], Trim, false));
        }
        all.push(([s, h + 0.1, 0.0], [0.13, 0.23, d + 0.18], Trim, false));
    }
    all.push(([0.0, h + 0.1, 0.0], [w + 0.12, 0.2, d + 0.14], Body, false));
    let front = d / 2.0 + 0.07;
    all.push(([0.0, h + 0.105, front], [0.24, 0.155, 0.03], Metal, false));
    all.push(([0.0, h - 0.07, front + 0.03], [0.13, 0.19, 0.03], Metal, false));
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            all.push(([x * (w / 2.0 - 0.046), 0.066, z * (d / 2.0 - 0.046)], [0.12, 0.13, 0.12], Metal, false));
            all.push(([x * w / 2.0, h + 0.1, z * (d / 2.0 + 0.014)], [0.14, 0.216, 0.14], Metal, false));
        }
    }
    all.push(([0.0, 0.3, d / 2.0], [0.43, 0.43, 0.1], Metal, true));
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::eye::AT;

    #[test]
    fn it_lands_bursts_and_is_gone() {
        let mut dice = Dice::from(2);
        let mut c = Crate::new("hat", AT, LARGE, 0.0).drop(3.4);
        // Half a second and a bit: √(2 · 3.4 / 20).
        let n = (0..200).position(|_| c.step(1.0 / 100.0) == Came::Landed).unwrap();
        assert!((55..62).contains(&n), "{n}");
        assert!(!c.falling());
        c.burst([-0.5, 0.0, 0.3], &mut dice);
        (0..600).for_each(|_| _ = c.step(1.0 / 100.0));
        let pieces = c.pieces.as_ref().unwrap();
        // Everything lies on the ground, and nothing flew past the camera.
        assert!(
            pieces.iter().all(|p| p.at[1] >= 0.039 && p.at[1] < 0.08),
            "{:?}",
            pieces.iter().map(|p| p.at[1]).collect::<Vec<_>>()
        );
        c.clear();
        assert!((0..40).any(|_| c.step(1.0 / 100.0) == Came::Gone));
    }
}
