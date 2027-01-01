//! Fireworks over a machine, for the one time somebody takes the jackpot.

use aim_ui::prelude::*;

use crate::bits::{Bits, Burst};
use crate::pen::{Pen, rgba};

const COLORS: [[u32; 2]; 5] =
    [[0xFFC71F, 0xFFF1C4], [0xFF5A34, 0xFFB08A], [0x4FD0C4, 0xD7FFF6], [0xC58BFF, 0xF3E2FF], [0xFF8FC0, 0xFFE1EE]];

struct Rocket {
    from: Vec2,
    to: Vec2,
    t: f32,
    colors: &'static [u32; 2],
}

#[derive(Default)]
pub struct Fireworks {
    up: Vec<Rocket>,
    flashes: Vec<(Vec2, u32, f32)>,
    n: usize,
}

impl Fireworks {
    pub fn fire(&mut self, x: f32, y: f32, bits: &mut Bits) {
        let from = vec2(x + bits.rnd(-60.0, 60.0), 640.0);
        self.up.push(Rocket { from, to: vec2(x, y), t: 0.0, colors: &COLORS[self.n % COLORS.len()] });
        self.n += 1;
    }

    /// How many of them burst.
    pub fn step(&mut self, dt: f32, bits: &mut Bits) -> usize {
        let before = self.up.len();
        for r in &mut self.up {
            r.t += dt / 0.5;
            if r.t < 1.0 {
                continue;
            }
            self.flashes.push((r.to, r.colors[0], 0.0));
            for (n, v) in [(34.0, 330.0), (20.0, 190.0)] {
                bits.burst(Burst {
                    n,
                    x: r.to.x,
                    y: r.to.y,
                    speed: (v * 0.86, v),
                    colors: r.colors,
                    size: (3.0, 5.5),
                    life: (0.8, 1.35),
                    g: 150.0,
                    drag: 1.7,
                    glow: 5.0,
                    ..Burst::default()
                });
            }
        }
        self.up.retain(|r| r.t < 1.0);
        for f in &mut self.flashes {
            f.2 += dt;
        }
        self.flashes.retain(|f| f.2 < 0.4);
        before - self.up.len()
    }

    pub fn draw(&self, g: &mut Painter) {
        for (at, color, t) in &self.flashes {
            g.shine(*color, at.x, at.y, 260.0, 0.6 * (1.0 - t / 0.4));
        }
        for r in &self.up {
            let k = 1.0 - (1.0 - r.t) * (1.0 - r.t);
            let at = |q: f32| r.from + (r.to - r.from) * q;
            let (head, tail) = (at(k), at((k - 0.12).max(0.0)));
            let way = head - tail;
            g.at(tail.x, tail.y, way.y.atan2(way.x), (1.0, 1.0), |g| {
                g.slab(rect(-1.5, -1.5, way.x.hypot(way.y) + 3.0, 3.0), 1.5, rgba(0xFFE2AA, 0.8));
            });
            g.shine(0xFFD48A, head.x, head.y, 18.0, 1.0);
        }
    }
}
