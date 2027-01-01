//! How a bot moves while it fights: from side to side at a good range, off walls and ledges, with hops,
//! dashes and boosts that it decides on a few times a second.

use ig_sim::constants::{DASH_DURATION, DASH_SPEED, JUMP_SPEED};
use ig_sim::maths::{hypot, max, min, or_one};

use super::{Brain, CHEST, RANGE_MAX, RANGE_MIN};
use crate::nav::Nav;
use crate::{Chance, EYE, HEIGHT, RADIUS, Target, World, pick, rand};

impl Brain {
    /// Where it wants to go, in m/s.
    pub(super) fn fight(&mut self, dt: f64, world: &World, target: &Target, chance: Chance) -> [f64; 2] {
        let nav = world.nav;
        let s = self.level.skill;
        let (x, z) = (target.pos[0] - self.pos[0], target.pos[2] - self.pos[2]);
        let dist = or_one(hypot(x, z));
        let (rx, rz) = (x / dist, z / dist);

        // To higher ground that still sees the target, or on to the hill.
        let holding = self.holding();
        self.reposition -= dt;
        if self.combat_path {
            if self.path_at >= self.path.len() {
                self.combat_path = false;
            } else {
                let wish = self.follow_path(dt, world, s.strafe_speed + 1.0, chance);
                if self.combat_path {
                    return wish;
                }
            }
        } else if self.reposition <= 0.0 && self.on_ground && !holding {
            let hill = self.objective.is_some();
            self.reposition = if hill { rand(chance, 0.4, 1.4) } else { rand(chance, 2.5, 4.5) };
            let on = if hill {
                self.push_on(nav, chance)
            } else {
                chance() < s.tactics * 0.6 && self.climb(nav, target, chance)
            };
            if on {
                return self.follow_path(dt, world, s.strafe_speed + 1.0, chance);
            }
        }

        // The range, with some slack so that it does not dither at the edge.
        if self.range == 0.0 {
            if dist > RANGE_MAX + 3.0 {
                self.range = 1.0;
            } else if dist < RANGE_MIN - 1.5 {
                self.range = -1.0;
            }
        } else if (self.range == 1.0 && dist < RANGE_MAX - 1.0) || (self.range == -1.0 && dist > RANGE_MIN + 1.5) {
            self.range = 0.0;
        }
        if holding {
            self.range = 0.0;
        }

        self.juke -= dt;
        if self.juke <= 0.0 {
            self.strafe = -self.strafe;
            self.juke = rand(chance, s.juke[0], s.juke[1]);
        }
        let range = self.range;
        let way = |sign: f64| {
            let x = -rz * sign * 0.85 + rx * range * 0.75;
            let z = rx * sign * 0.85 + rz * range * 0.75;
            let l = or_one(hypot(x, z));
            [x / l, z / l]
        };
        let mut d = way(self.strafe);
        if !self.safe(nav, d) {
            let other = way(-self.strafe);
            if self.flip_wait <= 0.0 && self.safe(nav, other) {
                self.strafe = -self.strafe;
                self.juke = rand(chance, s.juke[0], s.juke[1]);
                self.flip_wait = 0.4;
                d = other;
            } else if range != 0.0 && self.safe(nav, [rx * range, rz * range]) {
                d = [rx * range, rz * range];
            } else {
                d = [0.0; 2];
            }
        }
        self.decide_move(nav, dist, [rx, rz], d, chance);
        [d[0] * s.strafe_speed, d[1] * s.strafe_speed]
    }

    /// On the hill, and not to be lured off it.
    fn holding(&self) -> bool {
        self.at_objective(self.pos[0], self.pos[2])
    }

