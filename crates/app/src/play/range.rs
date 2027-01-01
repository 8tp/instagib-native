//! The training range as a match. Everything it is and does is in `crates/training`; here it gets a player
//! with a gun, and its robots stand where ours do. The order of a tick is the range's own: what it writes
//! down for the weekly challenge is played again by the server, tick for tick.

use std::f64::consts::PI;

use ig_sim::constants::{EYE_HEIGHT, RAIL_RANGE, RAIL_START, TICK_DT};
use ig_sim::{Input, Vec3, nearest_wall, view_dir};
use ig_training::Link;
use ig_training::range::{News as Told, Range};
use ig_training::session::Who as Robot;
use ig_training::shots::Aim;

use super::{Game, News, Person, Who, along, sub};
use crate::people::{skin_named, skin_of};
use crate::world::World;

pub const MAP: &str = "training";

/// One of its robots, as of the last tick.
#[derive(Clone, Copy, Debug)]
struct Dummy {
    who: Who,
    name: &'static str,
    feet: Vec3,
    yaw: f64,
    pitch: f64,
}

#[derive(Debug)]
pub struct Drills {
    link: Link,
    robots: Vec<Dummy>,
    /// What only whoever has the pages and the settings can do.
    pub told: Vec<Told>,
}

/// A robot's number is its own only within one run of the range, and ours have to last.
fn number(run: u32, who: Robot) -> Who {
    let nth = match who {
        Robot::Robot(id) => id as usize % 99_999,
        Robot::Duel => 99_999,
    };
    Who::Bot(run as usize * 100_000 + nth)
}

impl Drills {
    pub(super) fn may_fire(&self) -> bool {
        self.link.range().is_some_and(|r| r.may_fire())
    }

    pub(super) fn name(&self, who: Who) -> Option<&'static str> {
        self.robots.iter().find(|d| d.who == who).map(|d| d.name)
    }

    /// Which of the colours it wears.
    pub(super) fn skin(&self, who: Who) -> Option<usize> {
        let name = self.name(who)?;
        let dye = ig_bots::looks::looks_of(name).iter().find(|w| w.0 == "dye");
        Some(dye.and_then(|w| skin_named(w.1)).unwrap_or_else(|| skin_of(name)))
    }

    fn see(&mut self, range: &Range) {
        self.robots.clear();
        self.robots.extend(range.robots().map(|s| Dummy {
            who: number(s.run, s.who),
            name: s.name,
            feet: s.feet,
            yaw: s.yaw + PI,
            pitch: s.pitch,
        }));
    }
}

impl Game {
    /// Into whatever the pages led to.
    pub fn training(link: &Link) -> Result<Game, String> {
        let mut game = Game::new(World::load(MAP)?);
        game.joined = true;
        // The server plays a run of the week again on boxes alone.
        debug_assert!(game.world.arena.belts.is_empty() && game.world.arena.ways.is_empty());
        link.enter(&game.world.arena, &mut game.me, &mut game.reload);
        game.before = game.me.pos;
        game.range = Some(Drills { link: link.clone(), robots: Vec::new(), told: Vec::new() });
        game.look_around();
        Ok(game)
    }

    fn look_around(&mut self) {
        if let Some(drills) = &mut self.range
            && let Some(range) = drills.link.clone().range()
        {
            drills.see(&range);
        }
    }

    /// A page or a key has changed something there: we may have to stand elsewhere.
    pub fn settle(&mut self) {
        let Some(link) = self.range.as_ref().map(|r| r.link.clone()) else { return };
        let Some(mut range) = link.range() else { return };
        range.settle(&mut self.me, &mut self.reload);
        self.take(range.news());
        drop(range);
        self.look_around();
    }

    /// One tick of it, in place of a match's.
    pub(super) fn train(&mut self, mut input: Input, now: u64) {
        let Some(link) = self.range.as_ref().map(|r| r.link.clone()) else { return };
        let Some(mut range) = link.range() else { return };
        range.hands(&mut input, &mut self.me, &mut self.reload, now as f64 / 1e6);
        self.take(range.news());
        self.go(input, range.frozen(), now);
        self.reload = (self.reload - TICK_DT).max(0.0);
        range.tick(TICK_DT, &mut self.me, &mut self.reload);
        self.take(range.news());
        drop(range);
        self.look_around();
    }

    /// A shot there. What it hits stands where it was after the last tick.
    pub(super) fn shoot_there(&mut self) {
        let Some(link) = self.range.as_ref().map(|r| r.link.clone()) else { return };
        let Some(mut range) = link.range() else { return };
        self.early = false;
        self.shot = Some((self.me.yaw, self.me.yaw));
        let (eye, aim) = (self.eye(), Aim { yaw: self.me.yaw, pitch: self.me.pitch });
        let dir = view_dir(aim.yaw, aim.pitch);
        // From the eye as it was drawn: a little behind the feet, and lower for a moment after a step up.
        let feet = [eye[0], eye[1] - EYE_HEIGHT, eye[2]];
        let from = along(eye, dir, RAIL_START);
        let wall = nearest_wall(from, dir, &self.world.walls);
        let reach = wall.map_or(RAIL_RANGE, |w| w.0);
        self.news.push(News::Shot { by: Who::Me, from, to: along(from, dir, reach), normal: wall.map(|w| w.1) });
        let run = range.robots().next().map_or(0, |r| r.run);
        for out in range.shot(&mut self.me, &mut self.reload, feet, aim, reach) {
            let victim = number(run, out.who);
            let skin = self.range.as_ref().and_then(|r| r.skin(victim)).unwrap_or(0);
            self.news.push(News::Out { victim, skin, at: out.feet, headshot: out.head });
        }
        self.take(range.news());
        drop(range);
        self.look_around();
    }

    fn take(&mut self, news: Vec<Told>) {
        for told in news {
            match told {
                Told::Moved => {
                    (self.before, self.lag) = (self.me.pos, 0.0);
                }
                Told::Beam { who, from, to } => {
                    let run = self.range.as_ref().and_then(|r| r.robots.first()).map_or(0, |d| match d.who {
                        Who::Bot(n) => (n / 100_000) as u32,
                        _ => 0,
                    });
                    let d = sub(to, from);
                    let far = d.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
                    let wall = nearest_wall(from, d.map(|v| v / far), &self.world.walls);
                    let normal = wall.filter(|w| (w.0 - far).abs() < 0.2).map(|w| w.1);
                    self.news.push(News::Shot { by: number(run, who), from, to, normal });
                }
                Told::Hurt { dead } => self.news.push(News::Struck { dead }),
                Told::Arrive(at) => self.news.push(News::Came(at)),
                Told::Sound(_) | Told::Play | Told::Sensitivity(_) => {
                    if let Some(range) = &mut self.range {
                        range.told.push(told);
                    }
                }
            }
        }
    }

    /// Its robots, in place of everybody else.
    pub(super) fn see_robots(&mut self, dt: f64, now: u64) {
        self.people.clear();
        let Some(drills) = &self.range else { return };
        self.people.extend(drills.robots.iter().map(|d| Person {
            who: d.who,
            feet: d.feet,
            vel: [0.0; 3],
            yaw: d.yaw,
            pitch: d.pitch,
            skin: drills.skin(d.who).unwrap_or(0),
            air: 0.0,
            safe: false,
            team: None,
            run: 0.0,
        }));
        self.swing(dt);
        self.follow_feet(dt, now);
    }
}
