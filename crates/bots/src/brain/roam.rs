//! Where a bot goes when it is not fighting: after somebody it lost, to where somebody will come back,
//! to the mode's hill, or about the good places of the map.

use ig_sim::Vec3;
use ig_sim::maths::{atan2, cos, hypot, max, min, sin};

use super::{Brain, CHEST, Look, see};
use crate::nav::Nav;
use crate::path::{MOST, Taste};
use crate::spawns::rank_spawns;
use crate::{Chance, EYE, Objective, World, pick, rand, wrap};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GoalKind {
    /// To good ground, and there it stays a moment.
    Patrol,
    /// To where somebody was last.
    Hunt,
    /// To where it sees a spawn.
    Spawn,
    /// Only a few steps.
    Local,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Goal {
    pub kind: GoalKind,
    node: u32,
    /// Where it expects trouble on the way.
    pub look: Option<Vec3>,
    /// Seconds it stays.
    hold: f64,
    /// Whom it hunts.
    id: Option<usize>,
    /// No two goals of a bot have the same, and none has 0.
    pub number: u32,
}

impl Goal {
    fn new(kind: GoalKind, node: u32, hold: f64) -> Goal {
        Goal { kind, node, look: None, hold, id: None, number: 0 }
    }
}

/// Knows enough of the map to aim early.
const PRE_AIM: f64 = 0.35;

impl Brain {
    pub(super) fn roam(&mut self, dt: f64, world: &World, chance: Chance) -> [f64; 2] {
        let nav = world.nav;
        // It holds a spot and looks about, then it moves on.
        if self.hold > 0.0 {
            self.hold -= dt;
            self.glance -= dt;
            if self.glance <= 0.0 {
                self.pick_glance(nav, chance);
            }
            if self.hold > 0.0 {
                return [0.0; 2];
            }
            self.goal = None;
        }
        if self.goal.is_none() || self.path_at >= self.path.len() {
            if self.goal.is_some() {
                self.arrive(nav, chance);
            }
            if self.hold > 0.0 {
                return [0.0; 2];
            }
            self.choose_goal(world, chance);
        }
        let Some(mut g) = self.goal else { return [0.0; 2] };
        let tactics = self.level.skill.tactics;
        if let (GoalKind::Hunt, Some(id)) = (g.kind, g.id) {
            let Some(pos) = see::of(&self.known, id).map(|m| m.pos) else {
                self.goal = None;
                return [0.0; 2];
            };
            // They have moved on: a new plan.
            let at = nav.at(g.node);
            if hypot(pos[0] - at[0], pos[2] - at[2]) > 6.0 && self.on_ground {
                self.goal = None;
                return [0.0; 2];
            }
            if tactics >= PRE_AIM && g.look.is_some() {
                let now = [pos[0], pos[1] + CHEST, pos[2]];
                g.look = Some(now);
                self.goal = Some(g);
                // In the web these are one and the same object.
                if let Some(look) = self.look.as_mut().filter(|l| l.goal == g.number) {
                    look.at = now;
                }
            }
        }
        // Its crosshair is where trouble should come from, once that is about ahead.
        if let (Some(at), true) = (g.look, tactics >= PRE_AIM) {
            let (dx, dz) = (at[0] - self.pos[0], at[2] - self.pos[2]);
            let moving = hypot(self.vel[0], self.vel[2]) > 1.0;
            let way = if moving { atan2(self.vel[0], self.vel[2]) } else { self.yaw };
            if wrap(atan2(dx, dz) - way).abs() < 1.6 && hypot(dx, dz) < 45.0 {
                self.look = Some(Look { at, goal: g.number });
            } else if self.glance <= 0.0 {
                self.look = None;
            }
        } else if self.glance <= 0.0 {
            self.look = None;
        }
        let idle = matches!(g.kind, GoalKind::Patrol | GoalKind::Local);
        let speed = self.level.skill.move_speed;
        self.follow_path(dt, world, if idle { speed * 0.9 } else { speed }, chance)
    }

    fn choose_goal(&mut self, world: &World, chance: Chance) {
        let nav = world.nav;
        let tactics = self.level.skill.tactics;
        let Some(here) = nav.nearest(self.pos, 5.0, false) else {
            // Nowhere on the map, in the air or wedged in: to the nearest spot there is.
            if let Some(near) = nav.nearest(self.pos, 14.0, false) {
                self.search.path.clear();
                self.search.path.push(near);
                self.set_goal(nav, Goal::new(GoalKind::Local, near, 0.0));
            }
            return;
        };
        // What the mode wants: there, and then about on it.
        if let Some(o) = self.objective {
            let inside = self.at_objective(self.pos[0], self.pos[2]);
            if let Some(node) = self.objective_node(nav, &o, chance) {
                let goal = if inside {
                    Goal::new(GoalKind::Local, node, rand(chance, 0.3, 1.2))
                } else {
                    Goal::new(GoalKind::Patrol, node, 0.0)
                };
                if self.plan_to(nav, here, goal) {
                    return;
                }
            }
        }
        // Whom it lost last, unless it has been there.
        let mut best: Option<usize> = None;
        for (i, (_, m)) in self.known.iter().enumerate() {
            if !m.visible && !m.checked && best.is_none_or(|b| m.t > self.known[b].1.t) {
                best = Some(i);
            }
        }
        if let Some(i) = best {
            let (id, m) = self.known[i];
            if let Some(node) = nav.nearest(m.pos, 6.0, true) {
                let look = Some([m.pos[0], m.pos[1] + CHEST, m.pos[2]]);
                let hold = rand(chance, 0.4, 1.2);
                let goal = Goal { look, id: Some(id), ..Goal::new(GoalKind::Hunt, node, hold) };
                if self.plan_to(nav, here, goal) {
                    return;
                }
            }
            self.known[i].1.checked = true;
        }
        // Somebody has just died and will be back: it covers the place.
        if self.clock - self.death_at < 5.0 && chance() < tactics * 0.75 {
            self.death_at = f64::NEG_INFINITY;
            if self.watch_spawn(world, here, chance) {
                return;
            }
        }
        // About the map: good ground for those who think, anywhere for the rest.
        for _ in 0..3 {
            let Some(node) = self.pick_patrol(nav, chance) else { break };
            let vis = nav.nodes[node as usize].vis;
            let hold = rand(chance, 0.2, 0.7) + tactics * vis * rand(chance, 0.8, 2.4);
            if self.plan_to(nav, here, Goal::new(GoalKind::Patrol, node, hold)) {
                return;
            }
        }
        // No way anywhere: a few steps.
        nav.near(self.pos[0], self.pos[2], 10.0, &mut self.near);
        self.near.retain(|i| nav.nodes[*i as usize].core);
        if !self.near.is_empty() {
            let node = pick(&self.near, chance);
            self.plan_to(nav, here, Goal::new(GoalKind::Local, node, 0.3));
        }
    }

    /// Whether somebody standing there would be on the hill.
    pub(super) fn at_objective(&self, x: f64, z: f64) -> bool {
        let Some(o) = self.objective.filter(|o| (self.pos[1] - o.pos[1]).abs() <= 3.4) else { return false };
        let (dx, dz) = ((x - o.pos[0]).abs(), (z - o.pos[2]).abs());
        match o.size {
            Some([w, d]) => dx <= w / 2.0 && dz <= d / 2.0,
            None => hypot(dx, dz) <= o.radius,
        }
    }

    fn objective_node(&mut self, nav: &Nav, o: &Objective, chance: Chance) -> Option<u32> {
        nav.near(o.pos[0], o.pos[2], max(1.5, o.radius * 0.8), &mut self.near);
        self.near.retain(|i| {
            let n = &nav.nodes[*i as usize];
            n.core && (n.at[1] - o.pos[1]).abs() < 2.5
        });
        if self.near.is_empty() { nav.nearest(o.pos, 8.0, true) } else { Some(pick(&self.near, chance)) }
    }

    /// In a fight away from the hill: on with it, shooting on the run.
    pub(super) fn push_on(&mut self, nav: &Nav, chance: Chance) -> bool {
        let Some(o) = self.objective else { return false };
        let Some(here) = nav.nearest(self.pos, 4.0, false) else { return false };
        let Some(node) = self.objective_node(nav, &o, chance) else { return false };
        self.take_way(nav, here, node, MOST)
    }

    /// Goes there in the middle of a fight, if there is a way.
    pub(super) fn take_way(&mut self, nav: &Nav, from: u32, to: u32, most: usize) -> bool {
        if !self.find(nav, from, to, most) || self.search.path.len() < 2 {
            return false;
        }
        self.set_path(nav);
        self.combat_path = true;
        true
    }

    /// The way is in `search.path` then.
    pub(super) fn find(&mut self, nav: &Nav, from: u32, to: u32, most: usize) -> bool {
        let taste = Taste { kind_cost: &self.level.kind_cost, banned: &self.banned, most };
        self.search.find(nav, from, to, taste)
    }

    fn plan_to(&mut self, nav: &Nav, from: u32, goal: Goal) -> bool {
        let found = self.find(nav, from, goal.node, MOST);
        self.stats.repaths += 1;
        if !found {
            self.goal_fails += 1;
            return false;
        }
        self.goal_fails = 0;
        self.set_goal(nav, goal);
        true
    }

    /// With the way to it in `search.path`.
    fn set_goal(&mut self, nav: &Nav, goal: Goal) {
        self.goals += 1;
        self.goal = Some(Goal { number: self.goals, ..goal });
        self.set_path(nav);
        if matches!(goal.kind, GoalKind::Patrol | GoalKind::Spawn) {
            if self.recent_goals.len() == 5 {
                self.recent_goals.remove(0);
            }
            self.recent_goals.push(nav.at(goal.node));
        }
    }

    pub(super) fn set_path(&mut self, nav: &Nav) {
        std::mem::swap(&mut self.path, &mut self.search.path);
        self.path_at = 0;
        if self.path.len() > 1 {
            // The first spot is the one it stands on, mostly.
            let first = nav.at(self.path[0]);
            if self.off(first) < 1.6 && (first[1] - self.pos[1]).abs() < 0.5 {
                self.path_at = 1;
            }
        }
        self.steer_at = self.path_at;
        self.steer = 0.0;
        self.trav = None;
        self.trav_fails = 0;
        self.best = f64::INFINITY;
        self.no_better = 0.0;
    }

    fn arrive(&mut self, nav: &Nav, chance: Chance) {
        self.path.clear();
        let Some(g) = self.goal.take() else { return };
        if let (GoalKind::Hunt, Some(id)) = (g.kind, g.id)
            && let Some((_, m)) = self.known.iter_mut().find(|k| k.0 == id)
        {
            m.checked = true;
        }
        self.hold = g.hold;
        if let (GoalKind::Spawn, Some(at)) = (g.kind, g.look) {
            self.look = Some(Look { at, goal: g.number });
            self.glance = g.hold;
        } else if g.hold > 0.3 {
            self.pick_glance(nav, chance);
        }
    }

    /// While it holds a spot: down a long open line, at some good place far off.
    fn pick_glance(&mut self, nav: &Nav, chance: Chance) {
        let eye = self.eye();
        for _ in 0..8 {
            let good = &nav.power[..nav.power.len().min(200)];
            let roll = chance();
            let Some(id) = good.get((roll * good.len() as f64) as usize) else { break };
            let [x, y, z] = nav.at(*id);
            let d = hypot(x - eye[0], z - eye[2]);
            let at = [x, y + CHEST, z];
            if !(8.0..=55.0).contains(&d) || !nav.index.segment_clear(eye, at, 0.3) {
                continue;
            }
            self.look = Some(Look { at, goal: 0 });
            self.glance = rand(chance, 0.7, 1.8);
            return;
        }
        // Nothing of the kind: over the shoulder.
        let a = self.yaw + rand(chance, -2.0, 2.0);
        self.look = Some(Look { at: [eye[0] + sin(a) * 10.0, eye[1], eye[2] + cos(a) * 10.0], goal: 0 });
        self.glance = rand(chance, 0.6, 1.4);
    }

    fn pick_patrol(&mut self, nav: &Nav, chance: Chance) -> Option<u32> {
        let tactics = self.level.skill.tactics;
        if nav.core.is_empty() {
            return None;
        }
        let pool = if tactics > 0.3 && chance() < tactics {
            let best = (nav.power.len() as f64 * 0.15) as usize;
            &nav.power[..best.max(40).min(nav.power.len())]
        } else {
            &nav.core
        };
        let (mut best, mut most) = (None, f64::NEG_INFINITY);
        for _ in 0..14 {
            let id = pick(pool, chance);
            let n = &nav.nodes[id as usize];
            let d = self.off(n.at);
            let high = min(1.0, (n.at[1] - nav.index.floor_y) / 8.0);
            let mut score = chance() * 1.5 + tactics * (n.vis * 2.5 + high);
            if d < 10.0 {
                score -= 2.5;
            }
            if d > 55.0 {
                score -= (d - 55.0) * 0.06;
            }
            for r in &self.recent_goals {
                if hypot(r[0] - n.at[0], r[2] - n.at[2]) < 12.0 {
                    score -= 1.5;
                }
            }
            if score > most {
                (best, most) = (Some(id), score);
            }
        }
        best
    }

    /// To where it sees the spawn somebody will most likely come back at: it does the sums the game does.
    fn watch_spawn(&mut self, world: &World, here: u32, chance: Chance) -> bool {
        let nav = world.nav;
        // The sharp ones reckon with where everybody is, the rest with what they know.
        self.avoid.clear();
        self.avoid.push(self.pos);
        if self.level.skill.tactics >= 0.8 {
            self.avoid.extend(self.tracks.iter().map(|(_, t)| t.last));
        } else {
            self.avoid.extend(self.known.iter().map(|(_, m)| m.pos));
        }
        self.avoid.extend(self.dead_at.drain(..).map(|(_, at)| at));
        rank_spawns(world.arena, &self.avoid, chance, &mut self.spawns);
        // Of the three likeliest the one nearest to it.
        let mut nearest: Option<(Vec3, f64)> = None;
        for s in self.spawns.iter().take(3) {
            let d = self.off(s.at);
            if nearest.is_none_or(|n| d < n.1) {
                nearest = Some((s.at, d));
            }
        }
        let Some((spawn, _)) = nearest else { return false };
        let look = [spawn[0], spawn[1] + CHEST, spawn[2]];
        nav.near(spawn[0], spawn[2], 24.0, &mut self.near);
        let (mut best, mut most) = (None, f64::NEG_INFINITY);
        for _ in 0..if self.near.is_empty() { 0 } else { 40 } {
            let id = pick(&self.near, chance);
            let n = &nav.nodes[id as usize];
            let [x, y, z] = n.at;
            let r = hypot(x - spawn[0], z - spawn[2]);
            if !n.core || r < 9.0 {
                continue;
            }
            let score =
                n.vis * 1.5 + min(4.0, max(0.0, y - spawn[1])) * 0.3 - (r - 15.0).abs() * 0.1 - self.off(n.at) * 0.02;
            if score <= most || !nav.index.segment_clear([x, y + EYE, z], look, 0.3) {
                continue;
            }
            (best, most) = (Some(id), score);
        }
        let Some(node) = best else { return false };
        let hold = rand(chance, 1.5, 3.5);
        self.plan_to(nav, here, Goal { look: Some(look), ..Goal::new(GoalKind::Spawn, node, hold) })
    }
}
