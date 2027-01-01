//! Sovereign Aura, Orbiting Energy, Radiant Halo, Prismatic, Galaxy and Overheating.

use super::{Crown, Form, P3, PI, Start, TAU, hash, mix, read, smooth};
use crate::cloud::{hsv, times};

/// Two directions across a tilted one, as the rings of Orbiting Energy lie.
fn across(n: P3) -> [P3; 2] {
    let unit = |v: P3| {
        let long = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| c / long)
    };
    let n = unit(n);
    let u = unit([1.0 - n[0] * n[0], -n[1] * n[0], -n[2] * n[0]]);
    [u, unit([n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]])]
}

const TILTS: [P3; 3] = [[0.4, 1.0, 0.2], [-0.36, 1.0, -0.28], [0.15, 1.0, -0.75]];

/// A disc that leans towards us by `lean`: its normal, a level direction on it, and the other one.
fn leaning([x, z]: [f64; 2], lean: f64, more: f64) -> [P3; 3] {
    let n = [x * lean + more, 1.0, z * lean];
    let long = (n[0] * n[0] + 1.0 + n[2] * n[2]).sqrt();
    let n = n.map(|v| v / long);
    let level = n[0].hypot(n[2]);
    let level = if level == 0.0 { 1.0 } else { level };
    let u = [-n[2] / level, 0.0, n[0] / level];
    [n, u, [n[1] * u[2], n[2] * u[0] - n[0] * u[2], -n[1] * u[0]]]
}

impl Crown {
    /// A crown of light: a golden band, five points with a star on each, and motes that leave it.
    pub(super) fn aura(&mut self, dt: f64, share: f64) {
        const R: f64 = 0.17;
        let t = self.t;
        let spin = t * 0.45;
        let long = self.head.strips[1];
        for j in 0..long {
            let u = j as f64 / (long - 1) as f64;
            let a = u * TAU + spin;
            let at = self.around(a, R, -0.04);
            self.knot(0, at, [1.5, 1.1, 0.4], 0.014);
            let peak = 1.0 - ((u * 5.0) % 1.0 * 2.0 - 1.0).abs();
            let at = self.around(a, R * (1.0 - 0.1 * peak), -0.04 + 0.02 + peak * 0.12);
            self.knot(1, at, times([1.2, 0.9, 0.32], 1.3 + 0.9 * peak), 0.012);
        }
        let mote = Start { y: 0.02, up: [0.18, 0.08], life: [0.9, 0.4], takes: 0.7 };
        self.each(share, |c, b| {
            let n = b.n as f64;
            match b.role {
                0 => {
                    let at = c.around(n / 10.0 * TAU + spin, R, -0.02);
                    c.put(at, [0.34, 0.24, 0.07], 0.9, 0.1, Form::Glow, 0.0);
                }
                2 => {
                    let at = c.around((n + 0.5) / 5.0 * TAU + spin, R * 0.9, 0.1);
                    let k = 0.55 + 0.45 * (t * 2.6 + n * 1.9).sin().max(0.0).powi(6);
                    c.put(at, [2.4, 2.1, 1.4], k, 0.075 * k, Form::Star, t * 1.2 + n);
                }
                _ => {
                    c.lives(b, dt, |c, b, midway| c.rise_ring(b, R, 0.1, &mote, midway));
                    b.fly(dt);
                    let f = b.gone();
                    c.put(b.at, [1.9, 1.6, 0.9], (f * 6.0).min(1.0) * (1.0 - f), mix(0.028, 0.012, f), Form::Dot, 0.0);
                }
            }
        });
    }

