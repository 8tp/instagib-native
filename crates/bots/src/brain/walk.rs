//! How a bot gets along its path: straight across the runs it can walk, with real jumps and boosts
//! where the links say so, and a watchdog for when it gets nowhere.

use ig_sim::maths::{hypot, max, min, or_one};

use super::Brain;
use crate::nav::{Kind, Nav};
use crate::path::MOST;
use crate::{Chance, HEIGHT, RADIUS, World};

/// How hard it steers in the air during a jump it planned.
pub(super) const AIR_RATE: f64 = 9.0;
/// Metres to the next spot of the path from which on it was thrown off it. So it never heads for one
/// that is further away than a metre less.
const OFF_ROUTE: f64 = 9.0;
const STEER_MOST: f64 = OFF_ROUTE - 1.0;
/// Seconds it shuns a link it failed on.
const BAN: f64 = 20.0;

/// A jump, a boost or the like, under way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Traverse {
    kind: Kind,
    t: f64,
    air_jumped: bool,
}

/// The spot to walk at, and the way there.
struct Way {
    kind: Kind,
    target: [f64; 3],
    dx: f64,
    dz: f64,
    dist: f64,
}

impl Brain {
    /// The link that leads to the spot of the path it is after.
    fn link(&self, nav: &Nav) -> Kind {
        if self.path_at > 0 { nav.kind(self.path[self.path_at - 1], self.path[self.path_at]) } else { Kind::Walk }
    }

    /// Towards one of the path's spots, or towards the black where the link is a door: the step in there
    /// does the rest.
    fn towards(&self, nav: &Nav, kind: Kind, at: usize) -> Way {
        let mut target = nav.at(self.path[at]);
        if kind == Kind::Door && self.path_at > 0 {
            let from = self.path[self.path_at - 1];
            target = nav.doors.iter().find(|d| d.from == from).map_or(target, |d| d.aim);
        }
        let (dx, dz) = (target[0] - self.pos[0], target[2] - self.pos[2]);
        Way { kind, target, dx, dz, dist: hypot(dx, dz) }
    }

    /// Where it wants to go, in m/s.
    pub(super) fn follow_path(&mut self, dt: f64, world: &World, speed: f64, chance: Chance) -> [f64; 2] {
        let nav = world.nav;
        if self.path_at >= self.path.len() {
            return [0.0; 2];
        }
        if self.swimming(world) {
            return self.follow_afloat(dt, nav, speed);
        }
        let kind = self.link(nav);
        self.steer -= dt;
        if self.steer <= 0.0 || self.steer_at < self.path_at {
            self.cut_corners(nav, kind);
        }
        let mut w = self.towards(nav, kind, self.steer_at);

        // There: on to the next one.
        let last = self.steer_at + 1 == self.path.len();
        let above = self.pos[1] - w.target[1];
        if w.kind != Kind::Door
            && w.dist < if last { 0.7 } else { 1.1 }
            && above > -0.35
            && above < 1.2
            && (self.on_ground || above < 0.4)
        {
            if self.trav.is_some() {
                self.end_traverse(true);
            }
            self.path_at = self.steer_at + 1;
            self.steer_at = self.path_at;
            self.steer = 0.0;
            self.best = f64::INFINITY;
            self.no_better = 0.0;
            if self.path_at >= self.path.len() {
                self.combat_path = false;
                return [0.0; 2];
            }
            w = self.towards(nav, self.link(nav), self.path_at);
        }

        let rise = w.target[1] - self.pos[1];
        if let Some(wish) = self.leave_ground(dt, nav, &w, rise, speed) {
            return wish;
        }
        if !self.watchdog(dt, nav, &w, rise, chance) {
            return [0.0; 2];
        }
        // Far off the way: it fell, or was carried off.
        let lost = w.dist > OFF_ROUTE || (w.kind == Kind::Walk && rise.abs() > 2.5);
        if lost && self.on_ground && self.trav.is_none() {
            self.drop_way();
            return [0.0; 2];
        }
        if w.dist < 1e-3 {
            return [0.0; 2];
        }
        // (`last` is from before the step to the next spot, as in the web.)
        let speed = if last { speed * min(1.0, 0.35 + w.dist / 2.5) } else { speed };
        [(w.dx / w.dist) * speed, (w.dz / w.dist) * speed]
    }

