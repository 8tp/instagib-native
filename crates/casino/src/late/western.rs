//! The Last Bolt: an old brown film. The sun goes down with the rolls that are left, the Sheriff
//! keeps watch on the roof, and every Wild is nailed on with a star.

use std::f32::consts::{PI, TAU};

use aim_ui::prelude::*;

use super::feature::Stage;
use super::{LateShow, layout::GLASS};
use crate::bits::{Burst, UP};
use crate::pen::{Pen, Put, hex, mix, rgba};
use crate::scene::{Base, Level};
use crate::spring::{Spring, clamp01, lerp};

const ROOF: f32 = 157.0;
/// Where the far hills stand.
const BASE: f32 = 316.0;
pub const SHADE: (f32, u32) = (0.3, 0x4A1A10);

struct Weed {
    x: f32,
    y: f32,
    v: f32,
    rot: f32,
}

pub struct Western {
    /// 0 is high, 1 down.
    sun: Spring,
    blaze: Spring,
    pose: (&'static str, f32),
    /// 1: below the edge of the roof.
    rider: Spring,
    weed: Option<Weed>,
    weed_in: f32,
    t: f32,
    spots: [[f32; 4]; 5],
    spot_t: f32,
}

impl Default for Western {
    fn default() -> Western {
        Western {
            sun: Spring::new(0.0, 0.8, 0.7),
            blaze: Spring::new(0.0, 2.4, 0.4),
            pose: ("rider-stand", 0.0),
            rider: Spring::new(1.0, 2.6, 0.5),
            weed: None,
            weed_in: 3.4,
            t: 0.0,
            spots: [[0.0; 4]; 5],
            spot_t: 0.0,
        }
    }
}

impl Western {
    pub fn enter(&mut self, base: &mut Base<LateShow>) {
        base.later(0.5, |m| {
            if let Some(Stage::Western(w)) = &mut m.feature.stage {
                w.rider.to = 0.0;
            }
            m.base.cue("spurs");
        });
    }

    pub fn left(&mut self, n: u32, of: u32) {
        self.sun.to = 1.0 - n as f32 / of.max(1) as f32;
    }

    pub fn more(&mut self) {
        self.blaze.kick(9.0);
    }

    pub fn won(&mut self) {
        self.blaze.kick(4.0);
    }

    pub fn nailed(&mut self) {
        self.pose = ("rider-draw", 0.7);
        self.rider.kick(-1.2);
    }

    pub fn end(&mut self, base: &mut Base<LateShow>) {
        self.pose = ("rider-tip", 9.0);
        self.rider.kick(-1.6);
        self.sun.to = 1.12;
        base.cue("hat-tip");
    }

    pub fn step(&mut self, base: &mut Base<LateShow>, dt: f32) {
        self.t += dt;
        for s in [&mut self.sun, &mut self.blaze, &mut self.rider] {
            s.step(dt);
        }
        if self.pose.1 > 0.0 {
            self.pose.1 -= dt;
            if self.pose.1 <= 0.0 {
                self.pose = ("rider-stand", 0.0);
            }
        }
        self.weed_in -= dt;
        if self.weed_in < 0.0 && self.weed.is_none() && !base.calm() {
            self.weed = Some(Weed { x: -80.0, y: 0.0, v: 0.0, rot: 0.0 });
            self.weed_in = 7.0;
        }
        if let Some(w) = &mut self.weed {
            w.x += 330.0 * dt;
            w.rot += 6.2 * dt;
            w.v += 900.0 * dt;
            w.y += w.v * dt;
            if w.y > 0.0 {
                (w.y, w.v) = (0.0, -base.bits.rnd(150.0, 300.0));
                base.bits.burst(Burst {
                    n: 3.0,
                    x: w.x,
                    y: 668.0,
                    spread: 12.0,
                    speed: (20.0, 70.0),
                    angle: UP,
                    cone: 1.0,
                    colors: &[0xE8B878, 0xC98A50],
                    size: (3.0, 7.0),
                    life: (0.3, 0.6),
                    g: 60.0,
                    ..Burst::default()
                });
            }
            if w.x > 1540.0 {
                self.weed = None;
            }
        }
        self.spot_t -= dt;
        if self.spot_t < 0.0 {
            self.spot_t = 0.11;
            let bits = &mut base.bits;
            for s in &mut self.spots {
                let at = (bits.rnd(GLASS.x, GLASS.right()), bits.rnd(GLASS.y, GLASS.bottom()));
                *s = [at.0, at.1, bits.rnd(0.6, 2.6), bits.rnd(0.0, 6.0)];
            }
        }
    }

