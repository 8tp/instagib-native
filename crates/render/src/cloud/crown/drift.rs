//! Lovestruck, Bubbling, Frostbite, Fireflies, Pocket Planet and Sakura Drift.

use super::{Bit, Crown, Form, P3, PI, Start, TAU, hash, read, smooth};
use crate::cloud::{hsv, mix3, times};

impl Crown {
    /// Hearts that float up, beat and burst; when calm they only fade.
    pub(super) fn hearts(&mut self, dt: f64, share: f64, calm: bool) {
        let t = self.t;
        let heart = Start { y: 0.0, up: [0.17, 0.08], life: [0.95, 0.35], takes: 0.29 };
        let mote = Start { y: 0.02, up: [0.1, 0.08], life: [1.0, 0.5], takes: 0.29 };
        self.each(share, |c, b| match b.role {
            0 => {
                let begin = |c: &mut Crown, b: &mut Bit, midway: bool| {
                    if !midway && !calm {
                        c.bursts(b.at, |c, b, n| {
                            let a = n / 5.0 * TAU + c.dice.roll() * 0.5;
                            let fast = 0.45 + c.dice.roll() * 0.25;
                            b.vel[0] = a.cos() * fast + c.vel[0] * 0.5;
                            b.vel[1] = a.sin() * fast * 0.8 + 0.1;
                            b.vel[2] = (c.dice.roll() - 0.5) * 0.3 + c.vel[2] * 0.5;
                            b.life = 0.24 + c.dice.roll() * 0.1;
                        });
                    }
                    c.rise(b, 0.1, &heart, midway);
                    b.own = (c.dice.roll() * 3.0).floor();
                };
                c.lives(b, dt, begin);
                c.carry(b);
                b.at[0] += (b.vel[0] + (b.age * 3.0 + b.seed * 6.0).sin() * 0.06) * dt;
                b.at[2] += (b.vel[2] + (b.age * 2.6 + b.seed * 5.0).cos() * 0.04) * dt;
                let drag = (-0.25 * dt).exp();
                b.vel[0] *= drag;
                b.vel[2] *= drag;
                b.at[1] += b.vel[1] * dt;
                let f = b.gone();
                let beat = 1.0 + 0.14 * (b.age * 8.0 + b.seed * 3.0).sin().max(0.0).powi(6);
                let pops = if calm { 0.0 } else { smooth(0.9, 1.0, f) };
                let size = 0.075 * smooth(0.0, 0.18, b.age) * beat * (1.0 + pops * 0.45);
                let alpha = if calm { 1.0 - smooth(0.7, 1.0, f) } else { 1.0 - pops * pops };
                let color = times(read().head.hearts[b.own as usize % 3], 1.5);
                c.put(b.at, color, alpha, size, Form::Heart, (b.age * 2.2 + b.seed * 5.0).sin() * 0.3);
            }
            1 => {
                if Crown::waits(b, dt) {
                    return;
                }
                b.vel = times(b.vel, (-3.0 * dt).exp());
                b.fly(dt);
                let f = b.gone();
                let turn = b.seed * 6.0 + t * 3.0;
                c.put(b.at, [2.3, 1.4, 1.9], 1.0 - f, 0.05 * (1.0 - 0.6 * f), Form::Star, turn);
            }
            _ => {
                c.lives(b, dt, |c, b, midway| c.rise(b, 0.12, &mote, midway));
                c.carry(b);
                b.fly(dt);
                let f = b.gone();
                c.put(b.at, [1.2, 0.35, 0.7], (f * 5.0).min(1.0) * (1.0 - f) * 0.8, 0.04, Form::Glow, 0.0);
            }
        });
    }

    /// Up to five that wait, as one bursts at `at`.
    fn bursts(&mut self, at: P3, set: impl Fn(&mut Crown, &mut Bit, f64)) {
        let mut n = 0.0;
        for i in 0..self.bits.len() {
            let mut b = self.bits[i];
            if n < 5.0 && b.role == 1 && b.on && b.age >= b.life {
                set(self, &mut b, n);
                (b.at, b.age) = (at, 0.0);
                self.bits[i] = b;
                n += 1.0;
            }
        }
    }