    /// Heads for the furthest spot of the path it can walk to in a straight line, a few times a second.
    /// Only ever further along: looking again from the last corner made the corner itself an obstacle.
    fn cut_corners(&mut self, nav: &Nav, kind: Kind) {
        self.steer = 0.2;
        let was = self.steer_at;
        let from = self.steer_at.max(self.path_at);
        self.steer_at = from;
        if kind == Kind::Walk && self.on_ground && self.trav.is_none() {
            for j in from + 1..self.path.len().min(from + 7) {
                let at = nav.at(self.path[j]);
                if nav.kind(self.path[j - 1], self.path[j]) != Kind::Walk
                    || self.off(at) > STEER_MOST
                    || !nav.walkable(self.pos, at)
                {
                    break;
                }
                self.steer_at = j;
            }
        }
        if self.steer_at != was {
            self.best = f64::INFINITY; // Now it gets closer to another spot.
        }
    }

    /// Takes off where the path goes up or across a gap, and sees such a jump through. Some: that is all
    /// it does this tick.
    fn leave_ground(&mut self, dt: f64, nav: &Nav, w: &Way, rise: f64, speed: f64) -> Option<[f64; 2]> {
        let [x, y, z] = self.pos;
        if let Some(mut tv) = self.trav {
            tv.t += dt;
            self.trav = Some(tv);
            if self.on_ground {
                if tv.t > 0.2 {
                    // Back on the ground: up there, or not.
                    self.end_traverse(rise <= 0.3);
                }
                return None;
            }
            // The jump in the air, near the top of the first.
            let two = matches!(tv.kind, Kind::Double | Kind::Boost) && !tv.air_jumped;
            if two && self.vel[1] < 1.5 && y < w.target[1] + 0.3 && self.air_jumps > 0 {
                self.air_jump([0.0; 2]);
                self.trav = Some(Traverse { air_jumped: true, ..tv });
            }
            // Still below the landing: not in under its edge, but up first and then across.
            if rise > -0.05 && w.dist > 1e-3 {
                let look = 0.5 + hypot(self.vel[0], self.vel[2]) * 0.15;
                let (px, pz) = (x + (w.dx / w.dist) * look, z + (w.dz / w.dist) * look);
                if !nav.index.capsule_free(px, y + 0.02, pz, RADIUS * 1.15, rise + HEIGHT + 0.1) {
                    self.brake_air = true;
                    return Some([0.0; 2]);
                }
            }
            return None;
        }
        if !matches!(w.kind, Kind::Jump | Kind::Double | Kind::Boost) || !self.on_ground {
            return None;
        }
        let l = or_one(w.dist);
        let mut go = false;
        if w.kind == Kind::Jump && rise <= 0.3 {
            // A flat gap: at its edge, or late where there is no edge to be found.
            let ahead = nav.index.ground_below(x + (w.dx / l) * 0.7, z + (w.dz / l) * 0.7, y + 0.05, 0.0);
            go = y - ahead > 0.3 || w.dist < 1.2;
        } else if rise > 0.3 {
            let start = self.path_at.checked_sub(1).map(|i| nav.at(self.path[i]));
            let at_start = start.is_some_and(|a| self.off(a) < 0.6);
            let near = match w.kind {
                Kind::Boost => 3.2,
                Kind::Double => 2.6,
                _ => 2.2,
            };
            go = at_start || w.dist < near;
            if let Some(a) = start
                && go
                && !at_start
                && !nav.index.capsule_free(x, y + 0.02, z, RADIUS * 0.9, rise + HEIGHT + 0.1)
            {
                // Something is overhead here: from the link's own start, then.
                let (ax, az) = (a[0] - x, a[2] - z);
                let al = or_one(hypot(ax, az));
                return Some([(ax / al) * speed * 0.6, (az / al) * speed * 0.6]);
            }
        }
        if !go {
            return None;
        }
        if w.kind == Kind::Boost && self.clock - self.last_boost < 0.6 {
            return Some([0.0; 2]); // It waits for the next boost.
        }
        // Something between here and the landing: straight up, and across once it is above that.
        let (px, pz) = (x + (w.dx / l) * 1.2, z + (w.dz / l) * 1.2);
        let clear = nav.index.capsule_free(px, y + 0.02, pz, RADIUS * 1.1, rise + HEIGHT);
        if w.kind == Kind::Boost {
            self.boost(if clear { [w.dx, w.dz] } else { [0.0; 2] });
        } else {
            self.jump();
        }
        self.trav = Some(Traverse { kind: w.kind, t: 0.0, air_jumped: false });
        None
    }

