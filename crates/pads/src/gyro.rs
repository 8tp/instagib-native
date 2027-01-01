//! From how the controller turns in the hands to how far the view turns: `src/pad/gyro/motion.ts` of the
//! web game. Nothing is smoothed over time, so nothing comes late.
//!
//! Sideways counts however it is held: flat it is a turn like on a table, upright it is one like at a
//! wheel, and in between both ("player space", an idea from GyroWiki). Up and down is always its own nose.

/// How far from a clean turn still counts in full.
const RELAX: f64 = 1.41;
/// Degrees a second. Below that it is a trembling hand: it gets less, not nothing.
const SMALL: f64 = 1.5;
/// Seconds it has to lie, and how far apart everything it says may be: only on a table.
const STILL: f64 = 0.9;
const STILL_GYRO: f64 = 0.7;
const STILL_ACCEL: f64 = 0.02;
/// Degrees a second. More than this no sensor is off.
const MOST: f64 = 8.0;
/// Seconds somebody who asked for it has to lay it down.
const PATIENCE: f64 = 6.0;

/// Seconds between two reports, at most. After longer ones nobody knows what happened meanwhile.
const GAP: f64 = 0.1;

/// What came of "Calibrate".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Laid {
    #[default]
    No,
    /// Waiting for it to lie still.
    Waits,
    Done,
    Moved,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
    /// What it says when nothing moves.
    off: [f64; 3],
    /// Which way is up, in its own axes.
    up: Option<[f64; 3]>,
    low: [f64; 6],
    high: [f64; 6],
    sum: [f64; 3],
    count: f64,
    t: f64,
    waited: f64,
    pub laid: Laid,
}

impl Motion {
    /// It needs a moment in which the controller lies still.
    pub fn calibrate(&mut self) {
        (self.laid, self.waited) = (Laid::Waits, 0.0);
        self.begin();
    }

    /// One report, `dt` seconds after the one before. Degrees a second about its own axes, and what it
    /// feels in g. Gives the radians it was turned to the right and down.
    pub fn see(&mut self, gyro: [f64; 3], accel: [f64; 3], dt: f64) -> [f64; 2] {
        if !(dt > 0.0 && dt <= GAP) {
            self.begin();
            return [0.0; 2];
        }
        self.rest(gyro, accel, dt);
        let [x, y, z] = std::array::from_fn(|a| gyro[a] - self.off[a]);
        let up = self.stand([x, y, z], accel, dt);
        let k = (length([x, y, z]) / SMALL).min(1.0) * dt;
        let flat = y * up[1] + z * up[2];
        let side = if flat == 0.0 { 0.0 } else { flat.signum() * (flat.abs() * RELAX).min(y.hypot(z)) };
        [(-side * k).to_radians(), (-x * k).to_radians()]
    }

    /// Up turns with it. What it feels as weight puts that right, slowly, and hardly while it is being shaken.
    fn stand(&mut self, turns: [f64; 3], accel: [f64; 3], dt: f64) -> [f64; 3] {
        let g = length(accel);
        let felt = accel.map(|a| a / g);
        let Some([x, y, z]) = self.up else {
            if g >= 0.5 {
                self.up = Some(felt);
            }
            return self.up.unwrap_or([0.0, 1.0, 0.0]);
        };
        let [a, b, c] = turns.map(|t| t.to_radians() * dt);
        let mut up = [x - (b * z - c * y), y - (c * x - a * z), z - (a * y - b * x)];
        if g > 0.5 {
            let k = (1.0 - (-2.5 * dt).exp()) * (1.0 - (g - 1.0).abs() * 4.0).max(0.0);
            up = std::array::from_fn(|i| up[i] + (felt[i] - up[i]) * k);
        }
        let l = length(up);
        let up = if l > 0.0 { up.map(|v| v / l) } else { up };
        self.up = Some(up);
        up
    }

    fn begin(&mut self) {
        (self.count, self.t, self.sum) = (0.0, 0.0, [0.0; 3]);
    }

    /// Lying on the table for a second: what it says now is nothing.
    fn rest(&mut self, gyro: [f64; 3], accel: [f64; 3], dt: f64) {
        if self.laid == Laid::Waits {
            self.waited += dt;
            if self.waited > PATIENCE {
                self.laid = Laid::Moved;
            }
        }
        for a in 0..6 {
            let v = if a < 3 { gyro[a] } else { accel[a - 3] };
            if self.count == 0.0 {
                (self.low[a], self.high[a]) = (v, v);
            }
            (self.low[a], self.high[a]) = (self.low[a].min(v), self.high[a].max(v));
            if a < 3 {
                self.sum[a] += v;
            }
            if self.high[a] - self.low[a] > if a < 3 { STILL_GYRO } else { STILL_ACCEL } {
                return self.begin();
            }
        }
        self.count += 1.0;
        self.t += dt;
        if self.t < STILL {
            return;
        }
        let middle = self.sum.map(|s| s / self.count);
        if middle.iter().all(|m| m.abs() < MOST) {
            self.off = middle;
            if self.laid == Laid::Waits {
                self.laid = Laid::Done;
            }
        }
        self.begin();
    }
}

fn length([x, y, z]: [f64; 3]) -> f64 {
    (x * x + y * y + z * z).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `motion.ts` says to the same.
    #[test]
    fn it_turns_as_far_as_in_the_web_game() {
        let mut motion = Motion::default();
        let flat = [0.0, 1.0, 0.0];
        motion.see([0.0; 3], flat, 0.004);
        let [_, down] = motion.see([0.5, 0.0, 2.0], flat, 0.004);
        assert!((down.to_degrees() + 0.002).abs() < 1e-12, "a roll makes it no slower: {}", down.to_degrees());
        let [right, _] = motion.see([0.0, 100.0, 0.0], flat, 0.004);
        assert!((right.to_degrees() + 0.4).abs() < 1e-4, "{}", right.to_degrees());
    }

    #[test]
    fn a_gap_is_no_rest_and_no_turn() {
        let mut motion = Motion::default();
        let (slow, flat) = ([0.0, 5.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(motion.see(slow, flat, 2.0), [0.0; 2], "nobody knows what it did meanwhile");
        assert!(motion.see(slow, flat, 0.004)[0] < 0.0, "a slow turn is not how it lies");
        for _ in 0..230 {
            motion.see([0.3, 0.0, 0.0], flat, 0.004);
        }
        assert!(motion.see([0.3, 0.0, 0.0], flat, 0.004)[1].abs() < 1e-12, "but this is");
    }
}
