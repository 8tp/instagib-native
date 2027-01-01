//! What the web game moves its stages with: `src/juice/spring.ts`.

/// A damped spring, solved exactly for each step, so that it lands the same at every frame rate.
/// `hz`: how fast. `damp`: 1 does not overshoot, 0.4 bounces.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub x: f32,
    pub v: f32,
    pub to: f32,
    pub hz: f32,
    pub damp: f32,
}

impl Default for Spring {
    fn default() -> Spring {
        Spring::new(0.0, 4.0, 0.6)
    }
}

impl Spring {
    pub const fn new(x: f32, hz: f32, damp: f32) -> Spring {
        Spring { x, v: 0.0, to: x, hz, damp }
    }

    pub fn step(&mut self, dt: f32) -> f32 {
        let w = self.hz * std::f32::consts::TAU;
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

    pub fn snap(&mut self, x: f32) {
        (self.x, self.to, self.v) = (x, x, 0.0);
    }

    /// It is where it goes to.
    pub fn end(&mut self) {
        self.snap(self.to);
    }
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// The share of the way from `from` on that lasts `long`.
pub fn part(t: f32, from: f32, long: f32) -> f32 {
    ((t - from) / long).clamp(0.0, 1.0)
}

pub fn out3(k: f32) -> f32 {
    1.0 - (1.0 - k).powi(3)
}

pub fn in_out(k: f32) -> f32 {
    k * k * (3.0 - 2.0 * k)
}

/// Overshoots by a tenth and settles.
pub fn back(k: f32) -> f32 {
    1.0 + 2.7 * (k - 1.0).powi(3) + 1.7 * (k - 1.0).powi(2)
}

/// Chance, 0 to 1: nothing that is worth coins hangs on it, only how it looks.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Default for Dice {
    fn default() -> Dice {
        use std::hash::{BuildHasher, Hasher};
        Dice(std::collections::hash_map::RandomState::new().build_hasher().finish() | 1)
    }
}

impl Dice {
    #[cfg(test)]
    pub fn from(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    /// `xorshift64*`.
    pub fn roll(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn one(&mut self) -> f32 {
        self.roll() as f32
    }

    /// -0.5 to 0.5.
    pub fn off(&mut self) -> f32 {
        self.one() - 0.5
    }

    pub fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[(self.one() * all.len() as f32) as usize % all.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_lands_the_same_at_every_rate() {
        let at = |rate: usize| {
            let mut s = Spring { to: 1.0, ..Spring::new(0.0, 2.6, 0.55) };
            (0..rate / 2).for_each(|_| _ = s.step(1.0 / rate as f32));
            s.x
        };
        assert!((at(30) - at(240)).abs() < 1e-3, "{} {}", at(30), at(240));
    }

    #[test]
    fn chance_is_even() {
        let mut dice = Dice::from(7);
        let all: Vec<f64> = (0..20_000).map(|_| dice.roll()).collect();
        assert!(all.iter().all(|r| (0.0..1.0).contains(r)));
        assert!((all.iter().sum::<f64>() / 20_000.0 - 0.5).abs() < 0.01);
    }
}
