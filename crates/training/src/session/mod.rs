//! `src/game/training/session.ts`: one run of a drill, or free practice: robots, clock, score, and every
//! shot with the place it landed. No picture and no sound in here, so a test or the server's replay can
//! run it. What happened in a tick is in `events`.

mod course;
mod duel;
mod robots;
mod shoot;

use std::collections::VecDeque;
use std::rc::Rc;

use ig_bots::Brain;
use ig_sim::maths::max;
use ig_sim::{Aabb, Vec3};

use crate::dice::Dice;
use crate::places::Places;
use crate::robots::{Going, Me, Robot};
use crate::shots::{Flick, aim_at};
use crate::tables::{Drill, Mark, Moves, Part, Rule, tables};

pub use course::Ghost;
pub use shoot::{Shot, ShotMark};

/// How free practice is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Free {
    pub robots: usize,
    pub moves: Moves,
    /// They shoot back.
    pub shoot: bool,
    /// The gun needs no time to load.
    pub fast: bool,
}

impl Default for Free {
    fn default() -> Free {
        Free { robots: 3, moves: Moves::Strafe, shoot: false, fast: false }
    }
}

/// Somebody who is drawn and can be shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Robot(u32),
    /// The bot of the duel.
    Duel,
}

#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub who: Who,
    /// What it is called, which says how it looks: [`ig_bots::looks::looks_of`].
    pub name: &'static str,
    pub pos: Vec3,
    /// 0 looks along +z.
    pub yaw: f64,
    pub pitch: f64,
    pub heads_only: bool,
    pub ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A robot shot. `hit`: we are out, or would be.
    Fire {
        who: Who,
        from: Vec3,
        to: Vec3,
        hit: bool,
    },
    Spawn(Who),
    Gone(Who),
    /// The clock starts.
    Go,
    Gate(usize),
    /// We are put there. Without a yaw we keep looking where we look.
    Back {
        pos: Vec3,
        yaw: Option<f64>,
    },
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Live,
    Done,
}

/// The way the last miss went by, for the small mark in a drill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Miss {
    pub side: f64,
    pub up: f64,
    /// Which shot it was.
    pub n: u32,
}

/// Seconds between the start and the first robot.
const LEAD: f64 = 0.9;
/// Climb and strikes.
pub const LIVES: u32 = 3;
/// Seconds; a run without a clock ends here, for a program or a wonder.
const ENOUGH: f64 = 240.0;

#[derive(Debug)]
pub struct Session {
    /// None: free practice.
    pub id: Option<Drill>,
    pub level: u32,
    pub free: Free,
    pub rule: Option<Rule>,
    pub phase: Phase,
    /// Drill time; below zero while getting ready.
    pub t: f64,
    /// Robots hit, in time.
    pub score: u32,
    pub shots: u32,
    /// Shots that hit.
    pub landed: u32,
    /// Robots that shot first or got away.
    pub lost: u32,
    pub marks: Vec<ShotMark>,
    pub flicks: Vec<Flick>,
    pub last_miss: Option<Miss>,
    pub events: Vec<Event>,
    pub robots: Vec<Robot>,
    /// Ours and the bot's.
    pub duel: [u32; 2],
    pub gate: usize,
    pub falls: u32,
    pub splits: Vec<f64>,
    /// Seconds, 0 without an end.
    pub length: f64,
    /// How quick you are, 0 to 1: the quicker, the denser they come.
    pub pace: f64,
    seed: u32,
    dice: Dice,
    places: Rc<Places>,
    /// The warm-up moves there for its last part.
    in_pit: bool,
    brain: Option<Brain>,
    brain_back: f64,
    /// Seconds until we are back, and those nobody can shoot us.
    down: f64,
    safe: f64,
    track: Vec<f64>,
    next_sample: f64,
    spot: Option<usize>,
    /// Seconds until the next one comes: two clocks, for two kinds of drills.
    next: f64,
    next_zone: f64,
    /// Numbers in the list of bots, the next one last.
    names: Vec<usize>,
    made: u32,
    part: Option<usize>,
    /// "behind": seconds until it shoots, less with every hit, more when it got us.
    ears: f64,
    /// When the gun was ready again after the last hit.
    since: f64,
    hit_time: f64,
    /// Where we were in the last 0.23 s.
    trail: VecDeque<Vec3>,
}

