//! Searing Embers, Ghostfire and Sunbeams.

use super::{Bit, Crown, Form, PI, Start, TAU, mix, read, smooth};
use crate::cloud::{mix3, times};

/// Blobs or, with a `tongue`, licking flames.
struct Flame {
    tongue: bool,
}

impl Crown {
    /// A hot bed of blobs with licking tongues, a glow at the root, and sparks that ride the heat up.
    pub(super) fn embers(&mut self, dt: f64, share: f64) {
        let t = self.t;
        let spark = Start { y: -0.02, up: [0.42, 0.36], life: [0.7, 0.6], takes: 0.5 };
        self.each(share, |c, b| match b.role {
            0 => {
                let n = b.n as f64;
                let k = 0.85 + 0.15 * (t * 17.0 + n * 3.0).sin();
                let at = c.spot([0.0, -0.02 + n * 0.035, 0.0]);
                c.put(at, times([0.75, 0.26, 0.04], k), 1.0, 0.2 - n * 0.07, Form::Glow, 0.0);
            }
            1 | 2 => c.flame(b, dt, Flame { tongue: b.role == 2 }),
            _ => {
                c.lives(b, dt, |c, b, midway| c.rise(b, 0.09, &spark, midway));
                let drag = (-1.4 * dt).exp();
                b.vel[0] = b.vel[0] * drag + (t * 4.3 + b.seed * 40.0).sin() * 0.9 * dt;
                b.vel[2] = b.vel[2] * drag + (t * 3.7 + b.seed * 33.0).cos() * 0.9 * dt;
                b.vel[1] += 0.08 * dt;
                b.fly(dt);
                let f = b.gone();
                let alpha = (f * 10.0).min(1.0) * (1.0 - f) * (0.6 + 0.4 * (t * 31.0 + b.seed * 70.0).sin());
                c.put(b.at, mix3([2.3, 1.6, 0.7], [1.3, 0.4, 0.05], f), alpha, 0.026, Form::Dot, 0.0);
            }
        });
    }

    /// Rises, sways the more the higher it is, and cools.
    fn flame(&mut self, b: &mut Bit, dt: f64, Flame { tongue }: Flame) {
        let (t, fire) = (self.t, &read().head.fire);
        let begin = Start {
            y: -0.035,
            up: [if tongue { 0.36 } else { 0.3 }, 0.16],
            life: [if tongue { 0.26 * fire.tongue } else { 0.32 }, 0.2],
            takes: 0.6,
        };
        let radius = 0.07 * if tongue { 0.7 } else { 1.0 };
        self.lives(b, dt, |c, b, midway| c.rise(b, radius, &begin, midway));
        let high = (b.at[1] - self.at[1] + 0.05).max(0.0);
        b.vel[1] += 0.35 * dt;
        let wave = (t * 7.0 + b.seed * 31.0 + high * fire.wave).sin();
        b.at[0] += (b.vel[0] + wave * 0.22 * high * 4.0) * dt;
        b.at[2] += (b.vel[2] + (t * 6.0 + b.seed * 27.0 + high * fire.wave).cos() * 0.22 * high * 4.0) * dt;
        b.at[1] += b.vel[1] * dt;
        let f = b.gone();
        let [hot, warm, cool] = std::array::from_fn(|i| [fire.c[i * 3], fire.c[i * 3 + 1], fire.c[i * 3 + 2]]);
        let color = if f < 0.4 { mix3(hot, warm, f / 0.4) } else { mix3(warm, cool, (f - 0.4) / 0.6) };
        let flicker = 0.85 + 0.15 * (t * 29.0 + b.seed * 50.0).sin();
        let alpha = (f * 6.0).min(1.0) * (1.0 - f).max(0.0).powf(1.3) * flicker * if tongue { 0.9 } else { 0.72 };
        if tongue {
            self.put(b.at, color, alpha, mix(0.14, 0.08, f) * fire.tongue, Form::Flame, wave * 0.18);
        } else {
            self.put(b.at, color, alpha, mix(0.09, 0.028, f) * fire.scale, Form::Glow, 0.0);
        }
    }

