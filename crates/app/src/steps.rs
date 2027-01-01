//! What somebody else's body did, told by nothing but where it is: `src/game/sfx/motion-tracker.ts`.
//! Nobody sends steps or jumps, so whoever is heard is whoever is shown.

use std::collections::HashMap;

use ig_sim::Vec3;
use ig_sim::constants::GRAVITY;

use crate::play::Who;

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

/// Everybody who is to be seen, in the match or in a film of it.
#[derive(Default)]
pub struct Bodies {
    /// And whether they were there at the last look.
    each: HashMap<Who, (Steps, bool)>,
    film: Option<f64>,
}

impl Bodies {
    /// Who did what, how fast and where. `film`: how far it is, in seconds. It has a time of its own, which
    /// begins, goes slower, stands still and ends.
    pub fn see(
        &mut self,
        all: impl Iterator<Item = (Who, Vec3)>,
        film: Option<f64>,
        dt: f64,
    ) -> Vec<(Who, Move, f64, Vec3)> {
        let dt = match (std::mem::replace(&mut self.film, film), film) {
            (None, None) => dt,
            (Some(before), Some(now)) if now >= before => now - before,
            _ => {
                self.each.clear();
                0.0
            }
        };
        self.each.values_mut().for_each(|(_, seen)| *seen = false);
        let mut heard = Vec::new();
        for (who, feet) in all {
            let (steps, seen) = self.each.entry(who).or_insert((Steps::new(feet), true));
            *seen = true;
            if dt > 0.0 {
                steps.see(feet, dt, |what, speed| heard.push((who, what, speed, feet)));
            }
        }
        self.each.retain(|_, (_, seen)| *seen);
        heard
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody walks for two seconds, and is looked at `often` times while they do.
    fn walk(bodies: &mut Bodies, often: usize, film: impl Fn(f64) -> Option<f64>) -> usize {
        let dt = 2.0 / often as f64;
        let at = |i: usize| (Who::Bot(1), [7.0 * dt * i as f64, 0.0, 0.0]);
        (1..=often).map(|i| bodies.see([at(i)].into_iter(), film(dt * i as f64), dt).len()).sum()
    }

    #[test]
    fn a_film_has_its_own_time() {
        let steps = walk(&mut Bodies::default(), 288, |_| None);
        assert!((3..=5).contains(&steps), "{steps} in 14 metres");
        // Shown at half the speed it takes twice as many pictures.
        assert_eq!(walk(&mut Bodies::default(), 576, |t| Some(40.0 + t)), steps);
        assert_eq!(walk(&mut Bodies::default(), 288, |_| Some(40.0)), 0, "it stands still");
        // From the match into a film and from one into the next nobody takes a step.
        let mut bodies = Bodies::default();
        let mut see = |x: f64, film| bodies.see([(Who::Bot(1), [x, 0.0, 0.0])].into_iter(), film, 0.01).len();
        assert_eq!([see(0.0, None), see(1.0, Some(9.0)), see(2.0, Some(3.0)), see(2.9, None)], [0; 4]);
    }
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
