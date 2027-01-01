//! What happens in a tick, and what a shot does.

use ig_sim::constants::{EYE_HEIGHT, HEADSHOT, PLAYER_HEIGHT, RAIL_START};
use ig_sim::{Aabb, Vec3, ray_box, view_dir};

use super::{Kill, News, Range, shot_of};
use crate::first::FirstEvent;
use crate::robots::{Me, body_box};
use crate::session::{Event, Phase, Shot, Who};
use crate::shots::Aim;
use crate::tables::{Drill, Part, SignId, Step, tables};
use crate::tape::rail;

/// Something a shot can hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    Robot(Who),
    Sign(SignId),
    /// The last board of the first minute: into a match.
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub what: What,
    pub head: bool,
    /// From where the rail begins.
    pub far: f64,
}

impl Range {
    pub(super) fn step_run(&mut self, dt: f64, me: &Me) {
        // Under the gate of the course and over its line: the clock runs, wherever we came from.
        let line = &tables().course.line;
        let [x, y, z] = me.pos;
        let here = y > line.min[1] - 0.2 && z > line.min[2] && z < line.max[2];
        if self.drill().is_none() && here && self.last_x >= line.max[0] && x < line.max[0] && x > line.min[0] - 1.0 {
            self.start_run(Drill::Course, true, None);
        }
        self.last_x = x;

        self.run.step(dt, me);
        if self.run.phase == Phase::Done {
            self.since += dt;
        }
        self.hear();
        if self.run.id == Some(Drill::Course) {
            self.time += dt;
        }
    }

    fn hear(&mut self) {
        for event in std::mem::take(&mut self.run.events) {
            self.happened(event);
        }
    }

    fn happened(&mut self, event: Event) {
        match event {
            Event::Fire { who, from, to, hit } => {
                self.news.push(News::Beam { who, from, to });
                if hit {
                    self.news.push(News::Hurt { dead: self.run.is_down() });
                }
            }
            Event::Back { pos, yaw } => {
                self.place = Some((pos, yaw));
                if let Some(tape) = &mut self.tape {
                    tape.moved();
                }
                self.ready |= self.run.now() == Part::Duel;
            }
            Event::Spawn(who) => {
                let seen = matches!(self.run.now(), Part::Free | Part::Strafe | Part::Air | Part::Heads | Part::Roam);
                if let Some(a) = self.run.actor(who).filter(|_| seen) {
                    self.news.push(News::Arrive(a.pos));
                }
            }
            Event::Gone(_) => {}
            Event::Go => self.sound("uiConfirm"),
            Event::Gate(_) => self.sound("sting.objective"),
            Event::Done => self.finish(),
        }
    }

    pub(super) fn step_first(&mut self, dt: f64, me: &Me) {
        let Some(first) = &mut self.first else { return };
        first.update(dt, me);
        self.time += dt;
        for event in std::mem::take(&mut first.events) {
            match event {
                FirstEvent::Back(pos) => self.place = Some((pos, None)),
                FirstEvent::Left => self.stop(),
                FirstEvent::Step(Step::Go) => self.sound("sting.victory"),
                FirstEvent::Step(Step::Shoot) => self.sound("uiClick"),
                FirstEvent::Step(_) => self.sound("sting.objective"),
            }
        }
    }

    /// Whom and what a shot meets on its way, the nearest first. It goes through all of them.
    pub fn hits(&self, feet: Vec3, aim: Aim, reach: f64) -> Vec<Hit> {
        let dir = view_dir(aim.yaw, aim.pitch);
        let eye = [feet[0], feet[1] + EYE_HEIGHT, feet[2]];
        let from = [0, 1, 2].map(|i| eye[i] + dir[i] * RAIL_START);
        let meets = |zone: &Aabb| ray_box(from, dir, zone).filter(|t| *t > 0.0 && *t < reach);
        let mut hits = Vec::new();
        for a in self.actors().filter(|a| a.ready && self.run.phase != Phase::Done) {
            if let Some(far) = meets(&body_box(a.pos)) {
                let head = from[1] + dir[1] * far >= a.pos[1] + PLAYER_HEIGHT * HEADSHOT;
                hits.push(Hit { what: What::Robot(a.who), head, far });
            }
        }
        if let Some(far) = self.play_board().as_ref().and_then(meets) {
            hits.push(Hit { what: What::Play, head: false, far });
        }
        for sign in self.signs_to_hit() {
            if let Some(far) = meets(&sign.zone) {
                hits.push(Hit { what: What::Sign(sign.id), head: false, far });
            }
        }
        hits.sort_by(|a, b| a.far.total_cmp(&b.far));
        hits
    }

    /// `at`: our feet by now.
    pub(super) fn shoot(&mut self, at: Vec3, feet: Vec3, aim: Aim, reach: f64) -> Vec<Kill> {
        if self.run.phase == Phase::Done {
            if self.week.is_none() {
                self.stop();
            }
            return Vec::new();
        }
        let hits = self.hits(feet, aim, reach);
        if self.first.is_some() {
            return self.shoot_first(&hits);
        }
        if let Some(Hit { what: What::Sign(id), .. }) = hits.first() {
            self.sign(*id);
            return Vec::new();
        }
        let (feet, aim, hits, end) = match &mut self.tape {
            Some(tape) => {
                // What is on the tape is what counts.
                let (feet, aim) = tape.shot(at, feet, aim);
                let (hits, end) = rail(&self.run, &self.places.all, feet, aim);
                (feet, aim, hits, end)
            }
            None => {
                let dir = view_dir(aim.yaw, aim.pitch);
                let far = RAIL_START + reach;
                let end = [feet[0] + dir[0] * far, feet[1] + EYE_HEIGHT + dir[1] * far, feet[2] + dir[2] * far];
                (feet, aim, hits.iter().filter_map(shot_of).collect(), end)
            }
        };
        let before: Vec<(Who, Vec3)> = self.run.actors().map(|a| (a.who, a.pos)).collect();
        let out = self.run.shoot(feet, aim, &hits, end);
        // They are for the page after a drill. Free practice has none, and may go on for an evening.
        if self.run.id.is_none() {
            self.run.marks.clear();
        }
        // That was the end of it, which may be left or started over before the next tick. Whatever else a shot
        // does waits for that tick, for there the server has it, too.
        if self.run.phase == Phase::Done {
            self.hear();
        }
        let stood = |h: &Shot| before.iter().find(|b| b.0 == h.who).map(|b| b.1);
        out.iter().filter_map(|h| Some(Kill { who: h.who, feet: stood(h)?, head: h.head })).collect()
    }

    fn shoot_first(&mut self, hits: &[Hit]) -> Vec<Kill> {
        if hits.iter().any(|h| h.what == What::Play) {
            self.play();
            return Vec::new();
        }
        let Some(first) = &mut self.first else { return Vec::new() };
        let Some(robot) = &first.robot else { return Vec::new() };
        let (who, feet) = (Who::Robot(robot.id), robot.body.pos);
        let Some(hit) = hits.iter().find(|h| h.what == What::Robot(who)) else { return Vec::new() };
        first.hit();
        vec![Kill { who, feet, head: hit.head }]
    }
}
