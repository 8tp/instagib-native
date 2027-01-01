//! The popcorn cart: kettles over two heaps of corn, a tub under each reel. While the reels run it
//! pops; what wins flies out of the tubs.

use std::f32::consts::PI;

use aim_ui::prelude::*;

use super::layout::{CASES, CELL, HEAP, SHELF, cell_x, mid};
use super::{Colors, Front, Trio};
use crate::bits::{Burst, UP};
use crate::pen::{Pen, Put, rgba};
use crate::roll::{Cell, Tier};
use crate::scene::Base;
use crate::spring::{Spring, clamp01};

const CORN: [&str; 3] = ["crumb-0", "crumb-1", "crumb-2"];
const TUB: f32 = SHELF - 40.0;

const COLORS: Colors = Colors {
    ink: 0x241630,
    red: 0xD5331D,
    rim: 0xFFF3D6,
    dim: 0x3A0F1C,
    glow: 0xFFD696,
    back: 0x2C0F1C,
    rays: [0x6D1524, 0xA3271F, 0xFFB45C],
    big: "POP POP POP",
    pot: "THE WHOLE POT",
};

#[derive(Clone, Copy)]
struct Hop {
    x: f32,
    y: f32,
    up: f32,
    v: f32,
    rot: f32,
    spin: f32,
}

pub struct Popcorn {
    /// How high each stands, and how it leans.
    tubs: [(Spring, Spring); 3],
    swing: [Spring; 2],
    hops: [[Hop; 9]; 2],
    /// How much it pops, 0 to 1.
    hot: f32,
    next: f32,
}

impl Default for Popcorn {
    fn default() -> Popcorn {
        let hop = |side: usize, i: usize| {
            let (c, k) = (CASES[side], (i as f32 + 0.5) / 9.0);
            Hop {
                x: c.x + 14.0 + k * (c.w - 28.0),
                y: HEAP + 16.0 - (k * PI).sin() * 22.0,
                up: 0.0,
                v: 0.0,
                rot: i as f32 * 1.7 + side as f32,
                spin: 0.0,
            }
        };
        Popcorn {
            tubs: [(Spring::new(0.0, 5.0, 0.3), Spring::new(0.0, 3.4, 0.4)); 3],
            swing: [Spring::new(0.0, 1.7, 0.16); 2],
            hops: std::array::from_fn(|side| std::array::from_fn(|i| hop(side, i))),
            hot: 0.0,
            next: 0.0,
        }
    }
}

/// Which way: every second one the other.
fn way(i: usize, by: f32) -> f32 {
    if i % 2 == 1 { by } else { -by }
}

fn over_tub(i: usize) -> f32 {
    cell_x(i) + CELL.x / 2.0
}

fn corn(base: &mut Base<Trio>, n: f32, x: f32, y: f32, speed: (f32, f32), cone: f32) {
    base.bits.burst(Burst {
        n,
        x,
        y,
        spread: 26.0,
        speed,
        angle: UP,
        cone,
        art: &CORN,
        size: (0.45, 0.95),
        life: (0.7, 1.3),
        g: 1150.0,
        drag: 0.3,
        ..Burst::default()
    });
}

