//! Storm Cloud, Plasma Arcs, Void Rift and Thunderhead.

use super::{Bit, Crown, Form, P3, TAU, hash, mix, smooth};
use crate::cloud::{flash, mix3, times};

impl Crown {
    /// A dark cloud with rain, and now and then a flash that lights it from within.
    pub(super) fn storm(&mut self, dt: f64, share: f64, calm: bool) {
        let t = self.t;
        let light = if calm { 0.0 } else { self.strikes(dt) };
        let within = if calm { 0.12 + 0.08 * (t * 1.4).sin() } else { light }.max(0.1);
        let puffs = self.head.dark;
        for i in 0..puffs {
            let n = i as f64;
            let seed = hash(n + 3.1);
            let a = n * 2.39996 + seed;
            let r = 0.03 + 0.085 * ((n + 0.5) / puffs as f64).sqrt();
            let top = hash(n + 9.7);
            let at = self.spot([
                a.cos() * r * 1.15 + (t * 0.7 + n).sin() * 0.012,
                0.14 + (top - 0.5) * 0.045 + (t * 0.9 + n * 2.1).sin() * 0.006,
                a.sin() * r * 0.9 + (t * 0.6 + n * 1.7).cos() * 0.01,
            ]);
            // The top has more light from above, the bottom more of the flash.
            let shade = 0.55 + 0.45 * top;
            let lit = within * (0.55 + 0.45 * (1.0 - top)) * 0.7;
            let dark = [0.12 * shade + 0.04, 0.13 * shade + 0.045, 0.17 * shade + 0.06];
            let color = mix3(dark, [0.55, 0.62, 0.88], lit);
            self.put_dark(at, color, 0.94, 0.085 + 0.035 * hash(n + 1.3), Form::Puff, seed * TAU + t * 0.12);
        }
        self.each(share, |c, b| {
            if b.role == 0 {
                c.lives(b, dt, Crown::rain);
                b.fly(dt);
                return c.put(b.at, [0.55, 0.75, 1.1], 0.8 * (1.0 - b.gone()), 0.07, Form::Streak, 0.0);
            }
            let at = c.spot([(b.n as f64 - 1.0) * 0.05, 0.13, 0.0]);
            c.put(at, times([0.5, 0.62, 1.0], within * 2.2), 1.0, 0.17, Form::Glow, 0.0);
        });
        if light > 0.05 && self.strike.age < 0.18 {
            let k = light * 2.6;
            for j in 0..9 {
                let at = self.spot(self.bolts.path[0][j]);
                self.knot(0, at, times([0.8, 0.88, 1.0], k), 0.011 * (1.0 - j as f64 * 0.05));
            }
            for j in 0..if self.strike.forked { 6 } else { 0 } {
                let at = self.spot(self.bolts.fork[0][j]);
                self.knot(1, at, times([0.7, 0.8, 1.0], k * 0.7), 0.007);
            }
        }
    }

    /// When it flashes, and how bright: each one twice, the second time along another way.
    fn strikes(&mut self, dt: f64) -> f64 {
        self.strike.age += dt;
        self.strike.next -= dt;
        if self.strike.next <= 0.0 {
            self.strike.next = 0.8 + self.dice.roll() * 1.8;
            (self.strike.age, self.strike.again) = (0.0, false);
            self.strike.forked = self.dice.roll() < 0.6;
            self.bolt();
        }
        let age = self.strike.age;
        if (0.075..0.18).contains(&age) && !self.strike.again {
            self.strike.again = true;
            self.bolt();
        }
        match age {
            ..0.045 => 1.0,
            ..0.075 => 0.12,
            ..0.18 => 0.9 * (1.0 - (age - 0.075) / 0.105),
            _ => 0.0,
        }
    }

