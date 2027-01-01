//! The case itself: it falls with weight, rattles, its latch springs open, and it bursts into its pieces,
//! which fly and come to rest. `screens/case/crate.ts`.

use std::f32::consts::PI;

use ig_render::plaza::{Crate, Files};
use ig_render::{Mat4, joined, placed};

use crate::world::space::{Chance, Spring, V3, add, long, sized, smooth, times, turned};

/// The tongue of the latch, sprung open.
const OPEN: f32 = 2.5;

/// A piece on its own.
#[derive(Clone, Copy, Debug)]
struct Loose {
    at: V3,
    turn: V3,
    scale: V3,
    vel: V3,
    spin: V3,
    drag: f32,
    /// Half its height when it lies down.
    half: f32,
    rests: bool,
}

#[derive(Debug)]
pub struct Case {
    kind: u8,
    at: V3,
    yaw: f32,
    size: f32,
    squash: Spring,
    tilt: Spring,
    latch: Spring,
    /// Over the ground, and how fast it goes up; None: it stands.
    y: f32,
    falls: Option<f32>,
    /// 1: all there, 0: gone.
    fade: f32,
    fading: bool,
    pieces: Vec<Loose>,
}

impl Case {
    pub fn new(kind: u8, at: V3, yaw: f32, size: f32) -> Case {
        Case {
            kind,
            at,
            yaw,
            size,
            squash: Spring::new(1.0, 4.6, 0.34),
            tilt: Spring::new(0.0, 7.0, 0.2),
            latch: Spring::new(0.0, 5.5, 0.3),
            y: 0.0,
            falls: None,
            fade: 1.0,
            fading: false,
            pieces: Vec::new(),
        }
    }

    pub fn centre(&self, files: &Files) -> V3 {
        [self.at[0], self.at[1] + self.y + files.case()[1] * 0.55 * self.size, self.at[2]]
    }

    /// Falls in from so far above.
    pub fn falls(&mut self, high: f32) {
        (self.y, self.falls) = (high, Some(0.0));
    }

    /// Something inside wants out.
    pub fn rattle(&mut self, power: f32, chance: &mut Chance) {
        self.tilt.v += chance.side() * 2.6 * power;
        self.squash.v += 1.7 * power;
        self.latch.v += 9.0 * power;
    }

    /// A moment before it bursts.
    pub fn unlatch(&mut self, calm: bool) {
        if calm {
            return self.latch.snap(OPEN);
        }
        self.latch.to = OPEN;
        self.latch.v += 30.0;
    }

    pub fn broken(&self) -> bool {
        !self.pieces.is_empty()
    }

    /// Everything flies, and most of it along `way`.
    pub fn burst(&mut self, way: V3, power: f32, calm: bool, files: &Files, chance: &mut Chance) {
        if self.broken() {
            return;
        }
        let mid = self.centre(files);
        let whole = self.whole(files);
        let (sin, cos) = self.yaw.sin_cos();
        self.pieces.extend(whole.iter().zip(files.pieces()).map(|(m, piece)| {
            let (at, turn, scale) = parts(m);
            let mut out = add(at, mid, -1.0);
            out[1] += 0.12;
            let fast = chance.between(1.6, 4.2) * power / long(out).max(1e-3);
            let mut vel = add(times(out, fast), way, chance.between(1.2, 3.0) * power);
            vel[1] += chance.between(1.8, 4.2) * power;
            if vel[2] > 0.0 {
                vel[2] *= 0.25;
            }
            let mut spin = [16.0, 12.0, 16.0].map(|v| (chance.next() - 0.5) * v);
            // The badge goes off like a coin, before everything else: up, to the side and out of the way of
            // the boards, where the air holds it.
            let coin = piece.name == "badge" && !calm;
            if coin {
                let along = way[0] * cos - way[2] * sin;
                let side = if along.abs() > 0.3 { along.signum() } else { chance.side() };
                vel = [side * 4.0 * cos + 3.0 * sin, 12.0, 3.0 * cos - side * 4.0 * sin].map(|v| v * power);
                spin = [-13.0, side * 2.0, 0.0];
            }
            let half = if piece.name == "corner" || piece.name == "badge" { 0.07 } else { 0.04 };
            Loose { at, turn, scale, vel, spin, drag: if coin { 5.0 } else { 0.0 }, half, rests: false }
        }));
    }

    /// The rubble shrinks away.
    pub fn clear(&mut self) {
        self.fading = true;
    }

    pub fn gone(&self) -> bool {
        self.fading && self.fade <= 0.0
    }