    pub fn behind(&self, g: &mut Painter, v: Rect) {
        let low = clamp01(self.sun.x);
        // From a pale hot noon to the last red.
        let top = v.y.min(-30.0);
        let sky = [
            (0.0, mix(0xC8763A, 0x5A2140, low)),
            (0.55, mix(0xEAA85A, 0xC4472F, low)),
            (1.0, mix(0xFFE9B4, 0xFFB45A, low)),
        ];
        g.fill(rect(v.x, 219.0, v.w, BASE - 217.0), sky[2].1);
        g.down(rect(v.x, top, v.w, 220.0 - top), &sky);
        let (x, y) = (720.0, lerp(66.0, 206.0, self.sun.x));
        let r = 118.0 + self.blaze.x * 5.0;
        thread_local! {
            // A third of its size, which is as large as a shape can be.
            static RAY: Path = Path::polygon([vec2(-11.3, 0.0), vec2(11.3, 0.0), vec2(50.0, -433.0), vec2(-50.0, -433.0)]);
        }
        RAY.with(|ray| {
            for i in 1..=16 {
                let turn = self.t * 0.03 + i as f32 * TAU / 16.0;
                g.at(x, y, turn, (3.0, 3.0), |g| g.path(ray, Vec2::ZERO, Ink::Fill, rgba(0xFFE296, 0.16)));
            }
        });
        g.shine(0xFFB45A, x, y, r * 4.4, 0.6);
        g.disc(x, y, r, mix(0xFFE9AE, 0xFFB24E, low));
        g.disc(x, y, r * 0.86, mix(0xFFF8DC, 0xFFD27A, low));
        // Thin clouds drift across it.
        let cloud = mix(0xFFE7B8, 0xD8583A, low).alpha(0.55);
        for (cx, cy, w, speed) in [
            (300.0, 40.0, 230.0, 5.0),
            (900.0, 74.0, 300.0, 8.0),
            (1230.0, 28.0, 190.0, 4.0),
            (60.0, 104.0, 210.0, 7.0),
        ] {
            let x = v.x + (cx + self.t * speed - v.x).rem_euclid(v.w + 400.0) - 200.0;
            g.slab(rect(x - w / 2.0, cy, w, 9.0), 5.0, cloud);
            g.slab(rect(x - w * 0.3, cy - 8.0, w * 0.5, 8.0), 4.0, cloud);
        }
        let ground = [(0.0, mix(0xD9793C, 0xA8402C, low)), (1.0, mix(0x8A3F26, 0x4A1A22, low))];
        g.down(rect(v.x, BASE - 10.0, v.w, v.bottom() - BASE + 10.0), &ground);
        let hills = Put { s: (v.w / 1400.0).max(1.36), dark: 0.08 + low * 0.34, shade: 0x5A1A30, ..Put::default() };
        g.put_as("mesas", 720.0, BASE - 18.0, hills);
        // Dust over the plain.
        for i in 0..4 {
            let i = i as f32;
            g.shine(0xE89A58, 720.0 + (self.t * 0.13 + i * 2.1).sin() * 760.0, BASE + 40.0 + i * 70.0, 420.0, 0.2);
        }
    }

    /// Over the reels: an old copy, played too often.
    pub fn film(&self, g: &mut Painter, level: Level) {
        if level == Level::Off {
            return;
        }
        let flicker = 0.035 + 0.03 * (self.t * 41.0).sin() * (self.t * 23.0).sin();
        g.fill(GLASS, rgba(0xFFE8B4, flicker));
        for (i, [x, y, r, a]) in self.spots.iter().copied().enumerate() {
            if i < 2 {
                let scratch = if i == 0 { rgba(0x32140A, 0.2) } else { rgba(0xFFF4D6, 0.22) };
                g.line(vec2(x, GLASS.y), vec2(x + a, GLASS.bottom()), 1.1, scratch);
            } else {
                g.oval(x, y, (r * 1.6, r), a, rgba(0x281008, 0.5));
            }
        }
        vignette(g, 0x341408);
    }

    pub fn front(&self, g: &mut Painter) {
        if self.rider.x < 0.98 {
            g.clipped(rect(0.0, -300.0, 1440.0, 300.0 + ROOF), Corners::SQUARE, |g| {
                let how = Put { s: 0.83, rot: (self.t * 1.3).sin() * 0.008, ..Put::default() };
                g.put_as(self.pose.0, 322.0, ROOF - 77.0 + self.rider.x * 170.0, how);
            });
        }
    }

    pub fn over(&self, g: &mut Painter) {
        if let Some(w) = &self.weed {
            g.oval(w.x, 700.0, (34.0 + w.y * 0.1, 5.0), 0.0, rgba(0x280E14, 0.3));
            g.put_as("tumbleweed", w.x, 668.0 + w.y, Put { s: 0.68, rot: w.rot % (2.0 * PI), ..Put::default() });
        }
    }
}

/// The corners of the screen go dark.
pub fn vignette(g: &mut Painter, color: u32) {
    let at = GLASS.center();
    g.at(at.x, at.y, 0.0, (1.0, GLASS.h / GLASS.w), |g| {
        let center = vec2(0.5, 0.5);
        let stops = Stops::new(&[(0.5, hex(color).alpha(0.0)), (1.0, hex(color).alpha(0.5))]);
        let all = rect(-GLASS.w / 2.0, -GLASS.w / 2.0, GLASS.w, GLASS.w);
        g.fill(all, Fill::Radial { center, radius: 0.68, stops });
    });
}