    /// Three tilted rings with two comets each around a core that beats.
    pub(super) fn orbit(&mut self, share: f64, calm: bool) {
        let t = self.t;
        let all = &read().head.orbits;
        let long = self.head.strips[1];
        let beat = if calm { 0.0 } else { (-(t % 2.4) * 6.0).exp() };
        let tilts = TILTS.map(across);
        let on_ring = |c: &Crown, ring: usize, a: f64| {
            let [u, v] = tilts[ring];
            let (x, y) = (a.cos() * all.radius[ring], a.sin() * all.radius[ring]);
            c.spot([u[0] * x + v[0] * y, 0.02 + u[1] * x + v[1] * y, u[2] * x + v[2] * y])
        };
        for (ring, speed) in all.speed.iter().take(2).enumerate() {
            for j in 0..long {
                let a = j as f64 / (long - 1) as f64 * TAU;
                let g = 0.25 + 0.2 * (0.5 + 0.5 * (a * 2.0 - t * speed).sin()).powi(2);
                let at = on_ring(self, ring, a);
                self.knot(6 + ring, at, times([0.08, 0.4, 1.2], g * 3.0), 0.004);
            }
        }
        self.each(share, |c, b| {
            let n = b.n as f64;
            match b.role {
                0 | 3 => {
                    let ring = b.n / 2;
                    let head = t * all.speed[ring] + (b.n % 2) as f64 * PI + ring as f64 * 1.3;
                    let at = on_ring(c, ring, head);
                    if b.role == 3 {
                        return c.put(at, [0.15, 0.6, 1.5], 0.9, 0.12, Form::Glow, 0.0);
                    }
                    let k = 1.0 + 0.7 * beat;
                    c.put(at, times([1.7, 2.2, 2.4], k), 1.0, 0.058, Form::Dot, 0.0);
                    for j in 0..14 {
                        let u = f64::from(j) / 13.0;
                        let at = on_ring(c, ring, head - all.speed[ring].signum() * u);
                        let g = (1.0 - u).powf(1.4) * 1.5 * k;
                        c.knot(b.n, at, times([0.3, 1.1, 1.9], g), 0.015 * (1.0 - u) + 0.002);
                    }
                }
                1 => {
                    let ring = b.n / 8;
                    let a = (b.n % 8) as f64 / 8.0 * TAU - t * all.speed[ring] * 0.2 + ring as f64;
                    let at = on_ring(c, ring, a);
                    c.put(at, [0.18, 0.6, 1.3], 0.9 * (0.6 + 0.4 * (t * 5.0 + n * 2.0).sin()), 0.028, Form::Glow, 0.0);
                }
                _ => {
                    let at = c.spot([0.0, 0.02, 0.0]);
                    let k = 0.8 + 0.2 * (t * 9.0).sin() + beat * 0.5;
                    match b.n {
                        0 => c.put(at, times([0.06, 0.28, 0.75], k), 1.0, 0.17, Form::Glow, 0.0),
                        1 => c.put(at, times([1.2, 1.9, 2.4], k), 1.0, 0.07, Form::Star, t * 1.1),
                        _ => c.put(at, [0.4, 1.0, 2.0], 0.7, 0.12 + 0.03 * beat, Form::Ring, -t * 0.8),
                    }
                }
            }
        });
    }

    /// A golden ring that floats level and leans a little towards us, with a light that goes round.
    pub(super) fn halo(&mut self, dt: f64, share: f64) {
        const R: f64 = 0.16;
        let t = self.t;
        let long = self.head.strips[1];
        let mid = self.at;
        let [_, u, v] = leaning(self.to_eye(mid), 0.27, 0.0);
        let on_ring = |a: f64| -> P3 {
            let (x, y) = (a.cos() * R, a.sin() * R);
            std::array::from_fn(|i| mid[i] + u[i] * x + v[i] * y)
        };
        for j in 0..long {
            let a = j as f64 / (long - 1) as f64 * TAU;
            let k = 1.25 + 1.2 * (a - t * 2.0).cos().max(0.0).powi(10);
            self.knot(0, on_ring(a), times([1.0, 0.78, 0.34], k), 0.013);
        }
        let dust = Start { y: 0.0, up: [-0.05, 0.05], life: [1.0, 0.6], takes: 0.8 };
        self.each(share, |c, b| match b.role {
            0 => c.put(on_ring(b.n as f64 / 24.0 * TAU + t * 0.3), [0.3, 0.22, 0.08], 0.9, 0.075, Form::Glow, 0.0),
            1 => {
                let beat = (t * 1.7 + b.seed * 20.0).sin();
                if c.glint(b, beat, TAU) {
                    let k = beat.powi(14);
                    let at = on_ring(b.own + t * 0.4);
                    c.put(at, [2.4, 2.2, 1.8], k, 0.1 * (0.3 + 0.7 * k), Form::Star, t + b.seed * 5.0);
                }
            }
            _ => {
                c.lives(b, dt, |c, b, midway| c.rise_ring(b, R, 0.02, &dust, midway));
                let drag = (-1.5 * dt).exp();
                b.vel[0] *= drag;
                b.vel[2] *= drag;
                b.fly(dt);
                let f = b.gone();
                let alpha = (f * 5.0).min(1.0) * (1.0 - f) * (0.6 + 0.4 * (t * 17.0 + b.seed * 40.0).sin());
                c.put(b.at, [1.6, 1.3, 0.6], alpha, 0.014, Form::Dot, 0.0);
            }
        });
    }