impl Session {
    pub fn new(places: &Rc<Places>, id: Option<Drill>, seed: u32, level: u32, rule: Option<Rule>) -> Session {
        let length = match id {
            Some(Drill::Warmup) => tables().warmup.iter().map(|w| w.seconds).sum(),
            Some(id) if rule.is_none() => id.info().seconds,
            _ => 0.0,
        };
        let mut run = Session {
            id,
            level,
            free: Free::default(),
            rule,
            phase: if id.is_none() { Phase::Live } else { Phase::Ready },
            t: match id {
                None => 0.0,
                Some(Drill::Duel) => -1.4,
                Some(_) => -LEAD,
            },
            score: 0,
            shots: 0,
            landed: 0,
            lost: 0,
            marks: Vec::new(),
            flicks: Vec::new(),
            last_miss: None,
            events: Vec::new(),
            robots: Vec::new(),
            duel: [0; 2],
            gate: 0,
            falls: 0,
            splits: Vec::new(),
            length,
            pace: 0.0,
            seed,
            dice: Dice::new(seed),
            places: places.clone(),
            in_pit: matches!(id, Some(Drill::Duel | Drill::Behind)),
            brain: None,
            brain_back: 0.0,
            down: 0.0,
            safe: 0.0,
            track: Vec::new(),
            next_sample: 0.0,
            spot: None,
            next: 0.0,
            next_zone: 0.0,
            names: Vec::new(),
            made: 0,
            part: None,
            ears: 3.2,
            since: 0.0,
            hit_time: 0.0,
            trail: VecDeque::with_capacity(16),
        };
        if id == Some(Drill::Duel) {
            run.meet(level, tables().duel.spawns[1].at);
        }
        run
    }

    /// Where this drill starts, and where it puts us back.
    pub fn mark(&self) -> Mark {
        let t = tables();
        match self.now() {
            Part::Duel => Mark { yaw: to_middle(t.duel.spawns[0].at), ..t.duel.spawns[0] },
            Part::Behind => Mark { at: t.behind.at, yaw: 0.0 },
            Part::Roam => Mark { at: t.roam.at, yaw: 0.0 },
            Part::Course => t.course.start,
            _ => t.range.mark,
        }
    }

    /// The bit of the warm-up that is on, or the drill itself.
    pub fn now(&self) -> Part {
        match self.id {
            None => Part::Free,
            Some(Drill::Warmup) => {
                let warmup = &tables().warmup;
                let mut t = max(0.0, self.t);
                let on = warmup.iter().find(|w| {
                    t -= w.seconds;
                    t < 0.0
                });
                on.unwrap_or(&warmup[warmup.len() - 1]).drill
            }
            Some(Drill::Flick) => Part::Flick,
            Some(Drill::Strafe) => Part::Strafe,
            Some(Drill::Air) => Part::Air,
            Some(Drill::Doors) => Part::Doors,
            Some(Drill::Behind) => Part::Behind,
            Some(Drill::Heads) => Part::Heads,
            Some(Drill::Duel) => Part::Duel,
            Some(Drill::Course) => Part::Course,
        }
    }

    /// We cannot move.
    pub fn frozen(&self) -> bool {
        self.down > 0.0 || (self.id == Some(Drill::Duel) && self.phase == Phase::Ready)
    }

    pub fn can_fire(&self) -> bool {
        !self.frozen() && self.phase != Phase::Done
    }

    /// Shot in a duel.
    pub fn is_down(&self) -> bool {
        self.down > 0.0
    }

    /// Lives left, where there are any.
    pub fn lives(&self) -> Option<u32> {
        self.rule.filter(|r| *r != Rule::Nomiss).map(|_| LIVES.saturating_sub(self.lost))
    }