    /// True: it has landed just now.
    pub fn step(&mut self, dt: f32) -> bool {
        if dt <= 0.0 {
            return false;
        }
        let mut lands = false;
        if let Some(fast) = &mut self.falls {
            *fast -= 20.0 * dt;
            self.y += *fast * dt;
            if self.y <= 0.0 {
                (self.y, self.falls, lands) = (0.0, None, true);
                self.squash.v -= 6.0;
                self.tilt.v += 1.1;
            }
        }
        if self.fading {
            self.fade = (self.fade - dt * 3.2).max(0.0);
        }
        if !self.broken() {
            for spring in [&mut self.squash, &mut self.tilt, &mut self.latch] {
                spring.step(dt);
            }
            return lands;
        }
        for p in self.pieces.iter_mut().filter(|p| !p.rests) {
            p.vel[1] -= 12.0 * dt;
            p.vel = times(p.vel, (-p.drag * dt).exp());
            p.at = add(p.at, p.vel, dt);
            p.turn = add(p.turn, p.spin, dt);
            let floor = self.at[1] + p.half;
            if p.at[1] >= floor || p.vel[1] >= 0.0 {
                continue;
            }
            p.at[1] = floor;
            if p.vel[1] > -1.1 {
                p.rests = true;
            } else {
                p.vel = [p.vel[0] * 0.6, p.vel[1] * -0.34, p.vel[2] * 0.6];
                p.spin = times(p.spin, 0.45);
            }
        }
        lands
    }

    /// Where each piece of one that is whole is.
    fn whole(&self, files: &Files) -> Vec<Mat4> {
        let [wide, high, deep] = files.case();
        let root = turned([self.at[0], self.at[1] + self.y, self.at[2]], self.yaw, self.size);
        let squash = self.squash.x.clamp(0.6, 1.4);
        let f = if self.fading { smooth(self.fade) } else { 1.0 };
        let (w, a) = (f / squash.sqrt(), self.tilt.x * 0.1);
        let tilt = placed([0.0, a.sin().abs() * wide * 0.5, 0.0], [0.0, 0.0, a], 1.0);
        let shell = joined(&joined(&root, &tilt), &sized([0.0; 3], [w, squash * f, w]));
        let lid = joined(&shell, &sized([0.0, high, -deep / 2.0], [1.0; 3]));
        let tongue = -self.latch.x.clamp(0.0, 2.9);
        let place = |p: &ig_render::plaza::Piece| {
            let turn = if p.name == "tongue" { tongue } else { 0.0 };
            joined(if p.lid { &lid } else { &shell }, &placed(p.at, [turn, 0.0, 0.0], 1.0))
        };
        files.pieces().iter().map(place).collect()
    }

    pub fn draw(&self, out: &mut Vec<Crate>, files: &Files) {
        let pieces = if self.broken() {
            let loose = |p: &Loose| joined(&placed(p.at, p.turn, 1.0), &sized([0.0; 3], times(p.scale, self.fade)));
            self.pieces.iter().map(loose).collect()
        } else {
            self.whole(files)
        };
        out.push(Crate { kind: self.kind, pieces });
    }
}

/// Where something is, its turn around x, y and z as [`placed`] takes it, and its size along each of them.
fn parts(m: &Mat4) -> (V3, V3, V3) {
    let column = |i: usize| [m[i][0], m[i][1], m[i][2]];
    let size = [0, 1, 2].map(|i| long(column(i)).max(1e-6));
    let of = |c: usize, r: usize| m[c][r] / size[c];
    let y = of(2, 0).clamp(-1.0, 1.0).asin();
    let turn = if of(2, 0).abs() < 0.999_999 {
        [(-of(2, 1)).atan2(of(2, 2)), y, (-of(1, 0)).atan2(of(0, 0))]
    } else {
        [of(1, 2).atan2(of(1, 1)), y, 0.0]
    };
    (column(3), turn.map(|a| if a <= -PI { a + 2.0 * PI } else { a }), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_comes_apart_and_together_again() {
        let m = joined(&placed([1.0, 2.0, 3.0], [0.4, -1.1, 2.0], 1.0), &sized([0.0; 3], [0.5, 2.0, 1.5]));
        let (at, turn, size) = parts(&m);
        let again = joined(&placed(at, turn, 1.0), &sized([0.0; 3], size));
        for (a, b) in m.iter().flatten().zip(again.iter().flatten()) {
            assert!((a - b).abs() < 1e-4, "{m:?} {again:?}");
        }
    }
}
