//! Whom a bot sees, hears and remembers. It knows nothing else: where somebody really is reaches it
//! only through here.

use ig_sim::Vec3;
use ig_sim::doors::transit;
use ig_sim::maths::{atan2, exp, hypot, hypot3, max};

use super::roam::GoalKind;
use super::{Brain, CHEST, HEAD, PERCEIVE_DT};
use crate::{Chance, Target, World, rand, wrap};

/// Metres somebody coming out of a door is heard.
const DOOR_HEARD: f64 = 20.0;

/// What it knows of one enemy. By the clock of the brain.
#[derive(Clone, Copy, Debug)]
pub(super) struct Known {
    /// Where they were last, their feet.
    pub pos: Vec3,
    /// When that was.
    pub t: f64,
    pub visible: bool,
    /// When it has got over the surprise of seeing them.
    pub notice_at: f64,
    /// It went there and found nobody.
    pub checked: bool,
}

/// How an enemy really moves. Only for how fast they are, and to tell that they died.
#[derive(Clone, Copy, Debug)]
pub(super) struct Track {
    pub last: Vec3,
    pub vel: Vec3,
    frame: u64,
}

pub(super) fn of<T>(list: &[(usize, T)], id: usize) -> Option<&T> {
    list.iter().find(|e| e.0 == id).map(|e| &e.1)
}

fn of_mut<T>(list: &mut [(usize, T)], id: usize) -> Option<&mut T> {
    list.iter_mut().find(|e| e.0 == id).map(|e| &mut e.1)
}

impl Brain {
    /// Heard, and not seen: what it sees counts for more.
    pub(super) fn remember(&mut self, id: usize, pos: Vec3) {
        let t = self.clock;
        match of_mut(&mut self.known, id) {
            None => {
                let heard = Known { pos, t, visible: false, notice_at: f64::INFINITY, checked: false };
                self.known.push((id, heard));
            }
            Some(m) if m.visible => {}
            Some(m) => (m.pos, m.t, m.checked) = (pos, t, false),
        }
    }

    fn friend(&self, e: &Target) -> bool {
        self.team.is_some() && e.team == self.team
    }

    pub(super) fn look_around(&mut self, dt: f64, world: &World, targets: &[Target], chance: Chance) {
        let s = self.level.skill;
        self.perceive -= dt;
        let looks = self.perceive <= 0.0;
        if looks {
            self.perceive = max(0.0, self.perceive + PERCEIVE_DT);
        }
        let eye = self.eye();
        let k = 1.0 - exp(-12.0 * dt);
        for e in targets {
            if e.id == self.id || self.friend(e) {
                continue;
            }
            let vel = self.track(e, dt, k, world);
            let was = of_mut(&mut self.known, e.id);
            let before = was.as_deref().copied();
            if let Some(m) = was.filter(|m| m.visible) {
                (m.pos, m.t) = (e.pos, self.clock);
            }
            if !looks {
                continue;
            }
            let (dx, dz) = (e.pos[0] - self.pos[0], e.pos[2] - self.pos[2]);
            let dist = hypot3(dx, e.pos[1] - self.pos[1], dz);
            let was_visible = before.is_some_and(|m| m.visible);
            let (mut visible, mut central) = (false, true);
            if dist <= s.sight_range {
                let off = wrap(atan2(dx, dz) - self.yaw).abs();
                central = off <= s.fov * 0.5;
                if off <= s.fov || dist <= s.near_sense || was_visible {
                    let [x, y, z] = e.pos;
                    visible = world.nav.index.segment_clear(eye, [x, y + CHEST, z], 0.3)
                        || world.nav.index.segment_clear(eye, [x, y + HEAD, z], 0.2);
                }
            }
            if visible {
                let mut notice_at = before.map_or(f64::INFINITY, |m| m.notice_at);
                if !was_visible {
                    // A human beat before it reacts: shorter when it was expecting them, longer in the
                    // corner of the eye.
                    let mut r = s.reaction * rand(chance, 0.8, 1.25);
                    if before.is_some_and(|m| self.clock - m.t < 1.5) {
                        r *= 0.65;
                    }
                    if !central {
                        r *= 1.35;
                    }
                    notice_at = self.clock + r;
                }
                let seen = Known { pos: e.pos, t: self.clock, visible: true, notice_at, checked: false };
                match of_mut(&mut self.known, e.id) {
                    Some(m) => *m = seen,
                    None => self.known.push((e.id, seen)),
                }
            } else {
                if let Some(m) = of_mut(&mut self.known, e.id) {
                    m.visible = false;
                }
                // The steps of somebody running close by are heard through walls.
                let running = hypot(vel[0], vel[2]) > 4.0 && vel[1].abs() < 2.0;
                let ears = s.near_sense * 2.0;
                if running
                    && dist < world.arena.loud.as_ref().map_or(ears, |l| l.reach(&world.arena.boxes, e.pos, ears, dist))
                {
                    self.remember(e.id, e.pos);
                }
            }
        }
        self.miss_the_dead();
        let clock = self.clock;
        self.known.retain(|(_, m)| m.visible || clock - m.t <= s.memory);
    }