    pub fn actors(&self) -> impl Iterator<Item = Actor> + '_ {
        let robots = self.robots.iter().map(|r| Actor {
            who: Who::Robot(r.id),
            name: r.name,
            pos: r.body.pos,
            yaw: r.yaw,
            pitch: r.pitch,
            heads_only: r.heads_only,
            ready: r.age > 0.12,
        });
        let bots = &tables().bots;
        let name = (u64::from(self.seed) + u64::from(self.rule.map_or(0, |_| self.score))) % bots.len() as u64;
        let bot = self.brain.iter().filter(|_| self.brain_back <= 0.0).map(move |b| Actor {
            who: Who::Duel,
            name: &bots[name as usize],
            pos: b.pos,
            yaw: b.yaw,
            pitch: b.pitch,
            heads_only: false,
            ready: true,
        });
        robots.chain(bot)
    }

    pub fn actor(&self, who: Who) -> Option<Actor> {
        self.actors().find(|a| a.who == who)
    }

    pub fn step(&mut self, dt: f64, me: &Me) {
        let places = self.places.clone();
        if self.phase == Phase::Done {
            let boxes = self.boxes(&places);
            self.robots.iter_mut().for_each(|r| r.step(dt, boxes, me));
            return;
        }
        let course = self.id == Some(Drill::Course);
        let before = self.t;
        if !course || self.phase == Phase::Live {
            self.t += dt;
        }
        if self.phase == Phase::Ready && !course && before < 0.0 && self.t >= 0.0 {
            self.phase = Phase::Live;
            self.events.push(Event::Go);
        }
        if self.safe > 0.0 {
            self.safe -= dt;
        }
        self.trail.push_back(me.pos);
        if self.trail.len() > 15 {
            self.trail.pop_front();
        }

        let now = self.now();
        if self.id == Some(Drill::Warmup) {
            self.next_part(now);
        }
        match now {
            Part::Course => self.step_course(me),
            Part::Duel => self.step_duel(dt, me, &places),
            _ => {
                self.step_robots(dt, me, self.boxes(&places));
                let t = tables();
                let zone = match now {
                    Part::Free => None,
                    Part::Behind => Some(&t.behind.zone),
                    Part::Roam => Some(&t.roam.zone),
                    _ => Some(&t.range.zone),
                };
                if zone.is_some_and(|z| !inside(me.pos, z, STEP)) {
                    self.events.push(Event::Back { pos: self.mark().at, yaw: None });
                }
            }
        }
        let end = if self.length > 0.0 {
            self.length
        } else if self.rule.is_some() {
            ENOUGH
        } else {
            f64::INFINITY
        };
        if self.t >= end && self.phase == Phase::Live {
            self.end();
        }
    }

    /// Mean time a hit took: from the robot in view and the gun ready (after the last hit) to the shot
    /// that got it. A miss costs its reload.
    pub fn per_hit(&self) -> Option<f64> {
        let other = matches!(self.id, Some(Drill::Duel | Drill::Course | Drill::Warmup));
        (self.landed > 0 && !other).then(|| self.hit_time / f64::from(self.landed))
    }

    fn boxes<'a>(&self, places: &'a Places) -> &'a [Aabb] {
        if self.in_pit { &places.pit.boxes } else { &places.range }
    }

    fn next_part(&mut self, now: Part) {
        let part = tables().warmup.iter().position(|w| w.drill == now);
        if part == self.part {
            return;
        }
        self.part = part;
        while !self.robots.is_empty() {
            self.remove(0);
        }
        (self.next, self.next_zone) = (0.0, 0.0);
        if part == Some(0) {
            return;
        }
        let m = self.mark();
        self.events.push(Event::Back { pos: m.at, yaw: (now == Part::Duel).then_some(m.yaw) });
        self.trail.clear();
        if now == Part::Duel {
            self.in_pit = true;
            self.safe = 1.0;
            self.meet(self.level.saturating_sub(1).max(1), tables().duel.spawns[1].at);
        }
    }

    fn end(&mut self) {
        self.phase = Phase::Done;
        self.robots.iter_mut().for_each(|r| r.state = Going::Out);
        self.events.push(Event::Done);
    }
}

/// How far below its zone somebody still counts as in it.
const STEP: f64 = 0.15;

fn inside(p: Vec3, b: &Aabb, down: f64) -> bool {
    p[0] >= b.min[0]
        && p[0] <= b.max[0]
        && p[1] >= b.min[1] - down
        && p[1] <= b.max[1]
        && p[2] >= b.min[2]
        && p[2] <= b.max[2]
}

/// The way one looks at the middle of the pit from there.
fn to_middle(at: Vec3) -> f64 {
    aim_at(at, [18.0, 0.0, 0.0]).yaw
}
