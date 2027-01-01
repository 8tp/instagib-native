//! What a bot's body does: the same boxes, steps, doors and water as a player's, and a little less
//! freedom in the air.

use ig_sim::constants::*;
use ig_sim::doors::{DoorWay, door_at};
use ig_sim::maths::{exp, hypot, hypot3, max, min, or_one};
use ig_sim::{slide_stepped, water};

use super::Brain;
use crate::nav::{Kind, Nav};
use crate::{HEIGHT, RADIUS, World, sub, wrap};

/// A second: how fast it gets up to speed on the ground, about as a player does.
const GROUND_RATE: f64 = 12.0;
const BRAKE_RATE: f64 = 25.0;
/// Seconds after a boost in which the water lets it out.
const LAUNCHED: f64 = 0.6;

impl Brain {
    pub(super) fn integrate(&mut self, dt: f64, world: &World, wish: [f64; 2], air_rate: f64) {
        let nav = world.nav;
        let swimming = self.swimming(world);
        if self.leap_wait > 0.0 {
            self.leap_wait = max(0.0, self.leap_wait - dt);
        }
        if swimming {
            self.swim(dt, world, wish);
        } else if self.dash_left > 0.0 {
            self.vel[0] = self.dash_dir[0] * DASH_SPEED;
            self.vel[2] = self.dash_dir[1] * DASH_SPEED;
        } else if self.on_ground {
            self.steer_to(wish, 1.0 - exp(-GROUND_RATE * dt));
        } else if self.brake_air {
            let k = 1.0 - exp(-BRAKE_RATE * dt);
            self.vel[0] -= self.vel[0] * k;
            self.vel[2] -= self.vel[2] * k;
        } else if wish != [0.0; 2] {
            self.steer_to(wish, 1.0 - exp(-air_rate * dt));
        }
        self.brake_air = false;
        let level = hypot(self.vel[0], self.vel[2]);
        if level > MAX_HORIZONTAL_SPEED {
            self.vel[0] *= MAX_HORIZONTAL_SPEED / level;
            self.vel[2] *= MAX_HORIZONTAL_SPEED / level;
        }
        if self.dash_left > 0.0 {
            self.vel[1] = 0.0;
        } else if !swimming {
            self.vel[1] -= GRAVITY * dt;
        }

        let size = [RADIUS * 2.0, HEIGHT, RADIUS * 2.0];
        let (moved, stepped) = slide_stepped(self.pos, size, self.vel.map(|v| v * dt), &world.arena.boxes, STEP_UP);
        self.events.stepped = stepped;
        let blocked = moved.blocked[0] || moved.blocked[2];
        self.swim_blocked = blocked;
        if moved.blocked[0] {
            self.vel[0] = 0.0;
        }
        if moved.blocked[2] {
            self.vel[2] = 0.0;
        }
        self.pos = moved.pos;
        if let Some(way) = door_at(&world.arena.ways, self.pos) {
            self.pass_door(nav, way);
        }
        let fell = -self.vel[1];
        if moved.on_ground || (moved.blocked[1] && self.vel[1] > 0.0) {
            self.vel[1] = 0.0;
        }
        self.on_ground = moved.on_ground;
        if self.on_ground && !self.was_on_ground {
            self.air_jumps = AIR_JUMPS;
            self.pending_air_jump = false;
            self.events.landed = Some(fell);
        }
        self.was_on_ground = self.on_ground;

        // Ran into something low: over it, as a player would. (Lower ledges it has just walked onto.)
        let wl = hypot(wish[0], wish[1]);
        if blocked && self.on_ground && wl > 0.5 && self.trav.is_none() {
            let rise = self.ledge(nav, wish, wl, 3.2);
            if rise > 0.05 && rise <= 1.45 {
                self.jump();
            } else if rise > 1.45 && rise <= 3.0 {
                self.jump();
                self.pending_air_jump = true;
            }
        }
        if self.pending_air_jump && !self.on_ground && self.vel[1] < 1.5 {
            self.pending_air_jump = false;
            self.air_jump([0.0; 2]);
        }
    }

    fn steer_to(&mut self, wish: [f64; 2], k: f64) {
        self.vel[0] += (wish[0] - self.vel[0]) * k;
        self.vel[2] += (wish[1] - self.vel[2]) * k;
    }

    /// How far above its feet the floor right ahead is, looking from `up` above them.
    fn ledge(&self, nav: &Nav, wish: [f64; 2], wl: f64, up: f64) -> f64 {
        let (x, z) = (self.pos[0] + (wish[0] / wl) * (RADIUS + 0.4), self.pos[2] + (wish[1] / wl) * (RADIUS + 0.4));
        nav.index.ground_below(x, z, self.pos[1] + up, 0.0) - self.pos[1]
    }

