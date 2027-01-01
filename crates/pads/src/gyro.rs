//! From how the controller turns in the hands to how far the view turns. The maths is `aim_pad::gyro`;
//! what it comes with, and when it finds out what the sensor says at rest, is the web game's
//! `src/pad/gyro/motion.ts`.

use aim_pad::gyro::{GyroSettings, GyroTurn, Space};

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
    turn: GyroTurn,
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
        self.rest(gyro, accel, dt);
        let settings = GyroSettings { space: Space::Player, times: [1.0; 2], steady: SMALL, invert_y: false };
        let mut turned = [0.0; 2];
        self.turn.report(&settings, gyro, accel, dt * 1000.0, true, |right, down| {
            turned = [right.to_radians(), down.to_radians()];
        });
        turned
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
            self.turn.bias = middle;
            if self.laid == Laid::Waits {
                self.laid = Laid::Done;
            }
        }
        self.begin();
    }
}
