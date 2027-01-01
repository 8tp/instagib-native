//! A gyro as degrees: the website's `src/pad/gyro.js`.
//!
//! Rates are degrees a second about the controller's own axes: x across, y up
//! through the sticks, z towards the player. Acceleration is in g, and lying
//! flat at rest reads y = 1. Sensitivity is in real turning: at 4, ten degrees
//! in the hands are forty in the room.

/// Which way is sideways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Space {
    /// About the player's own upright, however it is held; leaning is forgiven.
    #[default]
    Player,
    /// The same, strictly.
    World,
    /// The controller's own y.
    Yaw,
    /// Leaning it like a wheel.
    Roll,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GyroSettings {
    pub space: Space,
    /// Times the hands' own turning, sideways and up.
    pub times: [f64; 2],
    /// Below this many degrees a second the turn gets smaller. 0: never.
    pub steady: f64,
    pub invert_y: bool,
}

impl Default for GyroSettings {
    fn default() -> GyroSettings {
        GyroSettings { space: Space::Player, times: [4.0; 2], steady: 0.0, invert_y: false }
    }
}

const RELAX: f64 = 1.41;
/// How long, and how still, a controller lies to be calibrated.
pub const REST_MS: f64 = 1000.0;
const REST_DPS: f64 = 1.5;
const REST_G: f64 = 0.03;

#[derive(Clone, Debug)]
struct Rest {
    ms: f64,
    n: f64,
    sum: [f64; 3],
    low: [f64; 6],
    high: [f64; 6],
}

#[derive(Clone, Debug)]
pub struct GyroTurn {
    /// What it reads when nothing moves, taken off every report.
    pub bias: [f64; 3],
    down: [f64; 3],
    known: bool,
    rest: Option<Rest>,
}

impl Default for GyroTurn {
    fn default() -> GyroTurn {
        GyroTurn { bias: [0.0; 3], down: [0.0, -1.0, 0.0], known: false, rest: None }
    }
}

fn length(v: [f64; 3]) -> f64 {
    v[0].hypot(v[1]).hypot(v[2])
}

impl GyroTurn {
    /// The reports stopped: start again from what comes.
    pub fn rest(&mut self) {
        self.known = false;
    }

    /// Measure the rest over the next second; [`GyroTurn::report`] says how it went.
    pub fn calibrate(&mut self) {
        self.rest = Some(Rest { ms: 0.0, n: 0.0, sum: [0.0; 3], low: [f64::MAX; 6], high: [f64::MIN; 6] });
    }

    pub fn is_calibrating(&self) -> bool {
        self.rest.is_some()
    }

    /// Whether it lay still, once that is known.
    fn measure(&mut self, gyro: [f64; 3], accel: [f64; 3], ms: f64) -> Option<bool> {
        let r = self.rest.as_mut()?;
        r.ms += ms;
        r.n += 1.0;
        let mut moved = false;
        for i in 0..6 {
            let v = if i < 3 { gyro[i] } else { accel[i - 3] };
            if i < 3 {
                r.sum[i] += v;
            }
            (r.low[i], r.high[i]) = (r.low[i].min(v), r.high[i].max(v));
            moved |= r.high[i] - r.low[i] > 2.0 * if i < 3 { REST_DPS } else { REST_G };
        }
        if !moved && r.ms < REST_MS {
            return None;
        }
        if !moved {
            self.bias = r.sum.map(|s| s / r.n);
        }
        self.rest = None;
        Some(!moved)
    }

    /// Where down is: turned with the controller, corrected by what it feels.
    fn gravity(&mut self, [x, y, z]: [f64; 3], accel: [f64; 3], s: f64) {
        let len = length(accel);
        if !self.known {
            if len > 0.5 {
                (self.down, self.known) = (accel.map(|a| -a / len), true);
            }
            return;
        }
        let k = s.to_radians();
        let [a, b, c] = self.down;
        let mut d = [a + (b * z - c * y) * k, b + (c * x - a * z) * k, c + (a * y - b * x) * k];
        // A quick movement is felt as well: only near one g is it gravity.
        if len > 0.9 && len < 1.1 {
            let pull = 1.0 - 0.5f64.powf(s / 0.5);
            for i in 0..3 {
                d[i] += (-accel[i] / len - d[i]) * pull;
            }
        }
        let l = length(d);
        self.down = if l > 0.0 { d.map(|v| v / l) } else { d };
    }

    /// One report, `ms` after the one before. `turn` gets degrees to the right
    /// and down, only while `on`. Answers when a calibration ended, and
    /// whether the controller lay still for it.
    pub fn report(
        &mut self,
        s: &GyroSettings,
        gyro: [f64; 3],
        accel: [f64; 3],
        ms: f64,
        on: bool,
        turn: impl FnOnce(f64, f64),
    ) -> Option<bool> {
        if !(ms > 0.0 && ms <= 250.0) {
            self.known = false;
            return None;
        }
        let lay = self.measure(gyro, accel, ms);
        let [x, y, z] = std::array::from_fn(|i| gyro[i] - self.bias[i]);
        let seconds = ms / 1000.0;
        if matches!(s.space, Space::Player | Space::World) {
            self.gravity([x, y, z], accel, seconds);
        }
        if !on || self.rest.is_some() {
            return lay;
        }
        let [dx, dy, dz] = self.down;
        let mut up = x;
        let left = match s.space {
            Space::Yaw => y,
            Space::Roll => -z,
            Space::World => {
                let across = [1.0 - dx * dx, -dy * dx, -dz * dx];
                let len = length(across);
                // Held on its side there is no "across" left: fade it out.
                let side = ((dy.abs().max(dz.abs()) - 0.125) / 0.125).clamp(0.0, 1.0);
                up = if len > 0.0 { (across[0] * x + across[1] * y + across[2] * z) / len * side } else { 0.0 };
                -(dx * x + dy * y + dz * z)
            }
            Space::Player => {
                let about = -(dy * y + dz * z);
                let most = y.hypot(z).min(about.abs() * RELAX);
                if about == 0.0 { 0.0 } else { about.signum() * most }
            }
        };
        let k = if s.steady > 0.0 { (left.hypot(up) / s.steady).min(1.0) } else { 1.0 };
        let right = -left * s.times[0] * k * seconds;
        let lower = -up * s.times[1] * k * seconds * if s.invert_y { -1.0 } else { 1.0 };
        if right != 0.0 || lower != 0.0 {
            turn(right, lower);
        }
        lay
    }
}
