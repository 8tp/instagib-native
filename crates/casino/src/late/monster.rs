//! Big Rust: a wet night. A searchlight throws the number that multiplies onto the clouds, and with
//! every roll that wins the giant takes a step towards the screen.

use std::f32::consts::PI;

use aim_ui::prelude::*;

use super::feature::Stage;
use super::western::vignette;
use super::{LateShow, layout::GLASS};
use crate::bits::Burst;
use crate::book::tables;
use crate::pen::{Pen, Put, QUARTER, hex, light_between, mix, rgba};
use crate::scene::Base;
use crate::spring::{Spring, clamp01, ease, lerp};

const ROOF: f32 = 157.0;
const BASE: f32 = 300.0;
/// Where the number stands.
pub const CLOUD: Vec2 = vec2(204.0, 68.0);
/// His hands left and right of the middle.
const GRIP: f32 = 236.0;
/// From his neck to the tips of the antennas.
const TALL: f32 = 310.0;
const STEP: f32 = 0.56;
const HAZE: u32 = 0x0F3A52;
pub const SHADE: (f32, u32) = (0.44, 0x061030);

fn steps() -> f32 {
    (tables().times_most - 1) as f32
}

/// A small figure between the houses at x1, over the roof with both hands at the most. Seen whole at
/// every size, from the antennas to the teeth.
fn size_at(n: f32) -> f32 {
    lerp(0.15, 0.6, clamp01(n / steps()).powf(0.9))
}

pub struct Monster {
    pub times: i64,
    /// Steps he has taken, and the part of the one he takes.
    n: f32,
    /// From, to, since.
    walk: (f32, f32, f32),
    foot: f32,
    thud: Spring,
    jaw: Spring,
    look: Spring,
    /// 1: his hands are not there.
    grip: Spring,
    number: Spring,
    flash: f32,
    t: f32,
    /// Seconds since he says goodbye.
    bye: Option<f32>,
    drops: Vec<[f32; 3]>,
}

fn monster(m: &mut LateShow, f: impl FnOnce(&mut Monster, &mut Base<LateShow>)) {
    if let Some(Stage::Monster(one)) = &mut m.feature.stage {
        f(one, &mut m.base);
    }
}

impl Monster {
    pub fn new(base: &mut Base<LateShow>) -> Monster {
        let bits = &mut base.bits;
        let n = (150.0 * bits.amount).round() as usize;
        let drop = |_| [bits.rnd(-60.0, 1560.0), bits.rnd(-40.0, 860.0), bits.rnd(0.7, 1.25)];
        Monster {
            times: 1,
            n: 0.0,
            walk: (0.0, 0.0, 9.0),
            foot: 1.0,
            thud: Spring::new(0.0, 5.0, 0.3),
            jaw: Spring::new(0.0, 3.4, 0.4),
            look: Spring::new(0.0, 1.4, 0.8),
            grip: Spring::new(1.0, 3.2, 0.5),
            number: Spring::new(0.0, 4.2, 0.36),
            flash: 0.0,
            t: 0.0,
            bye: None,
            drops: (0..n).map(drop).collect(),
        }
    }

    pub fn enter(&mut self, base: &mut Base<LateShow>) {
        base.later(0.4, |m| {
            m.base.cue("siren");
            monster(m, |one, _| one.number.to = 1.0);
        });
        base.later(0.9, |m| {
            monster(m, |one, base| one.bolt(base, 0.8));
            m.base.cue("thunder");
        });
    }

    pub fn more(&mut self, base: &mut Base<LateShow>) {
        self.bolt(base, 0.7);
        self.roar(base, 0.7);
    }

    pub fn won(&mut self) {
        self.jaw.kick(5.0);
    }

    fn roar(&mut self, base: &mut Base<LateShow>, s: f32) {
        self.jaw.to = 1.0;
        base.cue("roar");
        base.later(s, |m| monster(m, |one, _| one.jaw.to = 0.0));
    }