    /// Two strands in all colours, braided around a level ring, with beads that ride on them.
    pub(super) fn prism(&mut self, share: f64) {
        let t = self.t;
        let long = self.head.strips[1];
        let on = |c: &Crown, u: f64, strand: usize| {
            let a = u * TAU + t * 0.5;
            let w = u * TAU * 5.0 + t * 2.2 + strand as f64 * PI;
            c.around(a, 0.17 + 0.03 * w.cos(), 0.07 + 0.034 * w.sin() + 0.03 * a.cos())
        };
        let hue = |u: f64, strand: usize| (u * 2.0 + t * 0.15 + strand as f64 * 0.5) % 1.0;
        for strand in 0..2 {
            for j in 0..long {
                let u = j as f64 / (long - 1) as f64;
                let at = on(self, u, strand);
                self.knot(strand, at, hsv(hue(u, strand), 0.92, 1.7), 0.014);
            }
        }
        self.each(share, |c, b| {
            if b.role == 0 {
                let strand = b.n / 8;
                let u = ((b.n % 8) as f64 / 8.0 + t * 0.12) % 1.0;
                let at = on(c, u, strand);
                return c.put(at, hsv(hue(u, strand), 0.45, 2.3), 1.0, 0.034, Form::Dot, 0.0);
            }
            let beat = (t * 2.1 + b.seed * 20.0).sin();
            if c.glint(b, beat, 1.0) {
                let at = on(c, (b.own + t * 0.12) % 1.0, b.n % 2);
                let k = beat.powi(10);
                let color = hsv((b.seed + t * 0.2) % 1.0, 0.45, 2.6);
                c.put(at, color, k, 0.1 * (0.3 + 0.7 * k), Form::Star, t * 2.0 + b.seed * 6.0);
            }
        });
    }

    /// A spiral disc with two arms, which leans towards us so that it is never seen from the side.
    pub(super) fn galaxy(&mut self, share: f64) {
        let t = self.t;
        let mid = self.spot([0.0, 0.08, 0.0]);
        let [n, u, v] = leaning(self.to_eye(mid), 0.85, 0.12 * (t * 0.6).sin());
        self.each(share, |c, b| {
            if b.role == 0 {
                return match b.n {
                    0 => c.put(mid, [0.8, 0.66, 0.48], 1.0, 0.11, Form::Glow, 0.0),
                    1 => c.put(mid, [2.0, 1.85, 1.6], 1.0, 0.042, Form::Dot, 0.0),
                    _ => c.put(mid, [0.22, 0.16, 0.5], 1.0, 0.26, Form::Glow, 0.0),
                };
            }
            let star = b.role == 1;
            let (arm, s, spread) = if star {
                (b.n / 24, ((b.n % 24) as f64 + 0.5) / 24.0, 0.35)
            } else {
                (b.n % 2, ((b.n / 2) as f64 + 0.6) / 5.2, 0.15)
            };
            let r = 0.022 + s * 0.2 + (b.seed - 0.5) * 0.02;
            let a = arm as f64 * PI + s * 3.6 + (b.seed - 0.5) * spread - t * (0.7 + (1.0 - s) * 0.9);
            let (x, y) = (a.cos() * r, a.sin() * r);
            let lift = (hash((b.n + 17 * usize::from(b.role)) as f64) - 0.5) * 0.014;
            let at: P3 = std::array::from_fn(|i| mid[i] + u[i] * x + v[i] * y + n[i] * lift);
            if !star {
                let color = if b.n.is_multiple_of(3) { [0.45, 0.15, 0.4] } else { [0.3, 0.2, 0.75] };
                return c.put(at, color, 0.9, 0.085, Form::Glow, 0.0);
            }
            let k = (1.7 - s * 0.6) * (0.7 + 0.3 * (t * 6.0 + b.seed * 50.0).sin());
            let color = match () {
                () if s < 0.25 => [1.0, 0.88, 0.7],
                () if b.seed < 0.55 => [0.5, 0.7, 1.0],
                () => [1.0, 0.52, 0.9],
            };
            let crisp = b.seed > 0.55;
            let size = if crisp { 0.024 } else { 0.034 } + (1.0 - s) * 0.012;
            c.put(at, times(color, k), 1.0, size, if crisp { Form::Dot } else { Form::Glow }, 0.0);
        });
    }

