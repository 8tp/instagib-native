//! Somebody to shoot at without a server. They run about, jump, and shoot back badly. The web
//! game's own bots are a later port.

use ig_sim::constants::*;
use ig_sim::{Aabb, Input, Player, Vec3, nearest_wall, view_dir};

/// xorshift: the same numbers for the same start, which the tests like.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    /// 0 to 1.
    pub fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[((self.roll() * list.len() as f64) as usize).min(list.len() - 1)]
    }
}

pub struct Bot {
    pub body: Player,
    pub name: &'static str,
    pub frags: u16,
    pub deaths: u16,
    /// Seconds until it is back.
    pub dead: f64,
    /// Seconds on one course, and the way it turns meanwhile.
    course: f64,
    turn: f64,
    reload: f64,
    /// How long it has seen us.
    seen: f64,
    skill: [f64; 4],
}

const NAMES: [&str; 7] = ["Echo", "Frost", "Pulse", "Pyro", "Razor", "Strafe", "Vandal"];

/// How long one looks before it shoots, how far beside it aims, how long it waits between shots and
/// how fast it turns: easy, medium and hard.
const SKILL: [[f64; 4]; 3] = [[0.75, 0.11, 2.2, 4.0], [0.42, 0.06, 1.7, 6.5], [0.27, 0.035, 1.4, 9.0]];

impl Bot {
    pub fn new(index: usize, at: Vec3, yaw: f64, skill: u8, dice: &mut Dice) -> Bot {
        let mut body = Player::new(at);
        body.yaw = yaw;
        Bot {
            body,
            name: NAMES[index % NAMES.len()],
            frags: 0,
            deaths: 0,
            dead: 0.0,
            course: 0.0,
            turn: 0.0,
            reload: 2.0 + dice.roll() * 2.0,
            seen: 0.0,
            skill: SKILL[usize::from(skill).min(2)],
        }
    }

    /// Alive again, there.
    pub fn back(&mut self, at: Vec3, yaw: f64) {
        self.body.respawn(at);
        (self.body.yaw, self.body.pitch) = (yaw, 0.0);
        (self.dead, self.seen) = (0.0, 0.0);
    }

    /// Not now.
    pub fn hold_fire(&mut self) {
        self.reload = self.reload.max(1.0);
    }

    /// One tick. `enemy` stands where it can be seen. Says where it shoots, if it does.
    pub fn step(&mut self, walls: &[Aabb], enemy: Option<Vec3>, dice: &mut Dice) -> Option<(Vec3, Vec3)> {
        self.course -= TICK_DT;
        self.reload -= TICK_DT;
        let speed = self.body.vel[0].hypot(self.body.vel[2]);
        let ahead = view_dir(self.body.yaw, 0.0);
        let blocked = nearest_wall(self.body.eye(), ahead, walls).is_some_and(|w| w.0 < 2.5);
        if self.course <= 0.0 || (blocked && self.turn.abs() < 1.0) || speed < 1.0 && self.course < 0.6 {
            self.course = 0.8 + dice.roll() * 2.0;
            self.turn = (dice.roll() - 0.5) * if blocked { 9.0 } else { 1.6 };
        }
        let [react, wide, pause, quick] = self.skill;
        let mut input = Input { forward: true, ..Input::default() };
        input.jump = dice.roll() < 0.012;
        input.dash = dice.roll() < 0.004;
        let mut shot = None;
        let sight = enemy.map(|feet| {
            let eye = self.body.eye();
            let to: Vec3 = [feet[0] - eye[0], feet[1] + 1.0 - eye[1], feet[2] - eye[2]];
            let far = to.iter().map(|v| v * v).sum::<f64>().sqrt();
            (eye, to.map(|v| v / far))
        });
        match sight {
            Some((eye, dir)) => {
                self.seen += TICK_DT;
                let want = (-dir[0]).atan2(-dir[2]);
                let off = (want - self.body.yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                self.body.yaw += off.clamp(-quick * TICK_DT, quick * TICK_DT);
                self.body.pitch = dir[1].asin();
                // Runs around us rather than at us.
                (input.forward, input.left) = (self.turn > 0.0, self.turn <= 0.0);
                input.right = self.turn > 0.4;
                if self.reload <= 0.0 && self.seen > react && off.abs() < 0.1 {
                    self.reload = RAIL_COOLDOWN.max(pause * (0.7 + dice.roll() * 0.6));
                    let mut miss = || (dice.roll() + dice.roll() - 1.0) * wide;
                    shot = Some((eye, view_dir(self.body.yaw + miss(), self.body.pitch + miss())));
                }
            }
            None => {
                self.seen = 0.0;
                self.body.yaw += self.turn * TICK_DT;
                self.body.pitch *= 0.95;
            }
        }
        self.body.step(input, TICK_DT, walls, false);
        shot
    }
}