    /// One step closer, and one more on the clouds.
    pub fn step_to(&mut self, base: &mut Base<LateShow>, times: i64) {
        if times == self.times {
            return self.roar(base, 0.5);
        }
        self.walk = (self.n, (times - 1) as f32, 0.0);
        self.foot *= -1.0;
        base.later(STEP * 0.72, move |m| {
            let most = tables().times_most;
            let hard = 0.4 + 0.6 * (times as f32 / most as f32);
            monster(m, |one, base| {
                one.times = times;
                (one.number.x, one.number.v) = (1.6, -4.0);
                one.thud.kick(26.0);
                base.shove(one.foot * 30.0 * hard, 150.0 * hard);
                base.cue_at("step", (times - 2) as f32);
                one.bolt(base, 0.35 + 0.4 * hard);
            });
            m.jump(hard);
            if times == most {
                monster(m, |one, _| one.grip.to = 0.0);
                m.base.later(0.12, |m| monster(m, Monster::grips));
            }
        });
    }

    fn grips(&mut self, base: &mut Base<LateShow>) {
        base.cue("grip");
        base.shove(0.0, 120.0);
        base.bits.burst(Burst {
            n: 26.0,
            x: 720.0,
            y: ROOF + 10.0,
            spread: 330.0,
            speed: (60.0, 260.0),
            angle: PI / 2.0,
            cone: 1.2,
            colors: &[0x8FB0A8, 0x5A7A78, 0xC8D8C0],
            size: (3.0, 9.0),
            life: (0.5, 1.0),
            g: 700.0,
            ..Burst::default()
        });
        self.roar(base, 0.9);
    }

    fn bolt(&mut self, base: &Base<LateShow>, a: f32) {
        if !base.calm() {
            self.flash = self.flash.max(a);
        }
    }

    pub fn end(&mut self, base: &mut Base<LateShow>) {
        self.bye = Some(0.0);
        self.jaw.to = 0.25;
        base.cue("rust-sigh");
    }

    /// How far the step is that he takes, as a hill: 0, 1, 0.
    fn stride(&self) -> f32 {
        (clamp01(self.walk.2 / STEP) * PI).sin()
    }

    pub fn step(&mut self, base: &mut Base<LateShow>, dt: f32) {
        self.t += dt;
        self.walk.2 += dt;
        self.bye = self.bye.map(|t| t + dt);
        self.n = lerp(self.walk.0, self.walk.1, ease::in_out(clamp01(self.walk.2 / STEP)));
        for s in [&mut self.thud, &mut self.jaw, &mut self.look, &mut self.grip, &mut self.number] {
            s.step(dt);
        }
        self.flash *= (-7.0 * dt).exp();
        self.look.to = (self.t * 0.7).sin() * 0.7;
        for d in &mut self.drops {
            d[1] += 1150.0 * d[2] * dt;
            d[0] -= 260.0 * d[2] * dt;
            if d[1] > 860.0 {
                d[1] -= 900.0;
                d[0] = base.bits.rnd(-20.0, 1740.0);
            }
        }
    }

    pub fn behind(&self, g: &mut Painter, v: Rect) {
        let (f, t) = (self.flash, self.t);
        let top = v.y.min(-40.0);
        let sky = [
            (0.0, mix(0x0B1638, 0x7FA4C8, f)),
            (0.45, mix(0x17466E, 0xA8D0D8, f)),
            (0.8, mix(0x3A9A8A, 0xD0F0D8, f)),
            (1.0, mix(0xA5DD9A, 0xEAFADC, f)),
        ];
        g.fill(v, sky[3].1);
        g.down(rect(v.x, top, v.w, 210.0 - top), &sky);
        self.clouds(g, v);
        let size = size_at(self.n);
        let neck = 6.0 + TALL * size + self.thud.x * 0.7 - self.stride() * 40.0 * size;
        // One light on the clouds, one that keeps finding him.
        beam(g, vec2(60.0, 560.0), CLOUD, 118.0, 0.5);
        let him = vec2(720.0 + (t * 0.9).sin() * 260.0 * (1.0 - size), neck - 90.0 * size);
        beam(g, vec2(1392.0 + (t * 0.5).sin() * 20.0, 600.0), him, 60.0 + 200.0 * size, 0.42);
        g.at(CLOUD.x, CLOUD.y, 0.0, (1.0, 0.72), |g| {
            let spot = [
                (20.0 / 150.0, rgba(0xE2FFAA, 0.92)),
                ((20.0 + 130.0 * 0.72) / 150.0, rgba(0xBEF08C, 0.72)),
                ((20.0 + 130.0 * 0.86) / 150.0, rgba(0xAAE68C, 0.18)),
                (1.0, rgba(0xAAE68C, 0.0)),
            ];
            let center = vec2(0.5, 0.5);
            g.fill(rect(-150.0, -150.0, 300.0, 300.0), Fill::Radial { center, radius: 0.5, stops: Stops::new(&spot) });
        });
        self.rust(g, vec2(720.0, neck), size);
        let city = Put { s: (v.w / 1400.0).max(1.32), dark: 0.25, shade: 0x0A1838, ..Put::default() };
        g.put_as("city", 720.0, BASE - 4.0, city);
        let ground = rect(v.x, BASE - 6.0, v.w, v.bottom() - BASE + 6.0);
        g.down(ground, &[(0.0, hex(0x12183C)), (1.0, hex(0x070A20))]);
        // The city's lights on the wet ground.
        for i in 0..26 {
            let n = i as f32;
            let x = v.x + (n * 97.3) % v.w;
            let a = 0.08 + 0.05 * (t * 3.0 + n).sin();
            g.fill(rect(x, BASE + 6.0, 5.0 + (i % 3) as f32 * 3.0, 60.0 + (i * 37 % 90) as f32), rgba(0xFFE882, a));
        }
    }