    /// How fast somebody is going.
    fn track(&mut self, e: &Target, dt: f64, k: f64, world: &World) -> Vec3 {
        let (frame, here) = (self.frame, self.pos);
        let Some(tr) = of_mut(&mut self.tracks, e.id) else {
            self.tracks.push((e.id, Track { last: e.pos, vel: [0.0; 3], frame }));
            return [0.0; 3];
        };
        let last = tr.last;
        let jumped = hypot(e.pos[0] - last[0], e.pos[2] - last[2]) > 6.0;
        for a in 0..3 {
            if jumped {
                tr.vel[a] = 0.0; // Came back somewhere, or through a door.
            } else {
                tr.vel[a] += ((e.pos[a] - last[a]) / dt - tr.vel[a]) * k;
            }
        }
        (tr.last, tr.frame) = (e.pos, frame);
        let vel = tr.vel;
        // Out of a door: everybody near it hears that.
        let d = [e.pos[0] - here[0], e.pos[1] - here[1], e.pos[2] - here[2]];
        if jumped && hypot3(d[0], d[1], d[2]) < DOOR_HEARD && transit(&world.arena.ways, last, e.pos, 0.15).is_some() {
            self.remember(e.id, e.pos);
        }
        vel
    }

    /// Whoever is no longer among the targets has died, or left: that is known to everybody, and that
    /// they will be back somewhere.
    fn miss_the_dead(&mut self) {
        let frame = self.frame;
        for i in 0..self.tracks.len() {
            let (id, tr) = self.tracks[i];
            if tr.frame == frame {
                continue;
            }
            self.known.retain(|m| m.0 != id);
            self.death_at = self.clock;
            match of_mut(&mut self.dead_at, id) {
                Some(at) => *at = tr.last,
                None => self.dead_at.push((id, tr.last)),
            }
            if self.engaged.is_none() {
                self.drop_idle_goal();
            }
        }
        self.tracks.retain(|(_, tr)| tr.frame == frame);
    }

    /// There is something better to do than wander about.
    pub(super) fn drop_idle_goal(&mut self) {
        if self.goal.is_some_and(|g| matches!(g.kind, GoalKind::Patrol | GoalKind::Local)) {
            self.goal = None;
        }
    }

    /// Whom to fight, as a place among the targets.
    pub(super) fn pick_target(&self, targets: &[Target]) -> Option<usize> {
        let (mut best, mut least) = (None, f64::INFINITY);
        for (i, e) in targets.iter().enumerate() {
            if self.noticed(e.id).is_none() || self.friend(e) {
                continue;
            }
            let (dx, dz) = (e.pos[0] - self.pos[0], e.pos[2] - self.pos[2]);
            let dist = hypot3(dx, e.pos[1] - self.pos[1], dz);
            let off = wrap(atan2(dx, dz) - self.yaw).abs();
            let mut score = dist + off * 10.0;
            if self.engaged == Some(e.id) {
                score -= 12.0; // The one it is fighting already.
            }
            if e.invuln {
                score += 25.0;
            }
            if score < least {
                (best, least) = (Some(i), score);
            }
        }
        best
    }

    /// What it knows of somebody it sees and has reacted to.
    fn noticed(&self, id: usize) -> Option<&Known> {
        of(&self.known, id).filter(|m| m.visible && self.clock >= m.notice_at)
    }

    pub(super) fn engage(&mut self, chance: Chance) {
        self.click = None;
        self.off_target = 0.0;
        self.combat_path = false;
        self.reposition = if self.objective.is_some() { rand(chance, 0.2, 0.8) } else { rand(chance, 1.2, 3.0) };
        self.hold = 0.0;
    }

    /// Lost them: it goes to look where they were, its crosshair on the corner for a moment yet.
    pub(super) fn disengage(&mut self) {
        self.drop_way();
        self.trav = None;
    }
}
