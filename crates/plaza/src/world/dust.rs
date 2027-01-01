//! What flies when a case comes down or bursts: dust as small balls that swell and shrink, and sparks.
//! `juice/stage/puffs.ts` and `throwSparks` of `hub/battle-burst.ts`.

use std::f32::consts::TAU;

use ig_render::plaza::{Files, Small};
use ig_render::{Mat4, placed};

use super::space::{Chance, V3, light_of, long, mixed, times, unit};

const PUFFS: usize = 48;
const SPARKS: usize = 240;
const DUST: u32 = 0xc9_b3ba;
const GRAVITY: f32 = 7.0;
const DRAG: f32 = 1.4;

#[derive(Clone, Copy, Debug)]
struct Puff {
    at: V3,
    vel: V3,
    t: f32,
    lasts: f32,
    size: f32,
    turn: f32,
}

#[derive(Clone, Copy, Debug)]
struct Spark {
    at: V3,
    vel: V3,
    t: f32,
    lasts: f32,
    long: f32,
    floor: f32,
    color: V3,
}

#[derive(Debug)]
pub struct Dust {
    puff: u8,
    dart: u8,
    puffs: Vec<Puff>,
    next: usize,
    sparks: Vec<Spark>,
    chance: Chance,
    /// So many of them.
    part: f32,
}

impl Dust {
    pub fn new(files: &Files, fine: bool) -> Dust {
        let shape = |name| files.small(name).unwrap_or(0);
        Dust {
            puff: shape("puff"),
            dart: shape("dart"),
            puffs: Vec::with_capacity(PUFFS),
            next: 0,
            sparks: Vec::new(),
            chance: Chance::default(),
            part: if fine { 1.0 } else { 0.5 },
        }
    }

    /// A ring of them along the ground, so many metres across.
    pub fn ring(&mut self, at: V3, n: u32, wide: f32, power: f32) {
        for i in 0..n {
            let r = &mut self.chance;
            let (sin, cos) = (i as f32 / n as f32 * TAU + r.next() * 0.5).sin_cos();
            let fast = r.between(0.9, 1.8) * power * 1.5;
            let one = Puff {
                at: [at[0] + cos * wide * 0.5, at[1] + 0.04, at[2] + sin * wide * 0.5],
                vel: [cos * fast, 0.35 + r.next() * 0.7 * power, sin * fast],
                size: r.between(0.035, 0.08) * (0.6 + 0.4 * power),
                t: 0.0,
                lasts: r.between(0.45, 0.75),
                turn: r.next() * 6.0,
            };
            if self.puffs.len() < PUFFS {
                self.puffs.push(one);
            } else {
                self.puffs[self.next] = one;
                self.next = (self.next + 1) % PUFFS;
            }
        }
    }

    /// Upwards and all round; more of them and faster for the rare ones. `more`: of somebody else's less.
    pub fn sparks(&mut self, at: V3, floor: f32, color: u32, rank: u8, more: f32) {
        let rank = f32::from(rank);
        let n = ((9.0 + rank * 8.0) * more * self.part).round().max(3.0) as usize;
        let color = light_of(color);
        let pale = mixed(color, [1.0; 3], 0.6);
        for i in 0..n.min(SPARKS.saturating_sub(self.sparks.len())) {
            let r = &mut self.chance;
            let (sin, cos) = (r.next() * TAU).sin_cos();
            let off = r.next().sqrt() * 0.85;
            let fast = r.between(2.6, 6.6) * (1.0 + rank * 0.06);
            let vel = [cos * off, (1.0 - off * off).max(0.0).sqrt(), sin * off].map(|v| v * fast);
            let long = 0.32 * r.between(0.6, 1.4);
            let lasts = 0.5 + r.next() * (0.4 + rank * 0.08);
            let color = times(if i % 3 == 2 { pale } else { color }, 1.3);
            self.sparks.push(Spark { at, vel, t: 0.0, lasts, long, floor, color });
        }
    }

    pub fn step(&mut self, out: &mut Vec<Small>, dt: f32) {
        let slower = (-4.5 * dt).exp();
        self.puffs.retain_mut(|p| {
            p.t += dt;
            p.vel = times(p.vel, slower);
            p.at = std::array::from_fn(|i| p.at[i] + p.vel[i] * dt);
            p.t < p.lasts
        });
        if self.puffs.len() < PUFFS {
            self.next = 0;
        }
        for p in &self.puffs {
            let k = p.t / p.lasts;
            let size = p.size * (k * 6.0).min(1.0) * (1.0 - k * k) * 1.6;
            let at = placed(p.at, [p.turn + k, p.turn, 0.0], size);
            out.push(Small { shape: self.puff, at, color: light_of(DUST), light: false });
        }
        self.sparks.retain_mut(|s| {
            s.t += dt;
            s.t < s.lasts
        });
        out.extend(self.sparks.iter().map(|s| Small { shape: self.dart, at: s.now(), color: s.color, light: false }));
    }
}

impl Spark {
    /// Where it is, with its length along its way: solved, and not added up.
    fn now(&self) -> Mat4 {
        let (t, pull) = (self.t, GRAVITY / DRAG);
        let e = (-DRAG * t).exp();
        let went = (1.0 - e) / DRAG;
        let left = ((1.0 - t / self.lasts) / 0.35).min(1.0);
        let size = left * left * (3.0 - 2.0 * left);
        let mut at = [
            self.at[0] + self.vel[0] * went,
            self.at[1] + (self.vel[1] + pull) * went - pull * t,
            self.at[2] + self.vel[2] * went,
        ];
        if at[1] < self.floor {
            at[1] = self.floor + 0.03 * size;
        }
        pointed(
            at,
            [self.vel[0] * e, (self.vel[1] + pull) * e - pull, self.vel[2] * e],
            [0.06 * size, self.long * size],
        )
    }
}

/// So thick and so long, with its length along `way`.
fn pointed(at: V3, way: V3, [thick, far]: [f32; 2]) -> Mat4 {
    let z = if long(way) > 1e-6 { unit(way) } else { [0.0, 0.0, 1.0] };
    let x = unit(super::space::cross(if z[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] }, z));
    let y = super::space::cross(z, x);
    let column = |v: V3, k: f32| [v[0] * k, v[1] * k, v[2] * k, 0.0];
    [column(x, thick), column(y, thick), column(z, far), [at[0], at[1], at[2], 1.0]]
}