    /// A short way to a better place: higher, in sight of the target, at a fair range.
    fn climb(&mut self, nav: &Nav, target: &Target, chance: Chance) -> bool {
        let Some(here) = nav.nearest(self.pos, 4.0, false) else { return false };
        let [tx, ty, tz] = target.pos;
        nav.near(self.pos[0], self.pos[2], 12.0, &mut self.near);
        // It has to be better than staying.
        let mut most = max(0.0, self.pos[1] - ty) * 1.2 + 1.5;
        let mut best = None;
        for _ in 0..if self.near.is_empty() { 0 } else { 14 } {
            let id = pick(&self.near, chance);
            let n = &nav.nodes[id as usize];
            let [x, y, z] = n.at;
            let r = hypot(x - tx, z - tz);
            if !n.core || !(RANGE_MIN..=RANGE_MAX + 10.0).contains(&r) {
                continue;
            }
            let score = max(0.0, min(6.0, y - ty)) * 1.2 + n.vis * 1.5 - (r - 15.0).abs() * 0.05;
            if score <= most || !nav.index.segment_clear([x, y + EYE, z], [tx, ty + CHEST, tz], 0.3) {
                continue;
            }
            (best, most) = (Some(id), score);
        }
        best.is_some_and(|to| self.take_way(nav, here, to, 600))
    }

    /// Whether a step that way ends on free and solid ground, and on the hill if it is on it.
    fn safe(&self, nav: &Nav, [dx, dz]: [f64; 2]) -> bool {
        if !self.on_ground || (dx == 0.0 && dz == 0.0) {
            return true;
        }
        let (x, z) = (self.pos[0] + dx * 1.3, self.pos[2] + dz * 1.3);
        if self.holding() && !self.at_objective(x, z) {
            return false;
        }
        let y = self.pos[1];
        nav.index.capsule_free(x, y + 0.05, z, RADIUS * 0.9, HEIGHT - 0.1)
            && y - nav.index.ground_below(x, z, y + 0.05, RADIUS * 0.4) < 1.2
    }

    /// Hops, dodges, dashes and boosts. `to`: at the target, `way`: where it is going, or nowhere.
    fn decide_move(&mut self, nav: &Nav, dist: f64, to: [f64; 2], way: [f64; 2], chance: Chance) {
        let mv = self.level.moves;
        let threatened = (dist > RANGE_MIN && dist < RANGE_MAX * 1.4) || self.shot_at > 0.0;
        if !self.on_ground {
            if self.decide <= 0.0
                && self.vel[1] < JUMP_SPEED * 0.45
                && self.air_jumps > 0
                && chance() < mv.air_jump_chance
            {
                self.decide = mv.decide_interval * rand(chance, 0.7, 1.3);
                self.air_jump(way);
            }
            return;
        }
        if self.decide > 0.0 {
            return;
        }
        self.decide = mv.decide_interval * rand(chance, 0.7, 1.3);
        let moving = way != [0.0; 2];
        let dodge = if self.shot_at > 0.0 { mv.dodge_react } else { mv.dodge_react * 0.5 };
        if threatened && moving && chance() < dodge {
            self.jump();
            return;
        }
        let holding = self.holding();
        if !holding && self.dash_wait <= 0.0 && self.dash_left <= 0.0 && chance() < mv.dash_chance {
            let d = if dist > RANGE_MAX { to } else { way };
            if d != [0.0; 2] && self.dash_safe(nav, d) {
                self.dash(d);
                return;
            }
        }
        if !holding && self.boost_wait <= 0.0 && chance() < mv.boost_chance {
            // Off the floor over the fight, and away from it when it is too close.
            let d = match moving {
                true => way,
                false if dist < RANGE_MIN => [-to[0], -to[1]],
                false => to,
            };
            let [x, y, z] = self.pos;
            if nav.index.capsule_free(x, y + 0.05, z, RADIUS, HEIGHT + 6.0) {
                self.boost(d);
                return;
            }
        }
        if moving && chance() < mv.jump_chance {
            self.jump();
        }
    }

    fn dash_safe(&self, nav: &Nav, [dx, dz]: [f64; 2]) -> bool {
        let l = or_one(hypot(dx, dz));
        let reach = DASH_SPEED * DASH_DURATION + 0.6;
        let y = self.pos[1];
        [0.5, 1.0].iter().all(|f| {
            let (x, z) = (self.pos[0] + (dx / l) * reach * f, self.pos[2] + (dz / l) * reach * f);
            nav.index.capsule_free(x, y + 0.05, z, RADIUS * 0.9, HEIGHT - 0.1)
                && y - nav.index.ground_below(x, z, y + 0.05, RADIUS * 0.4) <= 1.2
        })
    }
}