    /// Cold tendrils that well up, curl over and come down again around the crown.
    pub(super) fn ghostfire(&mut self, dt: f64, share: f64) {
        let t = self.t;
        let [strips, long] = self.head.strips;
        // Cold light jumps, it does not shimmer.
        if t >= self.flick[1] {
            self.flick[1] = t + 0.05 + self.dice.roll() * 0.12;
            let dips = self.dice.roll() < 0.18;
            self.flick[0] = if dips { 0.5 + self.dice.roll() * 0.2 } else { 0.85 + self.dice.roll() * 0.15 };
        }
        let light = self.flick[0];
        let shown = (strips as f64 * (share + 0.3).min(1.0)).round().max(3.0) as usize;
        for k in 0..shown {
            let n = k as f64;
            let from = n / strips as f64 * TAU + t * 0.35 + (t * 0.7 + n * 2.1).sin() * 0.25;
            let reach = 0.85 + 0.15 * (t * 0.9 + n * 1.3).sin();
            for j in 0..long {
                let s = j as f64 / (long - 1) as f64;
                let strays = 0.018 * (t * 2.3 + s * 6.0 + n * 1.7).sin();
                let r = 0.025 + 0.19 * s * reach + strays;
                let high = 0.3 * (PI * 0.9 * s).sin() * reach - 0.04 * s * s;
                let flow = 0.55 + 0.45 * (s * 9.0 - t * 4.5 + n).sin();
                let fade = (1.0 - s).powf(0.8) * light * flow;
                let at = self.around(from + s * 1.7, r, high);
                self.knot(k, at, times([0.35, 1.35, 1.2], fade * 1.9), 0.004 + 0.02 * (1.0 - s).powf(0.7));
            }
        }
        let soul = Start { y: 0.05, up: [0.14, 0.1], life: [0.8, 0.5], takes: 0.25 };
        self.each(share, |c, b| {
            if b.role == 0 {
                let n = b.n as f64;
                let at = c.spot([0.0, n * 0.03, 0.0]);
                return c.put(at, times([0.05, 0.55, 0.5], light), 1.0, 0.15 - n * 0.07, Form::Glow, 0.0);
            }
            c.lives(b, dt, |c, b, midway| c.rise(b, 0.1, &soul, midway));
            b.at[0] += (b.vel[0] + (t * 3.0 + b.seed * 60.0).sin() * 0.05) * dt;
            b.at[2] += (b.vel[2] + (t * 2.6 + b.seed * 50.0).cos() * 0.05) * dt;
            b.at[1] += b.vel[1] * dt;
            let f = b.gone();
            c.put(b.at, times([0.8, 1.8, 1.6], light), (f * 6.0).min(1.0) * (1.0 - f), 0.022, Form::Dot, 0.0);
        });
    }

    /// A small sun with long and short rays, which always faces us.
    pub(super) fn sunbeams(&mut self, dt: f64, share: f64) {
        let t = self.t;
        let [rays, long] = self.head.strips;
        let sun = self.spot([0.0, 0.16, 0.0]);
        let [x, z] = self.to_eye(sun);
        let right = [z, -x];
        let on_disc = |way: f64, r: f64| {
            let (dx, dy) = (way.cos(), way.sin());
            [sun[0] + right[0] * dx * r, sun[1] + dy * r, sun[2] + right[1] * dx * r]
        };
        let breath = 0.88 + 0.12 * (t * 1.7).sin();
        let way = |k: usize| k as f64 / rays as f64 * TAU + t * 0.22;
        let pulse = |k: usize| 0.85 + 0.15 * (t * 2.1 + k as f64 * 2.3).sin();
        for k in 0..rays {
            let is_long = k % 2 == 0;
            if !is_long && share < 0.5 {
                continue;
            }
            let reach = if is_long { 0.27 } else { 0.16 } * pulse(k) * breath;
            // Those that point into the hat are faint.
            let dim = 0.3 + 0.7 * smooth(-0.95, 0.15, way(k).sin());
            for j in 0..long {
                let u = j as f64 / (long - 1) as f64;
                let fade = (1.0 - u).powf(1.25) * dim * if is_long { 1.5 } else { 1.05 };
                let color = times(mix3([2.0, 1.6, 0.9], [1.6, 0.75, 0.14], u), fade);
                self.knot(k, on_disc(way(k), 0.05 + u * (reach - 0.05)), color, 0.018 * (1.0 - 0.78 * u));
            }
        }
        let dust = Start { y: 0.03, up: [0.06, 0.08], life: [1.2, 0.7], takes: 0.8 };
        self.each(share, |c, b| match b.role {
            0 => {
                let k = 0.85 + 0.15 * (t * 2.6).sin();
                match b.n {
                    0 => c.put(sun, times([0.55, 0.34, 0.08], k), 1.0, 0.3, Form::Glow, 0.0),
                    1 => c.put(sun, [1.9, 1.2, 0.35], 0.85, 0.16 + 0.012 * (t * 3.0).sin(), Form::Ring, t * 0.4),
                    _ => c.put(sun, [2.4, 2.1, 1.5], 1.0, 0.1 * k, Form::Star, t * 0.5),
                }
            }
            1 => {
                c.lives(b, dt, |c, b, midway| c.rise(b, 0.15, &dust, midway));
                b.fly(dt);
                let f = b.gone();
                let alpha = (f * 6.0).min(1.0) * (1.0 - f) * (0.6 + 0.4 * (t * 9.0 + b.seed * 40.0).sin());
                c.put(b.at, [1.9, 1.45, 0.55], alpha, 0.02, Form::Dot, 0.0);
            }
            _ => {
                // On the tips of the long ones.
                let k = (b.n * 2 + 2) % rays;
                let beat = (t * 2.2 + b.seed * 20.0).sin().max(0.0).powi(6);
                let at = on_disc(way(k), 0.27 * pulse(k) * breath);
                c.put(at, [2.4, 2.0, 1.2], beat, 0.09 * (0.3 + 0.7 * beat), Form::Star, t + b.seed * 5.0);
            }
        });
    }
}