    /// Two walls of noughts and ones that rain down around the crown, and a line that runs through them.
    pub(super) fn binary(&mut self, share: f64, calm: bool) {
        let t = self.t;
        let long = self.head.strips[1];
        let far = self.seen.metre < 70.0;
        let line = 0.28 - (t * 0.55) % 1.0 * 0.42;
        let shows = smooth(-0.14, -0.08, line) * (1.0 - smooth(0.24, 0.28, line));
        for j in 0..long {
            let a = j as f64 / (long - 1) as f64 * TAU;
            let at = self.around(a, 0.2, line);
            self.knot(0, at, times([0.12, 0.9, 0.3], shows), 0.004);
            let at = self.around(a, 0.19, 0.285);
            self.knot(1, at, times([0.03, 0.3, 0.1], 1.0 + 0.5 * (a * 12.0 - t * 2.0).sin()), 0.004);
        }
        self.each(share, |c, b| {
            if b.role == 1 {
                let n = b.n as f64;
                let at = c.around(n / 6.0 * TAU - t * 0.5, 0.12, -0.04);
                let k = 0.6 + 0.4 * (t * 4.0 + n).sin();
                return c.put(at, times([0.08, 0.8, 0.3], k), 0.9, 0.06, Form::Glow, 0.0);
            }
            let inner = b.role == 2;
            let (per, columns) = if inner { (5, 4.0) } else { (7, 6.0) };
            let (column, k) = (b.n / per, (b.n % per) as f64);
            let n = column as f64;
            let a = n / columns * TAU + if inner { 0.6 - t * 0.3 } else { (column % 2) as f64 * 0.3 + t * 0.22 };
            let [fast, seed, other] = if inner { [0.32, 11.7, 17.3] } else { [0.42, 1.7, 7.3] };
            let fast = fast + 0.14 * hash(n + seed);
            let y = 0.28 - (t * fast / 0.8 + hash(n + other)) % 1.0 * 0.8 + k * 0.052;
            let there = smooth(-0.13, -0.05, y) * (1.0 - smooth(0.22, 0.29, y));
            if there <= 0.01 {
                return;
            }
            let at = c.around(a, if inner { 0.125 } else { 0.19 }, y);
            let one = hash((t * 3.0 + b.seed * 10.0).floor() + b.n as f64 * 7.1) > 0.5;
            let cell = match (far, one) {
                (true, _) => Form::Dot,
                (false, true) => Form::One,
                (false, false) => Form::Zero,
            };
            let lit = 1.0 + if calm { 0.4 } else { 1.2 } * (-(y - line) * (y - line) / 0.0009).exp();
            let size = if inner { 0.04 } else { 0.05 };
            if k == 0.0 {
                return c.put(at, times([1.6, 2.2, 1.75], lit), there, size + 0.002, cell, 0.0);
            }
            let base = if far { 3.0 } else { 2.1 } * (1.0 - k / (per as f64 + 1.5)) * if inner { 0.65 } else { 1.0 };
            c.put(at, times([0.14, 1.0, 0.38], base * lit), there, size, cell, 0.0);
        });
    }
}