    /// Hops when it gets no closer, then plans again, then gives the goal up, which is false.
    fn watchdog(&mut self, dt: f64, nav: &Nav, w: &Way, rise: f64, chance: Chance) -> bool {
        let left = w.dist + max(0.0, rise) * 0.5;
        if left < self.best - 0.4 {
            self.best = left;
            self.no_better = 0.0;
            return true;
        }
        self.no_better += dt;
        if self.no_better > 0.6 {
            self.stats.stuck += dt;
        }
        if self.no_better > 0.9 && self.on_ground && self.trav.is_none() && chance() < dt * 4.0 {
            self.jump();
        }
        if self.no_better <= 2.2 {
            return true;
        }
        self.no_better = 0.0;
        self.best = f64::INFINITY;
        self.ban();
        let here = nav.nearest(self.pos, 5.0, false);
        // No path any more: a jump has just failed for the second time and dropped it. The web looks for a
        // way to `undefined` then, and throws. This is the one place where we do something else: we give
        // up, as it does where there is no way.
        let goal = self.path.last().copied();
        let found = here.zip(goal).is_some_and(|(here, goal)| self.find(nav, here, goal, MOST));
        self.stats.repaths += 1;
        if found && self.search.path.len() > 1 && self.goal_fails < 2 {
            self.goal_fails += 1;
            self.set_path(nav);
            return true;
        }
        self.goal_fails = 0;
        self.drop_way();
        false
    }

    /// Afloat heights do not matter until the way out: over the top of whatever is down there, from spot
    /// to spot, and a leap where a ledge is in the way (`body.rs`).
    fn follow_afloat(&mut self, dt: f64, nav: &Nav, speed: f64) -> [f64; 2] {
        self.trav = None;
        let last = self.path.len() - 1;
        let mut target = nav.at(self.path[self.path_at]);
        let mut dist = self.off(target);
        let y = self.pos[1];
        while dist < 1.4 && target[1] < y + 0.6 && self.path_at < last {
            self.best = f64::INFINITY;
            self.path_at += 1;
            target = nav.at(self.path[self.path_at]);
            dist = self.off(target);
        }
        self.steer_at = self.path_at;
        self.steer = 0.0;
        if dist < self.best - 0.4 {
            self.best = dist;
            self.no_better = 0.0;
        } else {
            self.no_better += dt;
            if self.no_better > 0.8 {
                self.stats.stuck += dt;
            }
        }
        if (dist < 1.4 && target[1] < y + 0.6) || self.no_better > 3.0 {
            self.no_better = 0.0;
            self.best = f64::INFINITY;
            self.drop_way();
            return [0.0; 2];
        }
        [((target[0] - self.pos[0]) / dist) * speed, ((target[2] - self.pos[2]) / dist) * speed]
    }

    fn end_traverse(&mut self, made: bool) {
        let Some(tv) = self.trav.take() else { return };
        if made {
            self.stats.made += 1;
            self.stats.made_kind[tv.kind as usize] += 1;
            self.trav_fails = 0;
            return;
        }
        self.stats.failed += 1;
        self.stats.failed_kind[tv.kind as usize] += 1;
        self.trav_fails += 1;
        if self.trav_fails >= 2 && self.path_at > 0 {
            self.ban();
            self.trav_fails = 0;
            self.drop_way();
        }
    }

    /// Not this link again for a while.
    fn ban(&mut self) {
        let at = |i: usize| self.path.get(i).copied();
        let Some(link) = self.path_at.checked_sub(1).and_then(at).zip(at(self.path_at)) else { return };
        self.banned.retain(|b| b.0 != link);
        self.banned.push((link, self.clock + BAN));
    }
}