    /// Soap bubbles that lift off, wobble and burst into drops; when calm they only fade.
    pub(super) fn bubbles(&mut self, dt: f64, share: f64, calm: bool) {
        let t = self.t;
        let bubble = Start { y: 0.0, up: [0.14, 0.08], life: [1.5, 0.9], takes: 0.28 };
        self.each(share, |c, b| match b.role {
            0 => {
                let begin = |c: &mut Crown, b: &mut Bit, midway: bool| {
                    if !midway && !calm {
                        let hue = b.seed;
                        c.bursts(b.at, |c, b, n| {
                            let a = n / 5.0 * TAU + c.dice.roll() * 0.6;
                            let fast = 0.3 + c.dice.roll() * 0.3;
                            b.vel[0] = a.cos() * fast + c.vel[0] * 0.5;
                            b.vel[1] = 0.1 + c.dice.roll() * 0.25;
                            b.vel[2] = a.sin() * fast + c.vel[2] * 0.5;
                            b.life = 0.3 + c.dice.roll() * 0.15;
                            b.own = hue;
                        });
                    }
                    c.rise(b, 0.11, &bubble, midway);
                };
                c.lives(b, dt, begin);
                let drag = (-0.6 * dt).exp();
                b.vel[0] *= drag;
                b.vel[2] *= drag;
                c.carry(b);
                b.at[0] += (b.vel[0] + (b.age * 2.6 + b.seed * 30.0).sin() * 0.05) * dt;
                b.at[2] += (b.vel[2] + (b.age * 2.2 + b.seed * 25.0).cos() * 0.05) * dt;
                b.at[1] += b.vel[1] * dt;
                let f = b.gone();
                let pops = if calm { 0.0 } else { smooth(0.9, 1.0, f) };
                let wobbles = 1.0 + 0.06 * (b.age * 9.0 + b.seed * 20.0).sin();
                let size = (0.04 + 0.035 * b.seed) * smooth(0.0, 0.25, b.age) * wobbles * (1.0 + pops * 0.4);
                let alpha = if calm { 1.0 - smooth(0.75, 1.0, f) } else { 1.0 - pops };
                let color = hsv((b.seed + b.age * 0.3) % 1.0, 0.62, 1.3);
                c.put(b.at, color, alpha * 0.95, size, Form::Bubble, 0.0);
            }
            1 => {
                if Crown::waits(b, dt) {
                    return;
                }
                b.vel = times(b.vel, (-3.0 * dt).exp());
                b.vel[1] -= 1.2 * dt;
                b.fly(dt);
                let f = b.gone();
                c.put(b.at, hsv(b.own, 0.35, 2.0), 1.0 - f, 0.022 * (1.0 - 0.5 * f), Form::Dot, 0.0);
            }
            _ => {
                let n = b.n as f64;
                let at = c.around(n / 3.0 * TAU + t * 0.5, 0.08, 0.02);
                let k = 0.7 + 0.3 * (t * 2.3 + n * 2.0).sin();
                c.put(at, times([0.08, 0.34, 0.5], k), 0.9, 0.13, Form::Glow, 0.0);
            }
        });
    }