    /// Low and slow.
    fn clouds(&self, g: &mut Painter, v: Rect) {
        thread_local! {
            // Five ovals in one, squeezed afterwards.
            static CLOUD: Path = ovals(&[
                (-120.0, 12.0, 34.0), (-62.0, -6.0, 50.0), (10.0, -14.0, 60.0), (84.0, 0.0, 46.0), (138.0, 14.0, 30.0),
            ]);
        }
        for i in 0..9 {
            let w = v.w + 700.0;
            let x = v.x - 350.0 + (i as f32 * 311.0 + self.t * (9.0 + (i % 3) as f32 * 5.0)).rem_euclid(w);
            let y = -16.0 + (i * 47 % 92) as f32;
            let color = mix(if i % 2 == 1 { 0x122A52 } else { 0x1D4468 }, 0x90B4CC, self.flash * 0.8);
            CLOUD.with(|c| g.at(x, y, 0.0, (1.5, 0.8), |g| g.path(c, Vec2::ZERO, Ink::Fill, color.alpha(0.6))));
        }
    }

    fn rust(&self, g: &mut Painter, at: Vec2, s: f32) {
        // Far away the air is between him and us.
        let haze = (1.0 - self.n / steps()) * 0.3 * (1.0 - self.flash);
        let air = Put { s, dark: haze, shade: HAZE, ..Put::default() };
        let lean = self.stride() * self.foot * 0.05 + (self.t * 0.8).sin() * 0.012;
        let wave = self.bye.map_or(0.0, |t| (t.min(1.6) * 9.0).sin() * 0.3);
        g.at(at.x + self.look.x * 10.0 * s, at.y, lean, (1.0, 1.0), |g| {
            let up = 1.0 - clamp01(self.grip.x);
            for side in [-1.0, 1.0] {
                let swing = (self.t * 1.6 + side).sin() * 0.05 + lean * side * 4.0;
                let rot = if self.bye.is_some() && side > 0.0 && self.n < 6.0 {
                    -2.65 + wave
                } else if up < 0.5 {
                    -side * 0.12 + swing
                } else {
                    continue;
                };
                g.put_as("rust-arm", side * 352.0 * s, 60.0 * s, Put { rot, ..air });
            }
            g.put_as("rust-body", 0.0, 0.0, air);
            let head = vec2(self.look.x * 16.0 * s, -4.0 * s + (self.t * 1.7).sin() * 3.0 * s);
            g.at(head.x, head.y, self.look.x * 0.05, (1.0, 1.0), |g| self.face(g, s, air));
        });
    }

    fn face(&self, g: &mut Painter, s: f32, air: Put) {
        g.put_as("rust-head", 0.0, 0.0, air);
        g.put_as("rust-jaw", 0.0, (14.0 + self.jaw.x.max(0.0) * 46.0) * s, air);
        // At the end he winks.
        let shut = self.bye.is_some_and(|t| t > 0.35 && t < 0.62);
        let glow = 0.8 + 0.2 * (self.t * 5.0).sin() + self.jaw.x.max(0.0) * 0.4;
        for e in [-1.0, 1.0] {
            let (x, y) = (e * 68.0 * s, -132.0 * s);
            if shut && e > 0.0 {
                g.oval(x, y, (48.0 * s, 46.0 * s), 0.0, hex(0x2F5552));
                g.fill(rect(26.0 * s, -126.0 * s, 84.0 * s, 8.0 * s), hex(0x16323A));
            } else {
                g.shine(0xE8FF9A, x, y, (200.0 * s).max(44.0), glow);
                g.shine(0xFFFFE0, x, y, (74.0 * s).max(17.0), glow);
            }
        }
    }