    fn bolt(&mut self) {
        let d = &mut self.dice;
        let (sx, sz) = ((d.roll() - 0.5) * 0.1, (d.roll() - 0.5) * 0.08);
        let end = if d.roll() < 0.35 {
            let side = if d.roll() < 0.5 { -1.0 } else { 1.0 };
            [side * (0.14 + d.roll() * 0.06), (d.roll() - 0.5) * 0.2]
        } else {
            [(d.roll() - 0.5) * 0.06, (d.roll() - 0.5) * 0.06]
        };
        flash(&mut self.bolts.path[0][..9], [sx, 0.11, sz], [end[0], -0.06, end[1]], 0.035, d);
        let [x, y, z] = self.bolts.path[0][3 + (d.roll() * 3.0) as usize];
        let end = [x + (d.roll() - 0.5) * 0.22, y - 0.07, z + (d.roll() - 0.5) * 0.16];
        flash(&mut self.bolts.fork[0], [x, y, z], end, 0.02, d);
    }

    /// It falls as the cloud goes.
    fn rain(&mut self, b: &mut Bit, midway: bool) {
        let (x, z) = ((self.dice.roll() - 0.5) * 0.19, (self.dice.roll() - 0.5) * 0.14);
        b.at = self.spot([x, 0.11, z]);
        b.vel = [self.vel[0] * 0.9, -1.3 - self.dice.roll() * 0.3 + self.vel[1] * 0.9, self.vel[2] * 0.9];
        b.life = 0.16 + self.dice.roll() * 0.12;
        self.midway(b, midway);
    }

    /// A ball of plasma: a core in two jittering shells, and arcs that leap off it and spray sparks
    /// where they land.
    pub(super) fn plasma(&mut self, dt: f64, share: f64, calm: bool) {
        const Y: f64 = 0.05;
        const R: f64 = 0.075;
        let t = self.t;
        let arcs = (4.0 * (share + 0.2).min(1.0)).round().max(2.0) as usize;
        let mut free = 0;
        for k in 0..4 {
            self.bolts.left[k] -= dt;
            self.bolts.next[k] -= dt;
            if self.bolts.left[k] <= 0.0 {
                let a = self.dice.roll() * TAU;
                let y = -0.5 + self.dice.roll() * 1.05;
                let level = (1.0 - y * y).max(0.0).sqrt();
                let far = 0.19 + self.dice.roll() * 0.08;
                let way = [a.cos() * level, y, a.sin() * level];
                let at = |r: f64| [way[0] * r, Y + way[1] * r, way[2] * r];
                (self.bolts.to[k], self.bolts.from[k]) = (at(far), at(R));
                let roll = self.dice.roll();
                self.bolts.left[k] = if calm { 0.45 + roll * 0.4 } else { 0.1 + roll * 0.2 };
                self.bolts.next[k] = 0.0;
                if !calm && k < arcs {
                    let lands = self.spot(self.bolts.to[k]);
                    for _ in 0..4 {
                        let waits = |b: &Bit| b.role == 2 && b.on && b.age >= b.life;
                        let Some(i) = (free..self.bits.len()).find(|i| waits(&self.bits[*i])) else { break };
                        free = i + 1;
                        let mut b = self.bits[i];
                        self.burst(&mut b, lands, [0.5, 0.6]);
                        self.bits[i] = b;
                    }
                }
            }
            if self.bolts.next[k] <= 0.0 {
                self.bolts.next[k] = if calm { 0.12 } else { 1.0 / 28.0 };
                self.bolts.flick[k] = if calm { 0.8 } else { 0.7 + self.dice.roll() * 0.3 };
                let (bolts, d) = (&mut self.bolts, &mut self.dice);
                flash(&mut bolts.path[k], bolts.from[k], bolts.to[k], 0.034, d);
                let from = bolts.path[k][4 + (d.roll() * 3.0) as usize];
                let end = from.map(|v| v + (d.roll() - 0.5) * 0.15);
                flash(&mut bolts.fork[k], from, end, 0.02, d);
            }
            if k >= arcs {
                continue;
            }
            let light = self.bolts.flick[k];
            for j in 0..10 {
                let at = self.spot(self.bolts.path[k][j]);
                self.knot(k, at, times([0.6, 0.3, 1.0], 2.4 * light), mix(0.017, 0.007, j as f64 / 9.0));
            }
            for j in 0..6 {
                let u = j as f64 / 5.0;
                let at = self.spot(self.bolts.fork[k][j]);
                self.knot(4 + k, at, times([0.5, 0.25, 1.0], 1.8 * light * (1.0 - u * 0.5)), mix(0.009, 0.004, u));
            }
        }
        self.shells(calm, [Y, R]);
        let pulse = 0.8 + 0.2 * (t * 23.0).sin() * if calm { 0.2 } else { 1.0 };
        self.each(share, |c, b| match b.role {
            0 => {
                let at = c.spot([0.0, Y, 0.0]);
                match b.n {
                    0 => c.put(at, times([0.55, 0.3, 1.0], pulse), 1.0, 0.19, Form::Glow, 0.0),
                    1 => c.put(at, [2.0, 1.8, 2.4], pulse, 0.06, Form::Dot, 0.0),
                    _ => c.put(at, [1.3, 0.8, 2.2], 0.8 * pulse, 0.12, Form::Star, t * 1.3),
                }
            }
            1 if b.n < arcs => {
                let at = c.spot(c.bolts.to[b.n]);
                c.put(at, [1.2, 0.9, 1.9], c.bolts.flick[b.n], 0.06, Form::Glow, 0.0);
            }
            1 => {}
            _ => {
                if !Crown::waits(b, dt) {
                    c.sparkles(b, dt, [1.9, 1.6, 2.4]);
                }
            }
        });
    }