    /// A crown of uneven spikes of ice, shards that go around it, mist, and snow.
    pub(super) fn frostbite(&mut self, dt: f64, share: f64) {
        const R: f64 = 0.17;
        const SPIKES: f64 = 7.0;
        let t = self.t;
        let spin = t * 0.15;
        let long = self.head.strips[1];
        for j in 0..long {
            let u = j as f64 / (long - 1) as f64;
            let a = u * TAU + spin;
            let which = (u * SPIKES).floor().min(SPIKES - 1.0);
            let peak = 1.0 - ((u * SPIKES) % 1.0 * 2.0 - 1.0).abs();
            let high = -0.03 + peak.powf(1.1) * (0.06 + 0.12 * hash(which + 3.3));
            let at = self.around(a, R * (1.0 - 0.12 * peak), high);
            self.knot(0, at, times([0.5, 1.15, 1.9], 0.9 + peak), 0.012 - 0.005 * peak);
            let at = self.around(a, R, -0.035);
            self.knot(1, at, [0.35, 0.8, 1.3], 0.011);
        }
        let flake = Start { y: 0.3, up: [-0.1, -0.05], life: [2.0, 0.8], takes: 0.7 };
        self.each(share, |c, b| {
            let n = b.n as f64;
            match b.role {
                0 => {
                    let a = n / 6.0 * TAU + t * 0.9;
                    let at = c.around(a, 0.22, 0.1 + 0.05 * (a * 2.0 + t).sin());
                    let k = 0.6 + 0.4 * (a + t * 2.0).sin();
                    let color = [0.9 * k + 0.5, 1.5 * k + 0.5, 2.1 * k + 0.4];
                    c.put(at, color, 1.0, 0.075, Form::Diamond, a * 0.5 + (t + n).sin());
                }
                1 => {
                    c.lives(b, dt, |c, b, midway| c.rise(b, 0.15, &flake, midway));
                    b.at[0] += (b.vel[0] + (b.age * 1.8 + b.seed * 30.0).sin() * 0.04) * dt;
                    b.at[2] += (b.vel[2] + (b.age * 1.5 + b.seed * 20.0).cos() * 0.04) * dt;
                    b.at[1] += b.vel[1] * dt;
                    let f = b.gone();
                    let alpha = (f * 5.0).min(1.0) * (1.0 - smooth(0.7, 1.0, f));
                    c.put(b.at, [1.2, 1.55, 2.0], alpha, 0.035, Form::Snow, b.age * 1.3 + b.seed * 6.0);
                }
                2 => {
                    let at = c.around(n / 5.0 * TAU - t * 0.25, 0.1, 0.0);
                    c.put(at, [0.14, 0.32, 0.55], 0.9, 0.16, Form::Glow, 0.0);
                }
                _ => {
                    let beat = (t * 1.9 + b.seed * 20.0).sin();
                    if c.glint(b, beat, 1.0) {
                        let k = beat.powi(12);
                        let at = c.around(b.own * TAU + spin, R * 0.95, 0.05 + 0.08 * hash(n + 4.0));
                        c.put(at, [1.6, 2.2, 2.6], k, 0.1 * (0.3 + 0.7 * k), Form::Star, t + b.seed * 5.0);
                    }
                }
            }
        });
    }

    /// Warm lights in lazy loops, each of which goes on and off in its own time.
    pub(super) fn fireflies(&mut self, share: f64) {
        let t = self.t;
        self.each(share, |c, b| {
            let n = b.n as f64;
            if b.role == 2 {
                let a = n / 8.0 * TAU + t * 0.15 * (1.0 + hash(n));
                let at = c.around(a, 0.1 + 0.1 * hash(n + 2.0), 0.2 * hash(n + 5.0) + 0.02 * (t + n).sin());
                let k = 0.5 + 0.5 * (t * 2.0 + n * 3.0).sin();
                return c.put(at, [0.9, 1.1, 0.25], 0.5 * k, 0.016, Form::Dot, 0.0);
            }
            let w = 0.35 + 0.25 * hash(n + 1.1);
            let from = hash(n + 9.7) * TAU;
            let r = 0.12 + 0.11 * hash(n + 3.3);
            let y = 0.05 + 0.13 * (0.5 + 0.5 * (t * 0.55 * (1.0 + hash(n)) + from).sin()) + 0.03 * (t * 2.1 + n).sin();
            let on = (t * (0.42 + 0.2 * hash(n + 6.6)) + hash(n + 2.2)) % 1.0;
            let on = if on < 0.7 { (on / 0.7 * PI).sin().max(0.0).powf(1.1) } else { 0.0 };
            // The glow comes a little after the light.
            let a = t * w + from - if b.role == 0 { 0.0 } else { 0.25 * w };
            let at = c.spot([a.cos() * r + 0.04 * (t * 1.3 + from * 2.0).sin(), y, (a * 0.83 + from).sin() * r]);
            if b.role == 0 {
                let color = times([1.6, 2.2, 0.4], 0.2 + on);
                c.put(at, color, 0.4 + 0.6 * on, 0.026 + 0.012 * on, Form::Dot, 0.0);
            } else {
                let color = [0.5 * on + 0.03, 0.8 * on + 0.05, 0.1 * on];
                c.put(at, color, 1.0, 0.075 * (0.4 + 0.6 * on), Form::Glow, 0.0);
            }
        });
    }

