//! The transformer: a needle, a tube, two insulators. The reels run and it hums; a win jumps from the
//! insulators into what pays.

use std::f32::consts::PI;

use aim_ui::prelude::*;

use super::layout::{BALLS, CELL, DIAL, GLASS, SHELF, SIGN, TUBE, cell_x, mid, seen};
use super::{Colors, Front, Trio};
use crate::bits::{Burst, UP};
use crate::pen::{Pen, hex, light, rgba};
use crate::roll::{Cell, Tier};
use crate::scene::Base;
use crate::spring::{Spring, clamp01, lerp, soon};

const COOL: [u32; 3] = [0xE9FBFF, 0x8FE4FF, 0x5FB4FF];
const KNOBS: [Vec2; 2] = [seen(BALLS[0].x, BALLS[0].y, -20.0), seen(BALLS[1].x, BALLS[1].y, -20.0)];
// Nothing jumps across a word: into the ends of the sign, and past the letter board.
const ENDS: [Vec2; 2] = [seen(SIGN.x, SIGN.y + 22.0, 70.0), seen(SIGN.x + SIGN.w, SIGN.y + 22.0, 70.0)];
const CORNERS: [Vec2; 2] = [vec2(GLASS.x - 14.0, GLASS.y - 12.0), vec2(GLASS.x + GLASS.w + 14.0, GLASS.y - 12.0)];
const HUB: Vec2 = seen(DIAL.0.x, DIAL.0.y, 18.0);

const COLORS: Colors = Colors {
    ink: 0x1D2358,
    red: 0x2F49D8,
    rim: 0xC9F3FF,
    dim: 0x0E1136,
    glow: 0x9FDCFF,
    back: 0x14183F,
    rays: [0x232A86, 0x3A48C8, 0x7FD4FF],
    big: "FULL POWER",
    pot: "OFF THE DIAL",
};

#[derive(Clone, Copy, Default)]
struct Lamp {
    on: f32,
    to: f32,
}

struct Zap {
    side: usize,
    /// None: into the sign.
    to: Option<Vec2>,
    t: f32,
    life: f32,
}

pub struct Overcharge {
    needle: Spring,
    lamps: [Lamp; 3],
    /// In the tube.
    power: f32,
    power_to: f32,
    /// Between the insulators.
    arc: f32,
    arc_to: f32,
    idle: f32,
    zaps: Vec<Zap>,
    seed: u64,
    reseed: f32,
    runs: bool,
}

/// Light falls on the baked picture of the machine, or on what the machine itself draws there.
#[derive(Clone, Copy, PartialEq, Eq)]
enum On {
    Picture,
    Reels,
}

impl Default for Overcharge {
    fn default() -> Overcharge {
        Overcharge {
            needle: Spring::new(0.03, 2.3, 0.36),
            lamps: [Lamp::default(); 3],
            power: 0.12,
            power_to: 0.12,
            arc: 0.0,
            arc_to: 0.0,
            idle: 2.5,
            zaps: Vec::new(),
            seed: 1,
            reseed: 0.0,
            runs: false,
        }
    }
}

fn sparks(base: &mut Base<Trio>, n: f32, at: Vec2, cone: f32, top: f32) {
    base.bits.burst(Burst {
        n,
        x: at.x,
        y: at.y,
        spread: 12.0,
        speed: (90.0, top),
        angle: UP,
        cone,
        colors: &COOL,
        size: (2.2, 4.6),
        life: (0.25, 0.65),
        g: 420.0,
        drag: 1.6,
        glow: 4.0,
        ..Burst::default()
    });
}

fn over_lamp(i: usize) -> Vec2 {
    vec2(cell_x(i) + CELL.x / 2.0, SHELF - 24.0)
}

impl Overcharge {
    fn zap(&mut self, base: &Base<Trio>, side: usize, to: Option<Vec2>, life: f32) {
        if !base.calm() {
            self.zaps.push(Zap { side, to, t: 0.0, life });
        }
    }

    /// A jagged line of light. `n`: which of its shapes. `on`: what it falls on.
    fn bolt(&self, g: &mut Painter, a: Vec2, b: Vec2, k: f32, (n, rough): (u64, f32), on: On) {
        if k < 0.02 {
            return;
        }
        let mut r = (self.seed + n * 7919) % 2_147_483_647;
        let way = b - a;
        let len = way.length().max(1.0);
        let steps = (len / 30.0).round().max(4.0) as usize;
        let mut points = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let q = i as f32 / steps as f32;
            let off = if i == 0 || i == steps {
                0.0
            } else {
                r = r * 16807 % 2_147_483_647;
                let side = (r as f64 / 2_147_483_647.0 * 2.0 - 1.0) as f32;
                side * 17.0 * rough * (q * PI).sin().sqrt()
            };
            points.push(a + way * q + vec2(-way.y, way.x) * (off / len));
        }
        for (w, c, al) in [(15.0, 0x3A6CFF, 0.3), (7.0, 0x6FD0FF, 0.55), (2.6, 0xF2FDFF, 1.0)] {
            let a = k.min(1.0) * al;
            thread(g, &points, w, if on == On::Reels { light(hex(c), a) } else { hex(c).alpha(a).into() });
        }
    }
}