    /// One of a burst, which falls.
    fn sparkles(&mut self, b: &mut Bit, dt: f64, color: P3) {
        b.vel[1] -= 2.0 * dt;
        b.fly(dt);
        self.put(b.at, color, 1.0 - b.gone(), 0.018, Form::Dot, 0.0);
    }

    fn shells(&mut self, calm: bool, [y, radius]: [f64; 2]) {
        let t = self.t;
        let long = self.head.strips[1];
        for s in 0..2 {
            let n = s as f64;
            let (tilt, way) = (0.9 + 0.5 * n, t * if s == 0 { 2.3 } else { -1.7 });
            let [nx, ny, nz] = [tilt.sin() * way.cos(), tilt.cos(), tilt.sin() * way.sin()];
            let level = nx.hypot(nz);
            let (ux, uz) = (-nz / level, nx / level);
            let v = [ny * uz, nz * ux - nx * uz, -ny * ux];
            let light = if calm { 0.7 } else { 0.6 + 0.4 * (t * 31.0 + n * 2.0).sin() };
            for j in 0..long {
                let a = j as f64 / (long - 1) as f64 * TAU;
                let r = radius * (1.0 + if calm { 0.05 } else { 0.14 } * (a * 6.0 + t * 11.0 + n).sin());
                let (c, s1) = (a.cos() * r, a.sin() * r);
                let at = self.spot([ux * c + v[0] * s1, y + v[1] * s1, uz * c + v[2] * s1]);
                self.knot(8 + s, at, times([0.55, 0.3, 1.0], 1.8 * light), 0.006);
            }
        }
    }

