//! What somebody else's body did, told by nothing but where it is: `src/game/sfx/motion-tracker.ts`.
//! Nobody sends steps or jumps, so whoever is heard is whoever is shown.

use ig_sim::Vec3;
use ig_sim::constants::GRAVITY;

/// Metres between two steps, ours and everybody's.
pub const STRIDE: f64 = 3.2;
/// Looks no more often than this. In a shorter time nobody moves enough to tell.
const OFTEN: f64 = 1.0 / 130.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Step,
    Jump,
    AirJump,
    Land,
    Dash,
    Boost,
}

#[derive(Clone, Copy, Debug)]
pub struct Steps {
    feet: Vec3,
    /// Since the last look.
    waited: f64,
    grounded: bool,
    /// Seconds spent rising or falling while on the ground, and still while off it.
    rise: f64,
    fall: f64,
    still: f64,
    /// The fastest of this fall.
    fastest: f64,
    up: f64,
    speed: f64,
    cool: f64,
    stride: f64,
    /// Seconds since something slowed the fall without ending it.
    touched: f64,
}

impl Steps {
    pub fn new(feet: Vec3) -> Steps {
        Steps {
            feet,
            waited: 0.0,
            grounded: true,
            rise: 0.0,
            fall: 0.0,
            still: 0.0,
            fastest: 0.0,
            up: 0.0,
            speed: 0.0,
            cool: 0.0,
            stride: STRIDE * 0.5,
            touched: 9.0,
        }
    }

    fn ground(&mut self) {
        (self.grounded, self.rise, self.fall, self.still, self.fastest) = (true, 0.0, 0.0, 0.0, 0.0);
        self.stride = STRIDE * 0.5;
    }

    /// `heard` gets what happened and how fast it was, in metres a second.
    pub fn see(&mut self, feet: Vec3, dt: f64, mut heard: impl FnMut(Move, f64)) {
        self.waited += dt;
        if self.waited < OFTEN {
            return;
        }
        let step: Vec3 = std::array::from_fn(|i| feet[i] - self.feet[i]);
        if step.iter().map(|v| v * v).sum::<f64>() > 9.0 || self.waited > 0.3 {
            *self = Steps::new(feet);
            return;
        }
        // Frozen in the air is no landing: the line is late.
        if !self.grounded && step == [0.0; 3] {
            return;
        }
        let dt = std::mem::take(&mut self.waited);
        self.feet = feet;
        let (up, speed) = (step[1] / dt, step[0].hypot(step[2]) / dt);
        self.cool -= dt;
        self.touched += dt;
        let leap = |way| if up > 14.0 { Move::Boost } else { way };
        if self.grounded {
            self.rise = if up > 2.5 { self.rise + dt } else { 0.0 };
            self.fall = if up < -4.0 { self.fall + dt } else { 0.0 };
            if self.rise >= 0.025 {
                (self.grounded, self.fastest, self.still, self.cool) = (false, 0.0, 0.0, 0.25);
                heard(leap(Move::Jump), up);
            } else if self.fall >= 0.05 {
                (self.grounded, self.fastest, self.still) = (false, up, 0.0);
            } else if speed > 18.0 && self.speed < 15.0 && self.cool <= 0.0 {
                self.cool = 0.4;
                heard(Move::Dash, speed);
            } else if (2.0..16.0).contains(&speed) {
                self.stride += speed * dt;
                if self.stride >= STRIDE {
                    self.stride -= STRIDE;
                    heard(Move::Step, speed);
                }
            }
        } else {
            // Whoever falls gets faster by gravity alone. Anything else pushed back.
            let pushed = up - (self.up - GRAVITY * dt) > 2.5;
            let fell = self.fastest < -2.5;
            if pushed && up > 2.0 {
                if self.touched < 0.06 && fell {
                    heard(Move::Land, -self.fastest);
                    heard(leap(Move::Jump), up);
                } else if self.cool <= 0.0 {
                    self.cool = 0.2;
                    heard(leap(Move::AirJump), up);
                }
                (self.fastest, self.still, self.touched) = (0.0, 0.0, 9.0);
            } else if fell && (pushed || self.touched < 0.06) {
                if up > -1.5 {
                    heard(Move::Land, -self.fastest);
                    self.ground();
                } else if pushed {
                    self.touched = 0.0;
                }
            } else {
                self.fastest = self.fastest.min(up);
                self.still = if up.abs() < 0.6 { self.still + dt } else { 0.0 };
                if self.still >= 0.15 {
                    self.ground();
                }
            }
        }
        (self.up, self.speed) = (up, speed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_sim::constants::TICK_DT;
    use ig_sim::{Aabb, Input, Player};

    /// A real body on a floor, seen as often as the screen shows it.
    #[test]
    fn it_hears_what_a_body_does() {
        let floor = [Aabb::from_six([-500.0, -1.0, -500.0, 500.0, 0.0, 500.0])];
        for shown in [60.0, 144.0, 700.0] {
            let mut body = Player::new([0.0, 0.0, 0.0]);
            let mut steps = Steps::new(body.pos);
            let mut heard = Vec::new();
            let (mut owed, mut tick, mut before) = (0.0, 0, body.pos);
            for _ in 0..(6.0 * shown) as u32 {
                owed += 1.0 / shown;
                while owed >= TICK_DT {
                    owed -= TICK_DT;
                    tick += 1;
                    before = body.pos;
                    let jump = tick == 128 || tick == 148;
                    body.step(
                        Input { forward: true, jump, dash: tick == 260, ..Input::default() },
                        TICK_DT,
                        &floor,
                        false,
                    );
                }
                let feet = std::array::from_fn(|i| before[i] + (body.pos[i] - before[i]) * owed / TICK_DT);
                steps.see(feet, 1.0 / shown, |what, _| heard.push(what));
            }
            let count = |what| heard.iter().filter(|h| **h == what).count();
            assert_eq!([Move::Jump, Move::AirJump, Move::Land, Move::Dash].map(count), [1; 4], "{shown}: {heard:?}");
            // Nearly six seconds at ten metres a second, less the jump.
            assert!((12..=17).contains(&count(Move::Step)), "{shown}: {heard:?}");
        }
    }
}
