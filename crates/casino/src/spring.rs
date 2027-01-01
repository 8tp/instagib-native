//! Damped springs, solved exactly for each step, so they land the same however fast the pictures
//! come. `hz` is how fast, `damp` 1 without overshoot and 0.4 bouncy.

use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub to: f32,
    hz: f32,
    damp: f32,
}

impl Spring {
    pub const fn new(x: f32, hz: f32, damp: f32) -> Spring {
        Spring { x, v: 0.0, to: x, hz, damp }
    }

    /// From `x` on its way to `to`.
    pub const fn on(x: f32, to: f32, hz: f32, damp: f32) -> Spring {
        Spring { x, v: 0.0, to, hz, damp }
    }

    pub fn step(&mut self, dt: f32) -> f32 {
        let w = self.hz * TAU;
        let z = self.damp.min(0.999);
        let wd = w * (1.0 - z * z).sqrt();
        let e = (-z * w * dt).exp();
        let (s, c) = (wd * dt).sin_cos();
        let x0 = self.x - self.to;
        let b = (self.v + z * w * x0) / wd;
        self.v = e * ((b * wd - z * w * x0) * c - (x0 * wd + z * w * b) * s);
        self.x = self.to + e * (x0 * c + b * s);
        self.x
    }

    /// Shoves it without moving where it goes.
    pub fn kick(&mut self, v: f32) {
        self.v += v;
    }

    pub fn snap(&mut self, x: f32) {
        (self.x, self.to, self.v) = (x, x, 0.0);
    }

    pub fn still(&self) -> bool {
        (self.x - self.to).abs() < 0.0015 && self.v.abs() < 0.02
    }
}

pub fn clamp01(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// How much of the way is gone after `dt` at this speed, whatever the steps are.
pub fn soon(speed: f32, dt: f32) -> f32 {
    1.0 - (-speed * dt).exp()
}

/// The ways from 0 to 1.
pub mod ease {
    pub fn square(k: f32) -> f32 {
        k * k
    }
    pub fn cube(k: f32) -> f32 {
        k * k * k
    }
    pub fn out(k: f32) -> f32 {
        1.0 - (1.0 - k) * (1.0 - k)
    }
    pub fn out3(k: f32) -> f32 {
        1.0 - (1.0 - k).powi(3)
    }
    pub fn in_out(k: f32) -> f32 {
        k * k * (3.0 - 2.0 * k)
    }
    /// Goes over by about a tenth and settles.
    pub fn back(k: f32) -> f32 {
        1.0 + 2.7 * (k - 1.0).powi(3) + 1.7 * (k - 1.0).powi(2)
    }
}

/// Faster and faster, then it stops dead: how a sum is counted up.
pub fn counted(to: i64, k: f32) -> i64 {
    if k >= 1.0 { to } else { (to as f64 * f64::from(k * 0.12 + k.powf(2.4) * 0.88)).round() as i64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_lands_the_same_at_every_rate() {
        let run = |n: u32| {
            let mut s = Spring::on(0.0, 1.0, 4.0, 0.4);
            for _ in 0..n {
                s.step(0.25 / n as f32);
            }
            s.x
        };
        assert!((run(8) - run(60)).abs() < 1e-4);
        assert!((run(600) - 1.0).abs() < 0.2);
    }

    #[test]
    fn a_sum_ends_on_what_it_is() {
        assert_eq!((counted(1234, 0.0), counted(1234, 1.0), counted(1234, 3.0)), (0, 1234, 1234));
        assert!(counted(1234, 0.5) < 300);
    }
}
