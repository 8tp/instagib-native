//! `src/game/training/first.ts`: the first minute: look, shoot, jump, boost, dash, one thing at a time on
//! the lane beside the hub, then into a match. Whoever is already further along the lane is further:
//! nobody has to wait for a lesson.

use std::rc::Rc;

use ig_sim::Vec3;

use crate::pilots::Pilot;
use crate::places::Places;
use crate::robots::{Me, Robot};
use crate::shots::{aim_at, between};
use crate::tables::{Step, tables};

/// Degrees: near enough to a robot to have looked at it.
const LOOKED: f64 = 9.0;
/// The floor of the range.
const DECK: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FirstEvent {
    Step(Step),
    Back(Vec3),
    /// They go and look around.
    Left,
}

#[derive(Debug)]
pub struct FirstMinute {
    pub step: Step,
    pub robot: Option<Robot>,
    pub events: Vec<FirstEvent>,
    places: Rc<Places>,
    held: f64,
    hits: usize,
}

impl FirstMinute {
    pub fn new(places: &Rc<Places>) -> FirstMinute {
        let mut first = FirstMinute {
            step: Step::Look,
            robot: None,
            events: Vec::new(),
            places: places.clone(),
            held: 0.0,
            hits: 0,
        };
        first.stand(0);
        first
    }

    fn stand(&mut self, i: usize) {
        self.robot = Some(Robot::new(i as u32, "", tables().first.robots[i], Pilot::Still, false));
    }

    /// What to do next is there; the arrow hangs over it.
    pub fn goal(&self) -> Vec3 {
        if let Some(r) = &self.robot {
            return [r.body.pos[0], r.body.pos[1] + 2.3, r.body.pos[2]];
        }
        tables().first.goals[&self.step.max(Step::Jump)]
    }

    /// Which of the two robots is up: its board stands beside it.
    pub fn up(&self) -> usize {
        self.hits.min(tables().first.robots.len() - 1)
    }

    pub fn update(&mut self, dt: f64, me: &Me) {
        let t = &tables().first;
        if let Some(r) = &mut self.robot {
            r.step(dt, &self.places.first, me);
            if self.step == Step::Look {
                let on = between(me.aim(), aim_at(me.pos, r.body.pos)) < LOOKED;
                self.held = if on { self.held + dt } else { 0.0 };
                if self.held > 0.12 {
                    self.to(Step::Shoot);
                }
            }
        }
        let [x, y, z] = me.pos;
        if me.on_ground && z >= 28.0 {
            let here = if x > 34.0 {
                Some(Step::Go)
            } else if x > 13.5 && y > DECK + 6.5 {
                Some(Step::Dash)
            } else if x > 8.5 && x < 14.5 && y > DECK + 1.0 {
                Some(Step::Boost)
            } else {
                None
            };
            if let Some(here) = here.filter(|h| *h > self.step) {
                self.to(here);
            }
        }
        if self.step == Step::Go && z < 26.0 {
            self.events.push(FirstEvent::Left);
        } else if y < DECK - 2.5 || x < t.zone.min[0] || z < t.zone.min[2] {
            self.events.push(FirstEvent::Back(t.back[&self.step]));
        }
    }

    /// The robot was hit, and is out.
    pub fn hit(&mut self) {
        self.hits += 1;
        if self.hits < tables().first.robots.len() {
            self.to(Step::Shoot);
            self.stand(self.hits);
        } else {
            self.to(Step::Jump);
        }
    }

    fn to(&mut self, step: Step) {
        if step > Step::Shoot {
            self.robot = None;
        }
        if step != self.step {
            self.events.push(FirstEvent::Step(step));
        }
        self.step = step;
    }
}
