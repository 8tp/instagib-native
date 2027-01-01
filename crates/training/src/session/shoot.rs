//! We shoot: who is out, and where the shot landed beside whom it was meant for.

use ig_sim::Vec3;
use ig_sim::constants::{EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS, RAIL_COOLDOWN};
use ig_sim::maths::{hypot, max, min};

use super::duel::YOU;
use super::{Actor, Miss, Phase, Session, Who};
use crate::shots::{Aim, aim_at, between, flick, landed, runs, wrap};
use crate::tables::{Part, Rule};

/// Somebody the rail went through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub who: Who,
    pub head: bool,
}

/// Where a shot landed beside its robot, in metres. `x`: more is too far (ahead of one that runs, past
/// one we turned to), less is not far enough. `y`: above the feet. `wall`: right on it, but something
/// stood in front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShotMark {
    pub x: f64,
    pub y: f64,
    pub hit: bool,
    pub head: bool,
    pub wall: bool,
}

impl Session {
    /// `hits`: whom the rail went through, the nearest first; `end`: where it stopped. Returns who is out.
    pub fn shoot(&mut self, me: Vec3, aim: Aim, hits: &[Shot], end: Vec3) -> Vec<Shot> {
        if self.phase == Phase::Done {
            return Vec::new();
        }
        if let Some(brain) = &mut self.brain {
            let eye = [me[0], me[1] + EYE_HEIGHT, me[2]];
            brain.hear(eye, end, YOU, None, &mut || self.dice.roll());
        }
        let counts = |h: &&Shot| self.actor(h.who).is_some_and(|a| !a.heads_only || h.head);
        let out: Vec<Shot> = hits.iter().filter(counts).copied().collect();
        self.shots += 1;
        self.landed += u32::from(!out.is_empty());

        let mut wall = false;
        if let Some(meant) = self.meant(me, aim, hits, &out) {
            wall = self.judge(me, aim, hits, &out, end, &meant);
        }
        if !out.is_empty() {
            self.since = self.t + RAIL_COOLDOWN;
        } else if self.rule == Some(Rule::Nomiss) && self.phase == Phase::Live && !wall {
            self.end();
        }
        for h in &out {
            self.score += 1;
            match h.who {
                Who::Duel => self.beat(),
                Who::Robot(id) => {
                    if let Some(i) = self.robots.iter().position(|r| r.id == id) {
                        self.remove(i);
                    }
                }
            }
        }
        out
    }

    /// Whom it was meant for: the one it hit, or the nearest to the crosshair.
    fn meant(&self, me: Vec3, aim: Aim, hits: &[Shot], out: &[Shot]) -> Option<Actor> {
        if let Some(h) = out.first().or(hits.first())
            && let Some(a) = self.actor(h.who)
        {
            return Some(a);
        }
        let (mut near, mut meant) = (30.0, None);
        for a in self.actors() {
            let hidden = self.robots.iter().any(|r| Who::Robot(r.id) == a.who && !r.in_view);
            let off = between(aim, aim_at(me, a.pos)) + if hidden { 20.0 } else { 0.0 };
            if off < near {
                (near, meant) = (off, Some(a));
            }
        }
        meant
    }

    /// Notes where it landed. True: it was right on it, but something stood in front.
    fn judge(&mut self, me: Vec3, aim: Aim, hits: &[Shot], out: &[Shot], end: Vec3, meant: &Actor) -> bool {
        let (t, now) = (self.t, self.now());
        let [x, y] = landed(me, aim, meant.pos);
        let goal = aim_at(me, meant.pos);
        let robot = self.robots.iter_mut().find(|r| Who::Robot(r.id) == meant.who);
        let vel = match (&robot, &self.brain) {
            (Some(r), _) => r.body.vel,
            (None, Some(b)) => b.vel,
            (None, None) => [0.0; 3],
        };
        let start = robot.as_ref().and_then(|r| r.watch.as_ref()).map(|w| w.start);
        let mut way = runs(me, meant.pos, vel);
        if way == 0.0
            && let Some(start) = start
            && between(start, goal) > 4.0
        {
            // The way one turned.
            way = if wrap(goal.yaw - start.yaw) < 0.0 { 1.0 } else { -1.0 };
        }
        let hit = !out.is_empty();
        let short = hypot(end[0] - me[0], end[2] - me[2]) < hypot(meant.pos[0] - me[0], meant.pos[2] - me[2]);
        let wall = hits.is_empty() && x.abs() < PLAYER_RADIUS && y > 0.0 && y < PLAYER_HEIGHT && short;
        let head = out.first().is_some_and(|h| h.head);
        self.marks.push(ShotMark { x: x * if way == 0.0 { 1.0 } else { way }, y, hit, head, wall });
        if !hit && !wall {
            self.last_miss = Some(Miss { side: x, up: y - if meant.heads_only { 1.6 } else { 1.0 }, n: self.shots });
        }
        let mut seen = None;
        if let Some(r) = robot {
            seen = r.seen_at;
            // Standing still, the first shot at it, straight off the flick.
            if let Some(watch) = &r.watch
                && !r.tried
                && hypot(r.body.vel[0], r.body.vel[2]) < 3.0
                && matches!(now, Part::Flick | Part::Doors)
                && watch.straight(t)
            {
                self.flicks.extend(flick(watch.start, aim, goal, hit));
            }
            r.tried = true;
        }
        if hit {
            let took = max(0.0, t - max(seen.unwrap_or(t), self.since));
            self.hit_time += took;
            self.pace += (max(0.0, min(1.0, (1.05 - took) / 0.75)) - self.pace) * 0.35;
            self.ears = max(1.3, self.ears - 0.16);
        }
        wall
    }

    /// Whom a shot goes through, the nearest first, and where it ends: as the gun of the game has it,
    /// which starts 0.3 m in front of the eye.
    pub fn rail(&self, feet: Vec3, aim: Aim) -> (Vec<Shot>, Vec3) {
        crate::tape::rail(self, &self.places.all, feet, aim)
    }
}