/// A line with round corners through these points, in a light that is the same all along.
fn thread(g: &mut Painter, points: &[Vec2], width: f32, fill: Fill) {
    for pair in points.windows(2) {
        let way = pair[1] - pair[0];
        g.at(pair[0].x, pair[0].y, way.y.atan2(way.x), (1.0, 1.0), |g| {
            g.fill(rect(0.0, -width / 2.0, way.length(), width), fill);
        });
    }
}

impl Front for Overcharge {
    fn colors(&self) -> &'static Colors {
        &COLORS
    }

    fn starts(&mut self, _base: &mut Base<Trio>) {
        self.runs = true;
        (self.arc_to, self.power_to, self.needle.to) = (0.35, 0.55, 0.34);
        for l in &mut self.lamps {
            l.to = 0.0;
        }
    }

    fn stops(&mut self, base: &mut Base<Trio>, reel: usize) {
        self.lamps[reel] = Lamp { on: 1.3, to: 0.5 };
        self.needle.kick(0.9);
        sparks(base, 8.0, over_lamp(reel), 0.9, 330.0);
    }

    fn stand(&mut self, base: &mut Base<Trio>, tier: Tier) {
        self.runs = false;
        (self.needle.to, self.arc_to, self.power_to) = match tier {
            Tier::None => (0.03, 0.0, 0.12),
            Tier::Back => (0.24, 0.0, 0.12),
            Tier::Small => (0.46, 0.5, 0.6),
            Tier::Good => (0.7, 0.8, 0.8),
            Tier::Big => (0.985, 1.0, 1.0),
        };
        if tier != Tier::Back {
            let to = if tier == Tier::None { 0.0 } else { 1.0 };
            for l in &mut self.lamps {
                l.to = to;
            }
        }
        if matches!(tier, Tier::Small | Tier::Good) {
            base.later(1.6, |m| m.with(|f, _| f.rest()));
        }
    }

    fn rest(&mut self) {
        (self.arc_to, self.power_to, self.needle.to) = (0.0, 0.3, 0.12);
    }

    fn pays(&mut self, base: &mut Base<Trio>, cells: &[Cell], i: usize, tier: Tier) {
        let small = tier == Tier::Small;
        for c in cells {
            let to = mid(*c);
            let side = match c.0 {
                0 => 0,
                2 => 1,
                _ => i % 2,
            };
            self.zap(base, side, Some(to), if small { 0.26 } else { 0.42 });
            if tier == Tier::Big {
                self.zap(base, usize::from(c.0 == 0), Some(to), 0.42);
            }
            sparks(base, if small { 9.0 } else { 20.0 }, to, PI, 330.0);
        }
    }

    fn counting(&mut self, base: &mut Base<Trio>, i: usize) {
        let more = i as f32 * 0.3;
        (self.needle.to, self.power_to, self.arc_to) = (0.36 + more, 0.4 + more, 0.3 + more);
        self.lamps[i] = Lamp { on: 1.4, to: 1.0 };
        sparks(base, 12.0, over_lamp(i), 0.9, 330.0);
    }

    fn party(&mut self, base: &mut Base<Trio>, k: f32, at: Option<Vec2>) {
        if let Some(at) = at {
            self.zap(base, usize::from(at.x >= 720.0), Some(at - vec2(0.0, 60.0)), 0.2);
            return sparks(base, k * 90.0, at, PI, 330.0);
        }
        self.needle.kick(if k < 0.1 { 0.5 } else { 1.6 });
        if k < 0.1 {
            return;
        }
        for (i, at) in KNOBS.into_iter().enumerate() {
            sparks(base, 46.0 * k, at, PI, 620.0);
            let x = if i == 1 { 1050.0 } else { 390.0 };
            self.zap(base, i, Some(vec2(x, 480.0)), 0.4);
        }
        base.bits.burst(Burst {
            n: 70.0 * k,
            x: 720.0,
            y: 440.0,
            spread: 300.0,
            speed: (260.0, 900.0),
            angle: UP,
            cone: 1.2,
            colors: &[0xFFC71F, 0xFFF3CF, 0x8FE4FF],
            size: (3.0, 7.0),
            life: (0.8, 1.7),
            g: 900.0,
            drag: 0.6,
            glow: 3.0,
            ..Burst::default()
        });
    }

    fn moved(&mut self, base: &mut Base<Trio>, dt: f32) {
        // While they run the needle trembles; it says how much came only when they stand.
        if self.runs && !base.calm() {
            self.needle.v += (base.t * 47.0).sin() * 26.0 * dt;
        }
        self.needle.step(dt);
        if self.needle.x > 1.02 {
            (self.needle.x, self.needle.v) = (1.02, self.needle.v * -0.5);
        }
        if self.needle.x < 0.0 {
            (self.needle.x, self.needle.v) = (0.0, self.needle.v * -0.4);
        }
        self.power = lerp(self.power, self.power_to, soon(7.0, dt));
        self.arc = lerp(self.arc, self.arc_to, soon(9.0, dt));
        for l in &mut self.lamps {
            l.on = lerp(l.on, l.to, soon(5.0, dt));
        }
        for z in &mut self.zaps {
            z.t += dt;
        }
        self.zaps.retain(|z| z.t < z.life);
        // A bolt looks new about eighteen times a second, however fast the pictures come.
        self.reseed -= dt;
        if self.reseed <= 0.0 {
            self.reseed = 0.055;
            self.seed = self.seed * 48271 % 2_147_483_647;
        }
        if !self.runs && self.arc_to == 0.0 {
            self.idle -= dt;
            if self.idle <= 0.0 {
                self.idle = base.bits.rnd(2.4, 5.5);
                self.zap(base, 0, None, 0.24);
                self.zap(base, 1, None, 0.24);
            }
        }
    }

    fn draw(&self, _base: &Base<Trio>, g: &mut Painter) {
        self.draw_tube(g);
        self.draw_dial(g);
        for (i, l) in self.lamps.iter().enumerate() {
            let at = seen(cell_x(i) + CELL.x / 2.0, SHELF - 32.0, 26.0);
            g.put("amp-dome", at.x, at.y);
            g.shine(0x5FC4FF, at.x, at.y - 4.0, 62.0, l.on * 0.9);
            g.shine(0xF2FDFF, at.x, at.y - 4.0, 24.0, l.on);
        }
    }

    fn over(&self, base: &Base<Trio>, g: &mut Painter) {
        if !base.calm() {
            for s in 0..2 {
                self.bolt(g, KNOBS[s], ENDS[s], self.arc, (1 + s as u64, 1.2), On::Picture);
                if self.arc > 0.6 {
                    self.bolt(g, KNOBS[s], ENDS[s], self.arc * 0.7, (3 + s as u64, 1.8), On::Picture);
                }
            }
            for (i, z) in self.zaps.iter().enumerate() {
                let (k, n) = (1.0 - (z.t / z.life).powi(2), i as u64);
                let Some(to) = z.to else {
                    self.bolt(g, KNOBS[z.side], ENDS[z.side], k, (40 + n, 1.0), On::Picture);
                    continue;
                };
                self.bolt(g, KNOBS[z.side], CORNERS[z.side], k, (40 + n, 0.8), On::Picture);
                self.bolt(g, CORNERS[z.side], to, k, (60 + n, 1.0), On::Reels);
            }
        }
        let busy = if self.zaps.is_empty() { 0.0 } else { 0.3 };
        for at in KNOBS {
            g.glow(0x8FDCFF, at.x, at.y, 46.0, 0.18 + self.arc * 0.6 + busy);
        }
    }
}

