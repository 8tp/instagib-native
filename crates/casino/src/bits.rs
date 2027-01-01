//! Things that fly about on a machine: popcorn, sparks, soil. A fixed pool in the machine's own
//! units, drawn by the machine where it belongs in the picture.

use aim_ui::prelude::*;

use crate::pen::{Pen, Put, hex};
use crate::spring::clamp01;

const MOST: usize = 420;

#[derive(Clone, Copy, Debug)]
struct Bit {
    on: bool,
    art: Option<&'static str>,
    color: u32,
    at: Vec2,
    v: Vec2,
    g: f32,
    drag: f32,
    rot: f32,
    spin: f32,
    s: f32,
    grow: f32,
    age: f32,
    life: f32,
    floor: f32,
    glow: f32,
}

/// Pairs are the least and the most.
#[derive(Clone, Copy, Debug)]
pub struct Burst {
    pub n: f32,
    pub x: f32,
    pub y: f32,
    pub spread: f32,
    pub speed: (f32, f32),
    /// A quarter turn back is up.
    pub angle: f32,
    pub cone: f32,
    /// One of these pictures, or squares in one of these colours.
    pub art: &'static [&'static str],
    pub colors: &'static [u32],
    pub size: (f32, f32),
    /// Each second: towards you.
    pub grow: f32,
    pub life: (f32, f32),
    pub g: f32,
    pub drag: f32,
    /// Where it bounces.
    pub floor: f32,
    pub delay: f32,
    pub glow: f32,
}

pub const UP: f32 = -std::f32::consts::FRAC_PI_2;

impl Default for Burst {
    fn default() -> Burst {
        Burst {
            n: 0.0,
            x: 0.0,
            y: 0.0,
            spread: 0.0,
            speed: (0.0, 0.0),
            angle: 0.0,
            cone: std::f32::consts::PI,
            art: &[],
            colors: &[0xFFFFFF],
            size: (1.0, 1.0),
            grow: 0.0,
            life: (1.0, 1.0),
            g: 0.0,
            drag: 0.0,
            floor: 1e9,
            delay: 0.0,
            glow: 0.0,
        }
    }
}

pub struct Bits {
    pool: Vec<Bit>,
    /// Its own dice: what flies never touches the dice of the game.
    dice: u64,
    /// How many of the wanted fly: all, a third, none.
    pub amount: f32,
}

impl Default for Bits {
    fn default() -> Bits {
        Bits { pool: Vec::new(), dice: 1_234_567, amount: 1.0 }
    }
}

impl Bits {
    pub fn rnd(&mut self, a: f32, b: f32) -> f32 {
        self.dice = self.dice * 48271 % 2_147_483_647;
        let k = (self.dice - 1) as f64 / 2_147_483_646.0;
        (f64::from(a) + k * f64::from(b - a)) as f32
    }

    fn one_of<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        if all.is_empty() {
            return None;
        }
        let i = self.rnd(0.0, all.len() as f32) as usize;
        Some(all[i.min(all.len() - 1)])
    }

    pub fn burst(&mut self, b: Burst) {
        for _ in 0..(b.n * self.amount).round() as usize {
            let free = self.pool.iter().position(|p| !p.on);
            if free.is_none() && self.pool.len() >= MOST {
                return;
            }
            // In the order of the web game, so the same dice throw the same.
            let a = b.angle + self.rnd(-1.0, 1.0) * b.cone;
            let v = self.rnd(b.speed.0, b.speed.1);
            let art = self.one_of(b.art);
            let color = self.one_of(b.colors).unwrap_or(0xFFFFFF);
            let x = b.x + self.rnd(-1.0, 1.0) * b.spread;
            let y = b.y + self.rnd(-1.0, 1.0) * b.spread * 0.5;
            let new = Bit {
                on: true,
                art,
                color,
                at: vec2(x, y),
                v: vec2(a.cos() * v, a.sin() * v),
                g: b.g,
                drag: b.drag,
                rot: self.rnd(0.0, 6.3),
                spin: self.rnd(-9.0, 9.0),
                s: self.rnd(b.size.0, b.size.1),
                grow: if b.grow > 0.0 { self.rnd(0.0, b.grow) } else { 0.0 },
                age: -self.rnd(0.0, b.delay),
                life: self.rnd(b.life.0, b.life.1),
                floor: b.floor,
                glow: b.glow,
            };
            match free {
                Some(i) => self.pool[i] = new,
                None => self.pool.push(new),
            }
        }
    }

    pub fn step(&mut self, dt: f32) {
        for p in self.pool.iter_mut().filter(|p| p.on) {
            p.age += dt;
            if p.age < 0.0 {
                continue;
            }
            if p.age > p.life || p.at.y > 1000.0 {
                p.on = false;
                continue;
            }
            let k = (-p.drag * dt).exp();
            p.v = vec2(p.v.x * k, p.v.y * k + p.g * dt);
            p.at += p.v * dt;
            p.rot += p.spin * dt;
            p.s *= 1.0 + p.grow * dt;
            if p.at.y > p.floor && p.v.y > 0.0 {
                p.at.y = p.floor;
                p.v = vec2(p.v.x * 0.6, p.v.y * -0.34);
                p.spin *= 0.5;
                if p.v.y > -40.0 {
                    (p.v, p.g, p.spin) = (Vec2::ZERO, 0.0, 0.0);
                }
            }
        }
    }

    pub fn draw(&self, g: &mut Painter) {
        for p in self.pool.iter().filter(|p| p.on && p.age >= 0.0) {
            let a = clamp01((p.life - p.age) / (p.life * 0.5).min(0.3));
            if let Some(art) = p.art {
                g.put_as(art, p.at.x, p.at.y, Put { s: p.s, rot: p.rot, a, ..Put::default() });
                continue;
            }
            let (mut rot, mut long) = (p.rot, p.s);
            if p.glow > 0.0 {
                g.shine(p.color, p.at.x, p.at.y, p.s * p.glow, a * 0.8);
                rot = p.v.y.atan2(p.v.x);
                long *= (1.0 + p.v.x.hypot(p.v.y) / 260.0).min(4.0);
            }
            g.at(p.at.x, p.at.y, rot, (1.0, 1.0), |g| {
                g.fill(rect(-long / 2.0, -p.s / 2.0, long, p.s), hex(p.color).alpha(a));
            });
        }
    }
}