    /// A small planet with a ring and a moon that goes around the head.
    pub(super) fn cosmic(&mut self, share: f64) {
        const BALL: f64 = 0.066;
        let t = self.t;
        let long = self.head.strips[1];
        let on_way = |c: &Crown, a: f64| c.around(a, 0.17, 0.1 + 0.035 * (a + 0.6).cos());
        let now = t * 1.1;
        let mid = on_way(self, now);
        let eye: P3 = std::array::from_fn(|i| self.seen.eye[i] - mid[i]);
        let far = eye.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        for j in 0..long {
            let u = j as f64 / (long - 1) as f64;
            let at = on_way(self, now - 0.42 - u * (TAU - 0.84));
            self.knot(0, at, times([0.5, 0.75, 1.5], 0.35 + 0.65 * (1.0 - u) * (1.0 - u)), 0.007);
            let (x, z) = ((u * TAU).cos() * BALL * 1.75, (u * TAU).sin() * BALL * 1.75);
            let y = 0.42 * x - 0.2 * z;
            // The half of the ring that is behind the ball.
            let ahead = (x * eye[0] + y * eye[1] + z * eye[2]) / far;
            let beside = x * x + y * y + z * z - ahead * ahead;
            let hidden = ahead < 0.0 && beside < BALL * BALL * 0.85;
            let wide = if hidden { 0.0 } else { 0.02 };
            self.knot(1, [mid[0] + x, mid[1] + y, mid[2] + z], [1.5, 1.15, 0.55], wide);
        }
        self.put_dark(mid, [1.35, 0.5, 0.3], 1.0, BALL * 2.0 * 64.0 / 54.0, Form::Planet, 0.0);
        let a = t * 3.1;
        let moon = [mid[0] + a.cos() * 0.15, mid[1] + 0.05 * (a + 1.0).sin(), mid[2] + a.sin() * 0.15];
        self.put_dark(moon, [0.85, 0.95, 1.2], 1.0, 0.042, Form::Planet, 0.0);
        self.each(share, |c, b| {
            if b.role == 0 {
                return c.put(mid, [0.35, 0.12, 0.1], 0.35, 0.24, Form::Glow, 0.0);
            }
            let n = b.n as f64;
            let at = c.around(hash(n * 2.3) * TAU + t * 0.1, 0.2, hash(n * 4.1) * 0.26);
            let k = (0.5 + 0.5 * (t * 4.0 + n * 5.0).sin()).powi(3);
            c.put(at, [1.5, 1.7, 2.2], 0.25 + 0.75 * k, 0.03 + 0.03 * k, Form::Star, n);
        });
    }

    /// Petals that flutter down from above the crown and are gone before they reach the face.
    pub(super) fn sakura(&mut self, dt: f64, share: f64) {
        let t = self.t;
        let petal = Start { y: 0.3, up: [-0.13, -0.05], life: [1.6, 0.6], takes: 0.18 };
        self.each(share, |c, b| {
            let n = b.n as f64;
            match b.role {
                0 => {
                    c.lives(b, dt, |c, b, midway| c.rise(b, 0.15, &petal, midway));
                    c.carry(b);
                    let sways = (b.age * 2.4 + b.seed * 30.0).sin();
                    b.at[0] += (b.vel[0] * 1.6 + sways * 0.07) * dt;
                    b.at[2] += (b.vel[2] * 1.6 + (b.age * 2.0 + b.seed * 20.0).cos() * 0.07) * dt;
                    b.at[1] += (b.vel[1] + 0.03 * sways) * dt;
                    let f = b.gone();
                    let size = 0.072 * (0.55 + 0.45 * (b.age * 3.3 + b.seed * 9.0).cos().abs());
                    let color = mix3([1.35, 0.5, 0.7], [1.6, 0.85, 0.95], hash(n * 1.9));
                    let alpha = (f * 6.0).min(1.0) * (1.0 - smooth(0.6, 1.0, f));
                    c.put(b.at, color, alpha, size, Form::Petal, b.age * 2.2 + b.seed * 6.0);
                }
                1 => {
                    let at = c.around(n / 3.0 * TAU + t * 0.3, 0.07, 0.17);
                    let k = 0.75 + 0.25 * (t * 1.4 + n * 2.0).sin();
                    c.put(at, times([0.3, 0.09, 0.16], k), 1.0, 0.15, Form::Glow, 0.0);
                }
                _ => {
                    let beat = (t * 1.8 + b.seed * 20.0).sin();
                    if c.glint(b, beat, TAU) {
                        let k = beat.powi(10);
                        let at = c.around(b.own, 0.13, 0.08 + 0.15 * hash(n + 2.0));
                        c.put(at, [2.2, 1.5, 1.8], k, 0.08 * (0.3 + 0.7 * k), Form::Star, t + b.seed * 5.0);
                    }
                }
            }
        });
    }
}