impl Overcharge {
    fn draw_tube(&self, g: &mut Painter) {
        let Rect { x, y, w, h } = TUBE;
        let (left, top) = (x - w / 2.0, y - h / 2.0);
        g.clipped(rect(left, top + 2.0, w, h - 4.0), Corners::SQUARE, |g| {
            g.glow(0x4F7DFF, x, y, 170.0, self.power * 0.8);
            for i in 0..if self.power > 0.5 { 3 } else { 1 } {
                let k = self.power * if i > 0 { 0.7 } else { 1.0 };
                self.bolt(g, vec2(x, top + 26.0), vec2(x, top + h - 26.0), k, (20 + i, 1.1), On::Picture);
            }
            g.fill(rect(left + 10.0, top, 8.0, h), rgba(0xFFFFFF, 0.13));
            g.fill(rect(left + w - 18.0, top, 5.0, h), rgba(0xFFFFFF, 0.07));
        });
    }

    fn draw_dial(&self, g: &mut Painter) {
        let a = PI * (0.83 + clamp01(self.needle.x) * 1.34);
        if self.needle.x > 0.76 {
            g.glow(0xFF5A34, HUB.x + 34.0, HUB.y - 20.0, 86.0, (self.needle.x - 0.76) * 2.6);
        }
        let end = DIAL.1 - 16.0;
        let hand = Path::polygon([vec2(-16.0, -4.5), vec2(end, -1.2), vec2(end, 1.2), vec2(-16.0, 4.5)]);
        for (off, color) in [(2.5, rgba(0x241630, 0.25)), (0.0, hex(0xC9331B))] {
            g.at(HUB.x + off, HUB.y + off, a, (1.0, 1.0), |g| g.path(&hand, Vec2::ZERO, Ink::Fill, color));
        }
        g.disc(HUB.x, HUB.y, 10.0, hex(0x241630));
        g.disc(HUB.x - 1.5, HUB.y - 1.5, 5.0, hex(0xE6DCEA));
    }
}