    /// His eyes and the lightning reach the screen.
    pub fn film(&self, g: &mut Painter) {
        if self.flash > 0.02 {
            g.fill(GLASS, rgba(0xC8F0FF, self.flash * 0.22));
        }
        let near = self.n / steps();
        if near > 0.3 {
            let stops = [(0.0, rgba(0xBEF06E, 0.2 * near)), (1.0, rgba(0xBEF06E, 0.0))];
            g.fill(rect(GLASS.x, GLASS.y, GLASS.w, 220.0), light_between(Vec2::ZERO, vec2(0.0, 1.0), &stops));
        }
        vignette(g, 0x040A24);
    }

    pub fn front(&self, g: &mut Painter) {
        if self.grip.x < 0.97 {
            let y = ROOF - 14.0 - self.grip.x * 150.0 + self.thud.x * 0.3;
            for sx in [-1.0, 1.0] {
                let how = Put { s: 0.86, sx, rot: self.look.x * 0.012, ..Put::default() };
                g.put_as("rust-grip", 720.0 + sx * GRIP, y, how);
            }
        }
        // The number, thrown onto the cloud.
        if self.number.x > 0.02 {
            g.figures(&format!("x{}", self.times), CLOUD.x, CLOUD.y, 96.0 * self.number.x, &[]);
        }
    }

    pub fn over(&self, g: &mut Painter) {
        for [x, y, k] in &self.drops {
            g.line(vec2(*x, *y), vec2(x + 6.0 * k, y - 27.0 * k), 1.5, rgba(0xBEE1FF, 0.3));
        }
        // Splashes on the roof and on the desk.
        for (i, [x, y, _]) in self.drops.iter().enumerate().step_by(3) {
            let q = (y + 40.0) % 300.0 / 300.0;
            if q > 0.35 {
                continue;
            }
            let at =
                vec2(210.0 + (x * 3.1 + i as f32 * 61.0).rem_euclid(1020.0), if i % 2 == 1 { ROOF } else { 701.0 });
            let r = 3.0 + q * 26.0;
            let ring: [Vec2; 9] = std::array::from_fn(|i| {
                let a = PI * (1.0 + i as f32 / 8.0);
                at + vec2(a.cos() * r, a.sin() * r * 0.3)
            });
            g.strand(&ring, 1.4, rgba(0xD2EEFF, 0.5));
        }
    }
}

fn ovals(all: &[(f32, f32, f32)]) -> Path {
    all.iter().fold(Path::new(), |path, (x, y, r)| {
        let (x, y, k) = (x / 1.5, y / 0.8, r * QUARTER);
        path.move_to(x + r, y)
            .curve_to(x + r, y + k, x + k, y + r, x, y + r)
            .curve_to(x - k, y + r, x - r, y + k, x - r, y)
            .curve_to(x - r, y - k, x - k, y - r, x, y - r)
            .curve_to(x + k, y - r, x + r, y - k, x + r, y)
            .close()
    })
}

/// A searchlight: 16 wide where it starts, which nobody sees, and twice `r` at its end.
fn beam(g: &mut Painter, from: Vec2, to: Vec2, r: f32, a: f32) {
    thread_local! {
        static CONE: Path = Path::polygon([vec2(0.0, 0.0), vec2(256.0, -64.0), vec2(256.0, 64.0)]);
    }
    let way = to - from;
    let len = way.length();
    for w in [1.0, 0.62] {
        let half = r * w;
        // Its edges meet somewhere behind the lamp.
        let before = len * 8.0 / (half - 8.0);
        let all = before + len;
        let tip = from - way * (before / len);
        let stops = [(0.0, rgba(0xE6FFB4, a * 0.6)), (1.0, rgba(0xC8FAA0, a * 0.32 * 0.6))];
        let fill = light_between(vec2(before / all, 0.0), vec2(1.0, 0.0), &stops);
        CONE.with(|cone| {
            g.at(tip.x, tip.y, way.y.atan2(way.x), (all / 256.0, half / 64.0), |g| {
                g.path(cone, Vec2::ZERO, Ink::Fill, fill);
            });
        });
    }
}
