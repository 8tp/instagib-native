//! Who comes when, how long they stay, and when they shoot.

use ig_sim::constants::EYE_HEIGHT;
use ig_sim::maths::{hypot, hypot3, max, min, or_one};
use ig_sim::{Aabb, Vec3, ray_box};

use super::{Event, Session, Who};
use crate::drills::{Entry, airborne, around, behind_you, head_only, next_spot, step_out, strafer};
use crate::pilots::Pilot;
use crate::robots::{Going, Key, Me, Robot, body_box, sees, wall_at};
use crate::shots::FlickWatch;
use crate::tables::{Moves, Part, Rule, tables};

/// Seconds between two looks at who is in view.
const EYES: f64 = 1.0 / 20.0;

/// k to the n, one factor after the other: a power may round as it likes.
fn shrink(k: f64, n: u32) -> f64 {
    (0..n).fold(1.0, |v, _| v * k)
}

impl Session {
    /// The next of the bots' names, all of them in a new order each time.
    fn name(&mut self) -> &'static str {
        let bots = &tables().bots;
        if self.names.is_empty() {
            self.names = (0..bots.len()).collect();
            for i in (1..self.names.len()).rev() {
                let j = (self.dice.roll() * (i + 1) as f64) as usize;
                self.names.swap(i, j);
            }
        }
        self.names.pop().map_or("", |i| &bots[i])
    }

    fn add(&mut self, e: Entry, heads_only: bool) -> &mut Robot {
        let name = self.name();
        let mut robot = Robot::new(self.made, name, e.at, e.pilot, heads_only);
        robot.key = e.key;
        self.made += 1;
        self.events.push(Event::Spawn(Who::Robot(robot.id)));
        self.robots.push(robot);
        let last = self.robots.len() - 1;
        &mut self.robots[last]
    }

    pub(super) fn remove(&mut self, i: usize) {
        let r = self.robots.remove(i);
        self.events.push(Event::Gone(Who::Robot(r.id)));
    }

    pub(super) fn step_robots(&mut self, dt: f64, me: &Me, boxes: &[Aabb]) {
        let now = self.now();
        if self.phase == super::Phase::Live {
            self.feed(now, dt, me);
        }
        let floor = if now == Part::Behind { -1.0 } else { 3.0 };
        let mut i = 0;
        while i < self.robots.len() {
            if self.step_robot(i, now, floor, dt, me, boxes) {
                self.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// True: it is gone.
    fn step_robot(&mut self, i: usize, now: Part, floor: f64, dt: f64, me: &Me, boxes: &[Aabb]) -> bool {
        let stay = self.stay(self.robots.len() - 1);
        let (t, wind_up) = (self.t, self.wind_up());
        let r = &mut self.robots[i];
        r.step(dt, boxes, me);
        if r.state == Going::Gone || r.body.pos[1] < floor {
            return true;
        }
        r.look -= dt;
        if r.look <= 0.0 {
            // Each on its own clock, so the rays never come all in one tick.
            r.look = EYES;
            r.in_view = sees(boxes, me.pos, r.body.pos);
            if r.in_view && r.seen_at.is_none() {
                r.seen_at = Some(t);
                r.watch = Some(FlickWatch::new(me.aim()));
                r.due = t + me.gun + stay;
                if now == Part::Doors {
                    r.fires = Some(t + me.gun + wind_up);
                }
            }
        }
        if let Some(watch) = &mut r.watch {
            watch.step(t, me.aim());
        }
        if r.state != Going::In {
            return false;
        }
        let hasty = matches!(now, Part::Flick | Part::Doors);
        let far = || hypot(r.body.pos[0] - me.pos[0], r.body.pos[2] - me.pos[2]) > 20.0;
        if r.fires.is_some_and(|f| t >= f) {
            r.fires = None;
            self.got_away();
            self.fire(i, me.pos, true, me.pos, boxes);
            self.robots[i].state = Going::Out;
            return now == Part::Behind;
        }
        // It never came into view, or was left behind.
        if (r.seen_at.is_none() && r.age > if hasty { 1.5 } else { 2.5 } && now != Part::Free)
            || (now == Part::Roam && far())
        {
            return true;
        }
        if (now == Part::Flick || self.rule.is_some()) && t > r.due {
            self.got_away();
            if now != Part::Flick {
                return true;
            }
            self.robots[i].state = Going::Out;
        } else if now == Part::Roam || (now == Part::Free && self.free.shoot) {
            self.shoot_back(i, me, boxes);
        }
        false
    }

    /// One got away, or got us.
    fn got_away(&mut self) {
        self.lost += 1;
        self.pace *= 0.7;
        self.ears = min(3.6, self.ears + 0.35);
        if self.rule == Some(Rule::Nomiss) || self.lives() == Some(0) {
            self.end();
        }
    }

    /// Seconds a robot stays once we see it and the gun is ready.
    fn stay(&self, others: usize) -> f64 {
        let n = self.score + self.lost;
        match self.rule {
            Some(Rule::Nomiss) => max(0.55, 2.2 * shrink(0.965, n)),
            Some(Rule::Strikes) => max(2.2, 4.5 * shrink(0.985, n)),
            _ => 1.7 + 0.9 * others as f64,
        }
    }

    /// Seconds a robot in a doorway needs before it shoots: a slow bot's at first, a very good one's
    /// after a dozen hits.
    fn wind_up(&self) -> f64 {
        max(0.58, 1.05 - 0.035 * f64::from(self.score))
    }

    fn feed(&mut self, now: Part, dt: f64, me: &Me) {
        let here = |r: &&Robot| r.state == Going::In;
        let mut count = self.robots.iter().filter(here).count();
        let youngest = self.robots.iter().rfind(here).map_or(f64::INFINITY, |r| r.age);
        match now {
            Part::Flick | Part::Doors => {
                // The next one is already on its way when one hits the last: in view about when the gun is
                // ready again, earlier the quicker one is, and then two at a time.
                let many = if now == Part::Flick && self.pace > 0.6 && self.rule.is_none() { 2 } else { 1 };
                if count >= many || me.gun > 0.62 + 0.5 * self.pace || youngest < 0.45 {
                    return;
                }
                if self.next <= 0.0 {
                    self.next = self.dice.range(0.02, 0.2);
                }
                self.next -= dt;
                if self.next > 0.0 {
                    return;
                }
                let spot = next_spot(&mut self.dice, tables().range.mark.at, self.spot, now == Part::Doors);
                self.spot = Some(spot);
                self.add(step_out(spot), false);
            }
            Part::Behind => {
                if count > 0 || me.gun > 0.55 {
                    return;
                }
                if self.next <= 0.0 {
                    self.next = self.dice.range(0.15, 0.75);
                }
                self.next -= dt;
                if self.next > 0.0 {
                    return;
                }
                let stop = (me.gun + self.ears) * 0.55;
                let fires = self.t + me.gun + self.ears;
                let entry = behind_you(&mut self.dice, me.pos, me.yaw, stop);
                self.add(entry, false).fires = Some(fires);
            }
            _ if self.rule == Some(Rule::Strikes) => {
                // Soon faster than the gun: then it is about whom one takes first.
                self.next -= dt;
                if self.next > 0.0 || count > 4 {
                    return;
                }
                self.next = max(0.85, 2.0 * shrink(0.975, self.score + self.lost));
                let taken = self.taken();
                let entry = strafer(&mut self.dice, &taken);
                self.add(entry, false);
            }
            _ => {
                let many = match now {
                    Part::Free => self.free.robots,
                    Part::Roam => 3,
                    _ if self.pace > 0.75 => 3,
                    _ => 2,
                };
                while count > many
                    && let Some(i) = self.robots.iter().rposition(|r| r.state == Going::In)
                {
                    self.remove(i);
                    count -= 1;
                }
                if count >= many {
                    return;
                }
                if self.next_zone <= 0.0 {
                    self.next_zone = if count > 0 { 0.4 - 0.3 * self.pace } else { 0.1 };
                }
                self.next_zone -= dt;
                if self.next_zone > 0.0 {
                    return;
                }
                let entry = self.somebody(now, me);
                self.add(entry, now == Part::Heads);
            }
        }
    }

    fn taken(&self) -> Vec<Key> {
        self.robots.iter().map(|r| r.key).collect()
    }

    fn somebody(&mut self, now: Part, me: &Me) -> Entry {
        let taken = self.taken();
        let d = &mut self.dice;
        match now {
            Part::Heads => head_only(d, &taken),
            Part::Air => airborne(d, &taken),
            Part::Strafe => strafer(d, &taken),
            Part::Roam => {
                let here = self.robots.iter().filter(|r| r.state == Going::In);
                let others: Vec<Vec3> = here.map(|r| r.body.pos).collect();
                around(d, me.pos, me.yaw, &others)
            }
            _ => {
                let how = match self.free.moves {
                    Moves::Mix => d.pick(&[Moves::Still, Moves::Strafe, Moves::Air]),
                    how => how,
                };
                match how {
                    Moves::Air => airborne(d, &taken),
                    Moves::Still => Entry { pilot: Pilot::Still, ..strafer(d, &taken) },
                    _ => strafer(d, &taken),
                }
            }
        }
    }

    fn shoot_back(&mut self, i: usize, me: &Me, boxes: &[Aabb]) {
        let r = &mut self.robots[i];
        match r.wait {
            _ if !r.in_view => r.wait = None,
            None => r.wait = Some(self.t + self.dice.range(0.9, 2.0)),
            Some(at) if self.t >= at => {
                r.wait = Some(self.t + self.dice.range(1.4, 2.8));
                // At where we were: who keeps moving is missed.
                let then = self.trail.front().copied().unwrap_or(me.pos);
                self.fire(i, then, false, me.pos, boxes);
            }
            Some(_) => {}
        }
    }

    /// A robot's shot at those feet. Sure: no aiming, it had its time.
    fn fire(&mut self, i: usize, at: Vec3, sure: bool, me: Vec3, boxes: &[Aabb]) {
        let r = &self.robots[i];
        let from = [r.body.pos[0], r.body.pos[1] + EYE_HEIGHT, r.body.pos[2]];
        let d = [at[0] - from[0], at[1] + 1.1 - from[1], at[2] - from[2]];
        let l = or_one(hypot3(d[0], d[1], d[2]));
        self.beam(Who::Robot(r.id), from, d.map(|v| v / l), me, sure, boxes);
    }

    pub(super) fn beam(&mut self, who: Who, from: Vec3, dir: Vec3, me: Vec3, sure: bool, boxes: &[Aabb]) -> bool {
        let wall = wall_at(boxes, from, dir, 200.0);
        let body = ray_box(from, dir, &body_box(me));
        let hit = sure || body.is_some_and(|t| t < wall);
        let end = body.filter(|_| hit).unwrap_or(wall);
        let to = [from[0] + dir[0] * end, from[1] + dir[1] * end, from[2] + dir[2] * end];
        self.events.push(Event::Fire { who, from, to, hit });
        hit
    }
}