    /// `src/game/water/swim-bot.ts`: it keeps its head up, steers along its way, and leaps where a ledge
    /// is in it. The water is the players' own.
    fn swim(&mut self, dt: f64, world: &World, wish: [f64; 2]) {
        let depth = self.depth(world);
        let wl = hypot(wish[0], wish[1]);
        let mut press = self.on_ground;
        if self.swim_blocked && wl > 0.5 && depth < water::LEAP_DEPTH && self.leap_wait <= 0.0 {
            let up = self.ledge(world.nav, wish, wl, 4.0);
            if up > 0.05 && up < 4.0 {
                press = true;
                // The leap alone clears about 2.2 m.
                self.pending_air_jump = up > 1.9;
            }
        }
        let swum = water::swim(&water::Swim {
            vel: self.vel,
            depth,
            on_ground: self.on_ground,
            wish: if wl > 1e-3 { [wish[0] / wl, wish[1] / wl] } else { [0.0; 2] },
            // (With nowhere to go it counts as flat out, as in the web.)
            scale: or_one(min(1.0, wl / WALK_SPEED)),
            jump_held: true,
            jump: press,
            leap_wait: self.leap_wait,
            launched: self.clock - self.last_boost < LAUNCHED,
            dt,
        });
        self.vel = swum.vel;
        if swum.jump_handled {
            self.on_ground = false;
        }
        if swum.leapt {
            self.leap_wait = water::LEAP_COOLDOWN;
            self.air_jumps = AIR_JUMPS;
            self.events.leapt = true;
        }
        self.events.jumped |= swum.leapt || (press && swum.jump_handled && !swum.stroked);
    }

    /// Out of the other door, as fast and the same way relative to the frame. On purpose its path goes
    /// on; by accident, in a dodge, it plans again from here.
    fn pass_door(&mut self, nav: &Nav, way: &DoorWay) {
        self.pos = way.carried(self.pos);
        let [x, z] = way.turned([self.vel[0], self.vel[2]]);
        self.vel = [x, self.vel[1], z];
        self.dash_dir = way.turned(self.dash_dir);
        self.yaw = wrap(self.yaw + way.turn);
        self.events.door = Some(*way);
        self.trav = None;
        self.look = None;
        self.best = f64::INFINITY;
        self.no_better = 0.0;
        self.steer = 0.0;
        let i = self.path_at;
        let on_purpose = i > 0 && i < self.path.len() && nav.kind(self.path[i - 1], self.path[i]) == Kind::Door && {
            let [x, y, z] = sub(nav.at(self.path[i]), self.pos);
            hypot3(x, y, z) < 4.0
        };
        if on_purpose {
            self.stats.made_kind[Kind::Door as usize] += 1;
            if i + 1 < self.path.len() {
                self.path_at = i + 1;
            }
        } else {
            self.drop_way();
        }
        self.steer_at = self.path_at;
    }

    pub(super) fn jump(&mut self) {
        self.vel[1] = JUMP_SPEED;
        self.on_ground = false;
        self.dash_left = 0.0; // Out of the dash, with its speed.
        self.events.jumped = true;
    }

    /// Once more in the air, and off to a side where one is given.
    pub(super) fn air_jump(&mut self, way: [f64; 2]) {
        if self.air_jumps == 0 {
            return;
        }
        self.air_jumps -= 1;
        self.vel[1] = JUMP_SPEED;
        self.events.air_jumped = true;
        if way != [0.0; 2] {
            let len = or_one(hypot(way[0], way[1]));
            let speed = max(self.level.skill.strafe_speed * 0.8, hypot(self.vel[0], self.vel[2]));
            self.vel[0] = (way[0] / len) * speed;
            self.vel[2] = (way[1] / len) * speed;
        }
    }

    pub(super) fn dash(&mut self, way: [f64; 2]) {
        let len = hypot(way[0], way[1]);
        if len < 1e-4 {
            return;
        }
        self.dash_dir = [way[0] / len, way[1] / len];
        self.dash_left = DASH_DURATION;
        self.dash_wait = DASH_COOLDOWN;
        self.events.dashed = Some(self.dash_dir);
    }

    /// Off the floor: up and forward as a player's, and the jump in the air is back.
    pub(super) fn boost(&mut self, way: [f64; 2]) {
        if self.vel[1] < 0.0 {
            self.vel[1] = 0.0;
        }
        let len = or_one(hypot(way[0], way[1]));
        let (dx, dy, dz) = (BOOST_FORWARD_BIAS * (way[0] / len), 1.0, BOOST_FORWARD_BIAS * (way[1] / len));
        let dl = or_one(hypot3(dx, dy, dz));
        self.vel[0] = self.vel[0] * 0.4 + (dx / dl) * BOOST_IMPULSE;
        self.vel[1] += (dy / dl) * BOOST_IMPULSE;
        self.vel[2] = self.vel[2] * 0.4 + (dz / dl) * BOOST_IMPULSE;
        self.on_ground = false;
        self.air_jumps = AIR_JUMPS;
        self.boost_wait = self.level.moves.boost_cooldown;
        self.last_boost = self.clock;
        self.events.boosted = Some(self.pos);
    }
}