impl Front for Popcorn {
    fn colors(&self) -> &'static Colors {
        &COLORS
    }

    fn starts(&mut self, _base: &mut Base<Trio>) {
        self.hot = 1.0;
        for (i, s) in self.swing.iter_mut().enumerate() {
            s.kick(way(i + 1, 1.2));
        }
        for (i, t) in self.tubs.iter_mut().enumerate() {
            t.0.kick(-60.0 - i as f32 * 10.0);
        }
    }

    fn stops(&mut self, base: &mut Base<Trio>, reel: usize) {
        self.tubs[reel].0.kick(-190.0);
        self.tubs[reel].1.kick(way(reel, 1.1));
        corn(base, 4.0, over_tub(reel), TUB - 30.0, (120.0, 330.0), 0.7);
    }

    fn stand(&mut self, base: &mut Base<Trio>, tier: Tier) {
        self.hot = match tier {
            Tier::Big => 1.0,
            Tier::Good => 0.7,
            Tier::Small => 0.4,
            _ => 0.0,
        };
        if tier == Tier::None {
            for (i, t) in self.tubs.iter_mut().enumerate() {
                t.1.kick(way(i, 0.7));
            }
        }
        if tier == Tier::Big {
            for (i, s) in self.swing.iter_mut().enumerate() {
                s.kick(way(i + 1, 3.0));
            }
            base.later(3.4, |m| m.with(|f, _| f.rest()));
        }
    }

    fn rest(&mut self) {
        self.hot = 0.25;
    }

    fn pays(&mut self, base: &mut Base<Trio>, cells: &[Cell], i: usize, tier: Tier) {
        let (n, kick) = match tier {
            Tier::Small => (5.0, -240.0),
            Tier::Good => (10.0, -380.0),
            _ => (16.0, -380.0),
        };
        for c in cells {
            let at = mid(*c);
            corn(base, n, at.x, at.y + 20.0, (160.0, 520.0), 1.1);
        }
        if let Some((reel, _)) = cells.first() {
            self.tubs[*reel].0.kick(kick);
            self.tubs[*reel].1.kick(way(i, 2.0));
        }
    }

    fn counting(&mut self, base: &mut Base<Trio>, i: usize) {
        self.hot = 0.4 + i as f32 * 0.3;
        self.tubs[i].0.kick(-420.0);
        corn(base, 8.0 + i as f32 * 5.0, over_tub(i), TUB - 30.0, (250.0, 620.0), 0.6);
    }

    fn party(&mut self, base: &mut Base<Trio>, k: f32, at: Option<Vec2>) {
        if let Some(at) = at {
            return corn(base, k * 80.0, at.x, at.y, (180.0, 620.0), 1.4);
        }
        let little = k < 0.1;
        for (i, t) in self.tubs.iter_mut().enumerate() {
            t.0.kick(if little { -170.0 } else { -460.0 });
            base.bits.burst(Burst {
                n: if little { 1.0 } else { 34.0 * k },
                x: over_tub(i),
                y: TUB - 30.0,
                spread: 24.0,
                speed: (460.0, 1080.0),
                angle: UP + (i as f32 - 1.0) * 0.22,
                cone: 0.36,
                art: &CORN,
                size: (0.6, 1.25),
                grow: 0.8,
                life: (1.3, 2.2),
                g: 1250.0,
                drag: 0.35,
                delay: if little { 0.0 } else { 0.7 },
                ..Burst::default()
            });
        }
    }

    fn moved(&mut self, base: &mut Base<Trio>, dt: f32) {
        for (y, rot) in &mut self.tubs {
            y.step(dt);
            rot.step(dt);
            if y.x > 0.0 {
                (y.x, y.v) = (0.0, y.v * -0.3);
            }
        }
        for s in &mut self.swing {
            s.step(dt);
        }
        if base.bits.amount > 0.0 && self.hot > 0.02 {
            self.next -= dt;
            if self.next <= 0.0 {
                self.next = 0.035 / self.hot;
                let side = base.bits.rnd(0.0, 2.0) as usize;
                let h = &mut self.hops[side.min(1)][(base.bits.rnd(0.0, 9.0) as usize).min(8)];
                if h.up == 0.0 {
                    h.v = base.bits.rnd(230.0, 520.0) * (0.6 + self.hot * 0.4);
                    h.spin = base.bits.rnd(-9.0, 9.0);
                }
            }
        }
        for h in self.hops.iter_mut().flatten().filter(|h| h.up != 0.0 || h.v != 0.0) {
            h.v -= 1250.0 * dt;
            h.up += h.v * dt;
            h.rot += h.spin * dt;
            if h.up <= 0.0 {
                (h.up, h.v) = (0.0, 0.0);
            }
        }
    }

    fn draw(&self, base: &Base<Trio>, g: &mut Painter) {
        let dark = Put { dark: base.shade * 0.82, shade: base.shade_color, ..Put::default() };
        for (i, c) in CASES.into_iter().enumerate() {
            g.clipped(c.inset(1.0), Corners::SQUARE, |g| {
                let warm = if base.calm() { 0.5 } else { 0.42 + self.hot * 0.2 };
                g.glow(0xFFB45C, c.x + c.w / 2.0, c.y + 100.0, 190.0, warm);
                for (k, h) in self.hops[i].iter().enumerate() {
                    g.put_as(CORN[k % 3], h.x, h.y - h.up, Put { s: 0.95, rot: h.rot, ..dark });
                }
                let shakes = if base.calm() { 0.0 } else { (base.t * 31.0 + i as f32).sin() * 0.012 * self.hot };
                let a = self.swing[i].x * 0.16 + shakes;
                g.at(c.x + c.w / 2.0, c.y + 26.0, a, (1.0, 1.0), |g| {
                    g.put_as("pop-kettle", 0.0, 52.0, Put { s: 0.92, ..dark });
                });
                // The pane.
                for (x, w) in [(18.0, 34.0), (66.0, 12.0)] {
                    let light = [(x + 60.0, 0.0), (x + w + 60.0, 0.0), (x + w - 60.0, c.h), (x - 60.0, c.h)];
                    let light = Path::polygon(light.map(|(x, y)| vec2(x, y)));
                    g.path(&light, vec2(c.x, c.y), Ink::Fill, rgba(0xFFF4DC, 0.1));
                }
            });
        }
        for (i, (y, rot)) in self.tubs.iter().enumerate() {
            let x = over_tub(i);
            let up = clamp01(-y.x / 60.0);
            g.oval(x, SHELF - 1.0, (28.0 - up * 8.0, 5.0), 0.0, rgba(0x1B0C16, 0.42 - up * 0.2));
            g.put_as("popcorn", x, TUB + y.x * 0.5, Put { s: 0.66, rot: rot.x * 0.12, ..dark });
        }
    }
}
