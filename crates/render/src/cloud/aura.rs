//! An unusual taunt: the effect around all of somebody for as long as the taunt goes on. A ring of
//! light on the ground, and particles that rise, fall or turn around them.

use serde::Deserialize;

use super::{Cloud, Dice, Form, GOLDEN, Mood, P3, PI, TAU, flash, hash, hsv, mix, mix3, read, smooth, times};

const HIGH: f64 = 2.05;
const WIDE: f64 = 0.8;
const MANY: usize = 56;
/// However long the taunt is.
const LONGEST: f64 = 6.0;
const RING: f64 = 0.72;
const ARCS: usize = 3;
const AROUND: usize = 40;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Rise,
    Fall,
    Swirl,
    Inward,
    Wander,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) struct Style {
    mode: Mode,
    cell: Form,
    size: f64,
    /// At its birth and at its end.
    hot: P3,
    cool: P3,
    ring: P3,
    /// Rings that climb up the body.
    rings: usize,
    arcs: bool,
    rate: f64,
    turns: f64,
    occlude: f64,
    /// In all colours.
    #[serde(default)]
    hue: bool,
    /// Noughts and ones.
    #[serde(default)]
    bits: bool,
    #[serde(default)]
    spin: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Aura {
    style: &'static Style,
    pub cloud: Cloud,
    dice: Dice,
    t: f64,
    /// 0 to 1, as it comes and goes.
    there: f64,
    left: f64,
    next: [f64; ARCS],
    flick: [f64; ARCS],
    path: [[P3; 10]; ARCS],
    pub at: P3,
}

impl Aura {
    pub fn new(which: u8, mut dice: Dice) -> Aura {
        let all = &read().head.crowns;
        Aura {
            style: &all[usize::from(which) % all.len()].aura,
            cloud: Cloud::new(MANY, [3 + ARCS, AROUND]),
            t: 0.0,
            there: 0.0,
            left: 0.0,
            next: std::array::from_fn(|_| dice.roll() * 0.1),
            flick: [0.0; ARCS],
            path: [[[0.0; 3]; 10]; ARCS],
            at: [0.0; 3],
            dice,
        }
    }

    pub fn start(&mut self, seconds: f64) {
        self.left = seconds.clamp(0.5, LONGEST);
    }

    pub fn light(metre: f64) -> [f64; 3] {
        [
            0.55 + 0.45 * smooth(6.0, 40.0, metre),
            1.0 + 1.3 * smooth(8.0, 60.0, metre),
            0.8 * (1.0 - smooth(15.0, 60.0, metre)),
        ]
    }

    pub fn covers(&self) -> f64 {
        self.style.occlude
    }

    /// `metre`: how many pixels one covers.
    pub fn step(&mut self, feet: P3, metre: f64, mood: Mood, dt: f64) {
        let dt = dt.clamp(0.0, 0.1);
        self.cloud.clear();
        self.left -= dt;
        let on = self.left > 0.0;
        self.there += (f64::from(u8::from(on)) - self.there) * (1.0 - (-if on { 9.0 } else { 6.0 } * dt).exp());
        if !on && self.there < 0.004 {
            self.there = 0.0;
            return;
        }
        self.at = feet;
        self.t += dt * if mood.calm { 0.6 } else { 1.0 };
        self.rings();
        if self.style.arcs && !mood.calm {
            self.arcs(if mood.low { 2 } else { ARCS }, dt);
        }
        let mut share = match metre {
            40.0.. => 1.0,
            15.0.. => mix(0.5, 1.0, (metre - 15.0) / 25.0),
            _ => 0.35,
        };
        share *= if mood.low { 0.5 } else { 1.0 } * if mood.calm { 0.6 } else { 1.0 };
        for i in (0..MANY).filter(|i| (*i as f64 * GOLDEN).fract() < share) {
            self.particle(i as f64, mood.calm);
        }
    }

    fn on_floor(&self, [x, y, z]: P3) -> P3 {
        [self.at[0] + x, self.at[1] + y, self.at[2] + z]
    }

    fn rings(&mut self) {
        let (s, t, there) = (self.style, self.t, self.there);
        let last = (AROUND - 1) as f64;
        for j in 0..AROUND {
            let a = j as f64 / last * TAU;
            let k = there * (0.6 + 0.4 * (a - t * 1.6).cos()) * (1.3 + 0.2 * (t * 3.0).sin());
            let color = if s.hue { hsv((a / TAU + t * 0.15) % 1.0, 0.85, 1.4) } else { s.ring };
            let at = self.on_floor([a.cos() * RING, 0.03, a.sin() * RING]);
            self.cloud.strips.push(0, at, times(color, k), 0.02);
        }
        for ring in 0..s.rings {
            let n = ring as f64;
            let f = (t * 0.45 + n * 0.5) % 1.0;
            let (y, r) = (0.1 + f * (HIGH - 0.15), RING * (0.75 - 0.15 * f));
            for j in 0..AROUND {
                let a = j as f64 / last * TAU + n;
                let color = if s.hue { hsv((a / TAU + t * 0.2) % 1.0, 0.85, 1.3) } else { s.ring };
                let at = self.on_floor([a.cos() * r, y, a.sin() * r]);
                self.cloud.strips.push(1 + ring, at, times(color, there * (PI * f).sin() * 0.9), 0.014);
            }
        }
    }

    /// Flashes from the ring up the body.
    fn arcs(&mut self, many: usize, dt: f64) {
        for k in 0..many {
            self.next[k] -= dt;
            if self.next[k] <= 0.0 {
                let d = &mut self.dice;
                self.next[k] = 0.05 + d.roll() * 0.06;
                let a = d.roll() * TAU;
                let x = a.cos() * RING * (0.4 + d.roll() * 0.5);
                let z = a.sin() * RING * (0.4 + d.roll() * 0.5);
                let end = [x, 0.6 + d.roll() * 1.4, z];
                flash(&mut self.path[k], [a.cos() * RING, 0.03, a.sin() * RING], end, 0.16, d);
                self.flick[k] = if d.roll() < 0.3 { 0.0 } else { 0.7 + d.roll() * 0.3 };
            }
            let light = self.flick[k] * self.there;
            if light <= 0.0 {
                continue;
            }
            for (j, at) in self.path[k].into_iter().enumerate() {
                let u = j as f64 / 9.0;
                let color = times(self.style.ring, 1.6 * light * (1.0 - u * 0.4));
                let at = self.on_floor(at);
                self.cloud.strips.push(3 + k, at, color, mix(0.02, 0.008, u));
            }
        }
    }

    fn particle(&mut self, n: f64, calm: bool) {
        let (s, t) = (self.style, self.t);
        let [s0, s1, s2, s3, s4, s5]: [f64; 6] = std::array::from_fn(|k| hash(n * 7.31 + k as f64 * 3.7 + 0.5));
        let rate = s.rate * if calm { 0.7 } else { 1.0 };
        // Where it is, how much of it is there, and how far it is on its way.
        let (at, alpha, f) = match s.mode {
            Mode::Rise | Mode::Fall => {
                let f = (t * rate * (0.8 + 0.4 * s1) + s0) % 1.0;
                let a = s2 * TAU + f * s.turns * TAU;
                let r = WIDE * (0.35 + 0.65 * s3) * (1.0 - 0.25 * f);
                let way = f * HIGH * (0.75 + 0.25 * s4);
                let falls = s.mode == Mode::Fall;
                let y = if falls { HIGH - way } else { 0.05 + way };
                let sways = if falls { (t * 1.7 + s5 * 30.0).sin() * 0.05 } else { 0.0 };
                ([a.cos() * r + sways, y, a.sin() * r], smooth(0.0, 0.12, f) * (1.0 - smooth(0.68, 1.0, f)), f)
            }
            Mode::Swirl => {
                let f = (t * rate * 0.22 + s0) % 1.0;
                let a = s2 * TAU + t * rate * if s5 > 0.5 { 1.6 } else { -1.3 } * s.turns;
                let r = WIDE * (0.55 + 0.45 * s3);
                let at = [a.cos() * r, 0.1 + f * (HIGH - 0.2), a.sin() * r];
                (at, smooth(0.0, 0.15, f) * (1.0 - smooth(0.75, 1.0, f)), f)
            }
            Mode::Inward => {
                let f = (t * rate * (0.8 + 0.4 * s1) + s0) % 1.0;
                let r = WIDE * 1.15 * (1.0 - f).powf(1.2) + 0.05;
                let a = s2 * TAU + f * f * 7.0 * s.turns;
                let at = [a.cos() * r, (0.1 + s4 * 1.5) * (1.0 - f * 0.7) + 0.05, a.sin() * r];
                (at, smooth(0.0, 0.12, f) * (1.0 - smooth(0.85, 1.0, f)), f)
            }
            Mode::Wander => {
                let a = t * (0.35 + 0.3 * s1) + s0 * TAU;
                let r = WIDE * (0.5 + 0.5 * s3);
                let y = 0.3 + HIGH * 0.8 * (0.5 + 0.5 * (t * 0.5 * (1.0 + s4) + s5 * TAU).sin());
                let on = (t * (0.4 + 0.2 * s1) + s4) % 1.0;
                let alpha = if on < 0.65 { (on / 0.65 * PI).sin().max(0.0).powf(1.1) } else { 0.05 };
                ([a.sin() * r, y, (a * 0.83 + s2 * 6.0).cos() * r], alpha, s0)
            }
        };
        let alpha = alpha * self.there;
        if alpha <= 0.003 {
            return;
        }
        let color = if s.hue {
            hsv((s0 + t * 0.2 + f * 0.5) % 1.0, 0.55, 1.35)
        } else {
            mix3(s.hot, s.cool, if s.mode == Mode::Wander { 0.0 } else { f })
        };
        let one = hash((t * 3.0 + s0 * 10.0).floor() + n * 7.1) > 0.5;
        let cell = match (s.bits, one) {
            (false, _) => s.cell,
            (true, true) => Form::One,
            (true, false) => Form::Zero,
        };
        let mut size = s.size * (0.7 + 0.6 * s5);
        if matches!(s.cell, Form::Flame | Form::Heart) {
            size *= 0.7 + 0.5 * smooth(0.0, 0.3, f) * (1.0 - 0.4 * f);
        }
        let flicker = if calm { 1.0 } else { 0.85 + 0.15 * (t * 29.0 + s1 * 50.0).sin() };
        let turn = if s.spin == 0.0 { 0.0 } else { t * s.spin + s2 * 6.0 };
        let at = self.on_floor(at);
        self.cloud.put(at, times(color, flicker), alpha * if calm { 0.8 } else { 1.0 }, size, cell, turn);
    }
}