    /// A dark hole in a burning ring which faces us, cracks that run off its edge, and motes that it
    /// swallows.
    pub(super) fn voidrift(&mut self, dt: f64, share: f64, calm: bool) {
        let t = self.t;
        let long = self.head.strips[1];
        let mid = self.spot([0.0, 0.16, 0.0]);
        let [nx, nz] = self.to_eye(mid);
        // Across the hole, up, and out of it.
        let on = |x: f64, y: f64, out: f64| [mid[0] + nz * x + nx * out, mid[1] + y, mid[2] - nx * x + nz * out];
        let radius = 0.085 * (1.0 + 0.04 * (t * 3.1).sin());
        for i in 0..self.head.dark {
            let n = i as f64;
            let a = n * 2.1 + t * 0.6;
            let off = if i == 0 { 0.0 } else { 0.025 };
            let at = on(a.cos() * off, a.sin() * off, 0.0);
            self.put_dark(at, [0.004, 0.002, 0.012], 0.97, 0.16 - n * 0.01, Form::Puff, a);
        }
        let hot = |a: f64| (a - t * 1.6).cos().max(0.0).powi(3);
        for j in 0..long {
            let a = j as f64 / (long - 1) as f64 * TAU;
            let (c, s) = (a.cos(), a.sin());
            let w = 0.5 + 0.5 * (a * 2.0 + t).sin();
            let at = on(c * radius, s * radius, 0.012 * (a * 3.0 + t * 2.0).sin());
            let color = times(mix3([1.7, 0.55, 0.1], [0.75, 0.2, 1.7], w), 1.0 + 1.2 * hot(a));
            self.knot(0, at, color, 0.014 * (0.8 + 0.5 * hot(a)));
            let wide = radius * (1.5 + 0.06 * (a * 4.0 - t * 1.5).sin());
            let g = 0.35 + 0.65 * (0.5 + 0.5 * (a * 3.0 - t * 2.0).sin()).powi(2);
            self.knot(1, on(c * wide, s * wide, 0.0), times([0.4, 0.12, 0.9], g), 0.006);
        }
        for k in 0..2 {
            let (bolts, d) = (&mut self.bolts, &mut self.dice);
            bolts.next[k] -= dt;
            if bolts.next[k] <= 0.0 {
                bolts.next[k] = if calm { 0.35 } else { 0.06 + d.roll() * 0.06 };
                if bolts.left[k] <= 0.0 {
                    bolts.left[k] = 0.5 + d.roll() * 0.5;
                    bolts.way[k][0] = d.roll() * TAU;
                }
                let a = bolts.way[k][0];
                let (x, y) = (radius * (2.0 + d.roll() * 0.5), radius * (2.0 + d.roll() * 0.5));
                let end = [a.cos() * x, a.sin() * y, (d.roll() - 0.5) * 0.05];
                flash(&mut bolts.path[k][..9], [a.cos() * radius, a.sin() * radius, 0.0], end, 0.03, d);
            }
            bolts.left[k] -= dt;
            // Nothing for a moment between two cracks.
            if bolts.left[k] < 0.12 {
                continue;
            }
            let light = if calm { 0.7 } else { 0.6 + d.roll() * 0.5 };
            for j in 0..9 {
                let u = j as f64 / 8.0;
                let [x, y, out] = self.bolts.path[k][j];
                let color = times([1.1, 0.3, 2.0], light * (1.0 - u * 0.5));
                self.knot(2 + k, on(x, y, out), color, mix(0.012, 0.004, u));
            }
        }
        self.each(share, |c, b| {
            let n = b.n as f64;
            if b.role == 0 {
                let f = (t * 0.32 + hash(n * 1.7)) % 1.0;
                let r = mix(0.22, 0.015, f.powf(1.4));
                let a = hash(n * 3.1) * TAU + f * f * 6.0 - t * 0.4;
                let out = (hash(n * 5.3) - 0.5) * 0.05 * (1.0 - f);
                let alpha = smooth(0.0, 0.12, f) * (1.0 - smooth(0.85, 1.0, f));
                let k = 1.0 - f;
                let color = [mix(1.5, 1.0, f) * (0.6 + k), 0.6 * (0.5 + k * 0.6), mix(0.2, 1.9, f)];
                return c.put(on(a.cos() * r, a.sin() * r, out), color, alpha, 0.022 - 0.008 * f, Form::Dot, 0.0);
            }
            let a = n / 8.0 * TAU + t * 0.9;
            let h = hot(a);
            let color = [0.5 + 0.9 * h, 0.15 + 0.4 * h, 0.55 + 0.4 * h];
            c.put(on(a.cos() * radius, a.sin() * radius, 0.0), color, 0.9, 0.07, Form::Glow, 0.0);
        });
    }

