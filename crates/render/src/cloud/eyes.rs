//! What comes off the eyes of somebody with the right gun who got five in a row. It grows until
//! fifteen. They themselves never see it.

use serde::Deserialize;

use super::{Cloud, Dice, Form, Mood, P3, TAU, flash, hash, hsv, mix, mix3, read, smooth, times};
use crate::math::Mat4;

/// Of each eye.
const MANY: usize = 16;
/// Kills in a row that it begins with.
pub(crate) const FROM: u16 = 5;

// From the top of the head, and forward is +z here.
const X: f64 = 0.052;
const Y: f64 = -0.141;
const Z: f64 = 0.158;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub(super) enum Light {
    #[serde(rename = "ks.fire")]
    Fire,
    #[serde(rename = "ks.cerebral")]
    Cerebral,
    #[serde(rename = "ks.tornado")]
    Tornado,
    #[serde(rename = "ks.flames")]
    Flames,
    #[serde(rename = "ks.singularity")]
    Singularity,
    #[serde(rename = "ks.incinerator")]
    Incinerator,
    #[serde(rename = "ks.hypno")]
    Hypno,
}

impl Light {
    pub fn id(self) -> &'static str {
        match self {
            Light::Fire => "ks.fire",
            Light::Cerebral => "ks.cerebral",
            Light::Tornado => "ks.tornado",
            Light::Flames => "ks.flames",
            Light::Singularity => "ks.singularity",
            Light::Incinerator => "ks.incinerator",
            Light::Hypno => "ks.hypno",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Eyes {
    pub which: u8,
    light: Light,
    pub cloud: Cloud,
    dice: Dice,
    t: f64,
    there: f64,
    next: [f64; 3],
    flick: [f64; 3],
    path: [[P3; 9]; 3],
    place: Mat4,
    pub at: P3,
}

/// One particle, before it is known how much of it is there.
struct Mote {
    at: P3,
    color: P3,
    alpha: f64,
    size: f64,
    cell: Form,
    turn: f64,
}

impl Eyes {
    pub fn new(which: u8, dice: Dice) -> Eyes {
        let all = &read().head.eyes;
        Eyes {
            which,
            light: all[usize::from(which) % all.len()],
            cloud: Cloud::new(MANY * 2, [3, 9]),
            dice,
            t: 0.0,
            there: 0.0,
            next: [0.0; 3],
            flick: [0.0; 3],
            path: [[[0.0; 3]; 9]; 3],
            place: [[0.0; 4]; 4],
            at: [0.0; 3],
        }
    }

    pub fn light(metre: f64) -> [f64; 3] {
        [1.0 + 0.4 * smooth(10.0, 70.0, metre), 1.5 + 0.7 * smooth(10.0, 80.0, metre), 1.0 - smooth(20.0, 80.0, metre)]
    }

    fn spot(&self, [x, y, z]: P3) -> P3 {
        let m = &self.place;
        std::array::from_fn(|r| {
            f64::from(m[0][r]) * x + f64::from(m[1][r]) * y + f64::from(m[2][r]) * z + f64::from(m[3][r])
        })
    }

    /// `top`: the top of the head, turned so that +z is where it looks.
    pub fn step(&mut self, top: &Mat4, streak: u16, metre: f64, mood: Mood, dt: f64) {
        let dt = dt.clamp(0.0, 0.1);
        self.cloud.clear();
        self.there += (1.0 - self.there) * (1.0 - (-7.0 * dt).exp());
        self.place = *top;
        self.at = self.spot([0.0; 3]);
        self.t += dt * if mood.calm { 0.6 } else { 1.0 };
        let k = self.there * (0.6 + 0.4 * smooth(f64::from(FROM), 15.0, f64::from(streak)));
        if self.light == Light::Cerebral && !mood.calm {
            self.arcs(k, dt);
        }
        let share = if mood.low { 0.5 } else { 1.0 } * if metre > 12.0 { 1.0 } else { 0.6 };
        let shown = (MANY as f64 * share).round().max(4.0) as usize;
        for i in 0..MANY * 2 {
            let (eye, n) = (i % 2, i / 2);
            if n >= shown {
                continue;
            }
            let seeds: P3 = std::array::from_fn(|c| hash((i * 3 + c) as f64 * 3.17 + 1.3));
            let Some(m) = self.mote(eye, n, seeds) else { continue };
            if m.alpha * k <= 0.003 {
                continue;
            }
            let flicker = if mood.calm { 1.0 } else { 0.88 + 0.12 * (self.t * 31.0 + seeds[1] * 50.0).sin() };
            let (at, alpha) = (self.spot(m.at), (m.alpha * k * 1.25).min(1.0));
            self.cloud.put(at, times(m.color, flicker), alpha, m.size * 1.5, m.cell, m.turn);
        }
    }

    /// From the eyes up to the temples, and a bridge across the brow.
    fn arcs(&mut self, k: f64, dt: f64) {
        for a in 0..3 {
            self.next[a] -= dt;
            if self.next[a] <= 0.0 {
                let d = &mut self.dice;
                self.next[a] = 0.04 + d.roll() * 0.06;
                self.flick[a] = if d.roll() < 0.35 { 0.0 } else { 0.7 + d.roll() * 0.3 };
                if a < 2 {
                    let side = if a == 0 { -1.0 } else { 1.0 };
                    let end = [side * (0.115 + d.roll() * 0.03), Y + 0.1 + d.roll() * 0.05, Z - 0.04];
                    flash(&mut self.path[a], [side * X, Y + 0.012, Z], end, 0.012, d);
                } else {
                    flash(&mut self.path[a], [-X, Y + 0.03, Z + 0.005], [X, Y + 0.03, Z + 0.005], 0.01, d);
                }
            }
            let light = self.flick[a] * k;
            if light <= 0.0 {
                continue;
            }
            for at in self.path[a] {
                let at = self.spot(at);
                self.cloud.strips.push(a, at, times([0.6, 1.1, 2.0], 1.6 * light), 0.006);
            }
        }
    }

    fn mote(&self, eye: usize, n: usize, [s0, s1, s2]: P3) -> Option<Mote> {
        let t = self.t;
        let side = if eye == 0 { -1.0 } else { 1.0 };
        let (j, e) = (n as f64, eye as f64);
        let part = j / MANY as f64;
        Some(match self.light {
            // Horns: plumes that curl up and out off the corners of the brow.
            Light::Fire => {
                let f = (t * 0.9 + s0) % 1.0;
                let flame = n.is_multiple_of(2);
                let out = 0.07 + 0.11 * f.powf(1.4);
                Mote {
                    at: [side * out, Y + 0.06 + 0.22 * f, Z - 0.06 + 0.03 * (t * 6.0 + s1 * 20.0).sin() * f],
                    color: mix3([2.0, 1.0, 0.25], [0.7, 0.1, 0.0], f),
                    alpha: smooth(0.0, 0.15, f) * (1.0 - f).powf(1.2) * 0.85,
                    size: if flame { mix(0.085, 0.03, f) } else { mix(0.05, 0.02, f) },
                    cell: if flame { Form::Flame } else { Form::Glow },
                    turn: side * -0.25 * f,
                }
            }
            Light::Flames | Light::Incinerator => {
                let hot = self.light == Light::Incinerator;
                let f = (t * if hot { 1.5 } else { 1.1 } + s0) % 1.0;
                let sways = (s1 - 0.5) * 0.02 + (t * 9.0 + s2 * 30.0).sin() * 0.008 * f;
                let (up, out) = if hot { (0.19, 0.06) } else { (0.12, 0.04) };
                let (from, to) =
                    if hot { ([2.4, 1.9, 1.4], [1.0, 0.3, 0.05]) } else { ([2.0, 0.9, 0.2], [0.6, 0.1, 0.0]) };
                let tongue = !n.is_multiple_of(3);
                let size = if tongue { mix(0.08, 0.03, f) } else { mix(0.045, 0.02, f) };
                let mut m = Mote {
                    at: [side * X + sways, Y + 0.02 + f * up, Z + 0.02 + f * out],
                    color: mix3(from, to, f),
                    alpha: smooth(0.0, 0.1, f) * (1.0 - f).powf(1.3) * 0.85,
                    size: size * if hot { 1.3 } else { 1.0 },
                    cell: if tongue { Form::Flame } else { Form::Glow },
                    turn: 0.0,
                };
                if hot && n % 4 == 3 {
                    (m.cell, m.size) = (Form::Dot, 0.014);
                    m.at[1] += f * 0.12;
                    m.at[0] += side * f * 0.05;
                    m.color[1] *= 1.3;
                    m.color[2] *= 1.2;
                }
                m
            }
            // A funnel over each eye.
            Light::Tornado => {
                let f = (t * 0.8 + part) % 1.0;
                let r = 0.008 + 0.05 * f;
                let a = s0 * TAU + t * 9.0 * -side + f * 5.0;
                Mote {
                    at: [side * X + a.cos() * r, Y + 0.01 + f * 0.17, Z + 0.03 + a.sin() * r * 0.9],
                    color: times([0.85, 0.95, 1.15], 0.8),
                    alpha: smooth(0.0, 0.15, f) * (1.0 - smooth(0.6, 1.0, f)) * 0.75,
                    size: mix(0.018, 0.04, f),
                    cell: if f < 0.5 { Form::Dot } else { Form::Wisp },
                    turn: a,
                }
            }
            // A ring of light around a violet glow, and dust that falls into it.
            Light::Singularity => {
                let on = |a: f64, r: f64, out: f64| [side * X + a.cos() * r, Y + a.sin() * r * 0.8, Z + 0.02 + out];
                let (cell, turn) = (Form::Dot, 0.0);
                if n > MANY - 4 {
                    let f = (t * 0.9 + s2) % 1.0;
                    let at = on(s0 * TAU + f * 5.0 * side, 0.09 * (1.0 - f), 0.0);
                    let alpha = smooth(0.0, 0.2, f) * (1.0 - smooth(0.85, 1.0, f)) * 0.8;
                    Mote { at, color: [1.2, 0.5, 1.9], alpha, size: 0.014, cell, turn }
                } else if n == 0 {
                    let at = [side * X, Y, Z + 0.015];
                    Mote { at, color: [0.5, 0.15, 1.0], alpha: 0.85, size: 0.075, cell: Form::Glow, turn }
                } else {
                    let a = part * TAU + t * 7.0 * side + s0 * 0.4;
                    let r = 0.032 * (1.0 + 0.15 * (t * 3.0 + s1 * 6.0).sin());
                    let high = 0.5 + 0.5 * (a * 2.0 - t * 5.0).sin();
                    let color = mix3([0.8, 0.3, 1.5], [1.9, 1.2, 2.3], high);
                    Mote { at: on(a, r, (a * 2.0).cos() * 0.006), color, alpha: 0.9, size: 0.017, cell, turn }
                }
            }
            // Sparks at the temples; the arcs are strips.
            Light::Cerebral if n == 0 => Mote {
                at: [side * X, Y, Z + 0.01],
                color: [0.2, 0.55, 1.2],
                alpha: 0.7 + 0.2 * (t * 9.0 + e).sin(),
                size: 0.05,
                cell: Form::Glow,
                turn: 0.0,
            },
            Light::Cerebral if n < 4 => {
                let f = (t * (0.9 + s1) + s0) % 1.0;
                let k = if f < 0.25 { (f / 0.25 * super::PI).sin().powi(2) } else { 0.0 };
                Mote {
                    at: [side * (0.06 + 0.07 * s2), Y + 0.03 + 0.09 * hash(j * 1.7 + e * 5.0), Z + 0.03 * s1],
                    color: [1.2, 1.9, 2.4],
                    alpha: k * 0.9,
                    size: 0.02 + 0.03 * k,
                    cell: if k > 0.5 { Form::Star } else { Form::Dot },
                    turn: t * 3.0 + s0 * 6.0,
                }
            }
            Light::Cerebral => return None,
            // Rings that grow out of each eye, and a turning spiral of dots.
            Light::Hypno if n < 3 => {
                let f = (t * 0.85 + j / 3.0) % 1.0;
                Mote {
                    at: [side * X, Y, Z + 0.02],
                    color: hsv((e * 0.5 + 0.85 + f * 0.3 + t * 0.1) % 1.0, 0.8, 1.3),
                    alpha: smooth(0.0, 0.1, f) * (1.0 - f) * 0.9,
                    size: 0.02 + 0.11 * f,
                    cell: Form::Ring,
                    turn: 0.0,
                }
            }
            Light::Hypno => {
                let k = (j - 3.0) / (MANY - 3) as f64;
                let a = k * 9.0 + t * 8.0 * side;
                let r = 0.006 + 0.034 * k;
                Mote {
                    at: [side * X + a.cos() * r, Y + a.sin() * r * 0.85, Z + 0.02],
                    color: hsv((0.85 + k * 0.4 + e * 0.5) % 1.0, 0.6, 1.9),
                    alpha: 0.9,
                    size: 0.014,
                    cell: Form::Dot,
                    turn: 0.0,
                }
            }
        })
    }
}