    /// Forked flashes that leap up and out of the crown, and sometimes one that lights all of it.
    pub(super) fn lightning(&mut self, dt: f64, share: f64, calm: bool) {
        let t = self.t;
        let mut light = 0.0;
        if !calm {
            let s = &mut self.strike;
            s.age += dt;
            s.next -= dt;
            if s.next <= 0.0 {
                (s.next, s.age) = (1.6 + self.dice.roll() * 2.0, 0.0);
            }
            light = match s.age {
                ..0.04 => 1.0,
                ..0.07 => 0.25,
                ..0.16 => 0.85 * (1.0 - (s.age - 0.07) / 0.09),
                _ => 0.0,
            };
        }
        let shown = (4.0 * (share + 0.3).min(1.0)).round().max(2.0) as usize;
        for k in 0..4 {
            let (bolts, d) = (&mut self.bolts, &mut self.dice);
            bolts.next[k] -= dt;
            bolts.left[k] -= dt;
            if bolts.left[k] <= 0.0 {
                bolts.left[k] = if calm { 0.6 + d.roll() * 0.4 } else { 0.25 + d.roll() * 0.45 };
                let way = k as f64 / 4.0 * TAU + d.roll() * 1.2 - 0.6 + t * 0.2;
                bolts.way[k] = [way, 0.35 + d.roll() * 0.9];
                bolts.gap[k] = d.roll() < 0.12;
            }
            if bolts.next[k] <= 0.0 {
                bolts.next[k] = if calm { 0.14 } else { 0.035 + d.roll() * 0.04 };
                let [way, up] = bolts.way[k];
                let far = 0.3 + d.roll() * 0.1 + light * 0.1;
                let end = [way.cos() * up.cos() * far, 0.02 + up.sin() * far, way.sin() * up.cos() * far];
                flash(&mut bolts.path[k][..9], [0.0, 0.02, 0.0], end, 0.035, d);
                let [x, y, z] = bolts.path[k][3 + (d.roll() * 3.0) as usize];
                let end = [x + (d.roll() - 0.5) * 0.26, y + 0.04 + d.roll() * 0.08, z + (d.roll() - 0.5) * 0.26];
                flash(&mut bolts.fork[k], [x, y, z], end, 0.025, d);
                bolts.flick[k] = if calm { 0.8 } else { 0.7 + d.roll() * 0.3 };
            }
            if k >= shown || bolts.gap[k] {
                continue;
            }
            let l = bolts.flick[k] * (1.0 + light * 0.6);
            for j in 0..9 {
                let u = j as f64 / 8.0;
                let at = self.spot(self.bolts.path[k][j]);
                let color = [2.4 * l, 2.1 * l, 1.1 * l * (1.0 - 0.3 * u) + 0.4 * u];
                self.knot(k, at, color, mix(0.024, 0.008, u));
            }
            for j in 0..6 {
                let u = j as f64 / 5.0;
                let (at, l2) = (self.spot(self.bolts.fork[k][j]), l * (1.0 - u * 0.4));
                self.knot(4 + k, at, [1.7 * l2, 1.6 * l2, 1.1 * l], mix(0.009, 0.004, u));
            }
        }
        let pulse = 0.85 + 0.15 * (t * 24.0).sin() * if calm { 0.2 } else { 1.0 };
        self.each(share, |c, b| match b.role {
            0 => {
                let at = c.spot([0.0, 0.02, 0.0]);
                match b.n {
                    0 => c.put(at, times([0.55, 0.45, 0.12], pulse), 1.0, 0.15 + 0.06 * light, Form::Glow, 0.0),
                    1 => c.put(at, [2.4, 2.2, 1.5], pulse, 0.05, Form::Dot, 0.0),
                    _ if light > 0.01 => c.put(at, times([0.4, 0.55, 1.1], light * 2.0), 1.0, 0.34, Form::Glow, 0.0),
                    _ => {}
                }
            }
            1 if b.n < shown && !c.bolts.gap[b.n] => {
                let at = c.spot(c.bolts.path[b.n][8]);
                c.put(at, [1.2, 1.1, 0.6], c.bolts.flick[b.n] * 0.8, 0.035, Form::Glow, 0.0);
            }
            1 => {}
            _ => {
                if Crown::waits(b, dt) {
                    if calm || c.dice.roll() > dt * 9.0 {
                        return;
                    }
                    let k = (c.dice.roll() * shown.min(4) as f64) as usize;
                    let at = c.spot(c.bolts.path[k][8]);
                    c.burst(b, at, [0.4, 0.5]);
                }
                c.sparkles(b, dt, [2.2, 1.9, 1.0]);
            }
        });
    }
}
