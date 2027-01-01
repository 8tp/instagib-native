//! Matches without a server: the web game's bots (`ig-bots`), and what the server does otherwise in
//! each mode. Also the company one has while alone in a match that others may still join.

use ig_bots::hill::HillWays;
use ig_bots::{Fired, Nav, PLAYER, Squad, Strike, Target, World, skill};
use ig_net::message::{Mode, Place};
use ig_sim::hill::{Fighter, HillEvent, HillKill, HillMatch, TEAMS_FROM};
use ig_sim::spawns::{Memory, Place as Spot};
use ig_sim::{Arena, Vec3, constants::TICK_DT, doors};

/// xorshift: the same numbers for the same start, which the tests like.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed | 1)
    }

    /// 0 to 1.
    pub fn roll(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn pick<'a, T>(&mut self, list: &'a [T]) -> &'a T {
        &list[((self.roll() * list.len() as f64) as usize).min(list.len() - 1)]
    }
}

/// What somebody wants who plays alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Against {
    pub mode: Mode,
    pub bots: usize,
    /// Easy, medium or hard: 0 to 2.
    pub skill: u8,
}

/// Where a bot stands, and which way it looks as a player would say it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stand {
    pub feet: Vec3,
    pub yaw: f64,
    pub pitch: f64,
}

pub struct Solo {
    pub against: Against,
    pub squad: Squad,
    /// Only until somebody else comes into the match we have on a server.
    pub practice: bool,
    pub hill: Option<HillMatch>,
    /// The hills as a server would name them.
    places: Vec<Place>,
    nav: Nav,
    ways: Option<HillWays>,
    /// Where each was a tick ago.
    before: Vec<Stand>,
    up: Vec<Fighter>,
}

fn stand(brain: &ig_bots::Brain) -> Stand {
    Stand { feet: brain.pos, yaw: brain.yaw + std::f64::consts::PI, pitch: brain.pitch }
}

impl Solo {
    /// The bots keep away from where we begin, which is the map's first spot.
    pub fn new(arena: &Arena, against: Against, dice: &mut Dice) -> Solo {
        let level = [skill::EASY, skill::MEDIUM, skill::HARD][usize::from(against.skill).min(2)];
        let bots = if against.mode == Mode::Duel { against.bots.min(1) } else { against.bots };
        let nav = Nav::new(arena);
        let levels = vec![level; bots];
        let chance = &mut || dice.roll();
        let mut squad = Squad::new(&World::new(arena, &nav, 0.0), &levels, arena.spawn, chance);
        let teams = against.mode == Mode::Tdm || against.mode == Mode::Hill && bots + 1 >= TEAMS_FROM;
        squad.set_teams(teams);
        let hill = (against.mode == Mode::Hill).then(|| HillMatch::new(&arena.hills, bots + 1, teams, chance));
        let hill = hill.flatten();
        let places = arena.hills.iter().map(|h| {
            let ([x, y, z], [w, d]) = (h.at, h.size);
            Place { id: h.id.clone(), x, y, z, w, d }
        });
        Solo {
            against,
            practice: false,
            before: squad.bots.iter().map(|b| stand(&b.brain)).collect(),
            places: places.collect(),
            ways: hill.is_some().then(|| HillWays::new(arena, &nav)),
            up: Vec::with_capacity(bots + 1),
            hill,
            squad,
            nav,
        }
    }

    pub fn teams(&self) -> bool {
        self.squad.bots.iter().any(|b| b.brain.team.is_some())
    }

    /// The score that ends the match.
    pub fn limit(&self) -> u32 {
        match (&self.hill, self.against.mode) {
            _ if self.practice => 0,
            (Some(hill), _) => hill.limit,
            (_, Mode::Duel) => 15,
            (_, Mode::Tdm) => 40,
            _ => 25,
        }
    }

    /// The hill in play, and the next one while it shows.
    pub fn hills(&self) -> Option<(&HillMatch, &Place, Option<&Place>)> {
        let hill = self.hill.as_ref()?;
        let next = hill.rules.shows_next.then(|| &self.places[hill.rules.next]);
        Some((hill, &self.places[hill.rules.at], next))
    }

    /// What the mode says about each spot to come back to.
    pub fn with_place<R>(&self, then: impl FnOnce(Option<&dyn Fn(usize) -> Spot>) -> R) -> R {
        match self.ways.as_ref().zip(self.hill.as_ref()) {
            Some((ways, hill)) => then(Some(&ways.place(&hill.rules))),
            None => then(None),
        }
    }

    /// One tick of them all, after our own. What they shoot is in `squad.fired` then.
    pub fn tick(
        &mut self,
        (arena, ms): (&Arena, f64),
        us: Option<Target>,
        frozen: bool,
        (spawns, dice): (&mut Memory, &mut Dice),
    ) {
        for (was, bot) in self.before.iter_mut().zip(&self.squad.bots) {
            *was = stand(&bot.brain);
        }
        let Solo { squad, nav, ways, hill, .. } = self;
        let place = ways.as_ref().zip(hill.as_ref()).map(|(ways, hill)| ways.place(&hill.rules));
        let place = place.as_ref().map(|p| p as &dyn Fn(usize) -> Spot);
        let world = World::new(arena, nav, ms);
        squad.tick(TICK_DT, &world, us, frozen, spawns, place, &mut || dice.roll());
        // In the web game a bot that fell out of the world never comes back.
        for (bot, was) in squad.bots.iter_mut().zip(&mut self.before) {
            if bot.alive && arena.lost(bot.brain.pos) {
                bot.brain.respawn(arena.spawn, arena, &mut || dice.roll());
                bot.came_back = true;
            }
            if bot.came_back {
                *was = stand(&bot.brain);
            }
        }
    }

    /// What one of those shots did.
    pub fn resolve(
        &mut self,
        fired: Fired,
        (arena, ms): (&Arena, f64),
        us: Option<Target>,
        (spawns, dice): (&mut Memory, &mut Dice),
    ) -> Strike {
        let world = World::new(arena, &self.nav, ms);
        self.squad.resolve(fired, &world, us, self.hill.is_none(), spawns, &mut || dice.roll())
    }

    /// The hill, after everybody moved. Says how many points are ours. `us`: while we are alive.
    pub fn climb(&mut self, us: Option<Target>, dice: &mut Dice) -> u32 {
        let teams = self.teams();
        let Some(hill) = &mut self.hill else { return 0 };
        self.squad.fighters(teams, us, &mut self.up);
        hill.step(TICK_DT * 1000.0, &self.up, &mut || dice.roll());
        let mut ours = 0;
        for event in &hill.rules.events {
            match event {
                HillEvent::Point { id: PLAYER, .. } => ours += 1,
                HillEvent::Point { id, .. } => self.squad.bots[*id].frags += 1,
                _ => {}
            }
        }
        self.squad.seek_hill(&hill.rules, hill.now, teams);
        ours
    }

    /// What a kill had to do with the hill. `None` for ours.
    pub fn on_hill(&self, by: Option<usize>, victim: Option<usize>) -> Option<HillKill> {
        let id = |who: Option<usize>| who.unwrap_or(PLAYER);
        self.hill.as_ref()?.rules.kill(id(by), id(victim))
    }

    /// Where a bot is to be drawn, `share` of the way through the tick that is going on. Through a
    /// door it goes in at one and comes out at the other.
    pub fn drawn(&self, arena: &Arena, i: usize, share: f64) -> Stand {
        let (a, b) = (self.before[i], stand(&self.squad.bots[i].brain));
        let pitch = a.pitch + (b.pitch - a.pitch) * share;
        if let Some((feet, yaw)) = doors::between(&arena.ways, (a.feet, a.yaw), (b.feet, b.yaw), share) {
            return Stand { feet, yaw, pitch };
        }
        let feet = std::array::from_fn(|k| a.feet[k] + (b.feet[k] - a.feet[k]) * share);
        let turn = (b.yaw - a.yaw + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        Stand { feet, yaw: a.yaw + turn * share, pitch }
    }

    /// Puts one somewhere, for pictures and tests.
    pub fn put(&mut self, i: usize, at: Stand) {
        let brain = &mut self.squad.bots[i].brain;
        (brain.pos, brain.yaw, brain.pitch) = (at.feet, at.yaw - std::f64::consts::PI, at.pitch);
        self.before[i] = at;
    }

    /// Fewer of them, for pictures and tests.
    pub fn only(&mut self, count: usize) {
        self.squad.bots.truncate(count);
        self.before.truncate(count);
    }

    /// Nobody is there for as long as `seconds`, for tests.
    pub fn away(&mut self, seconds: f64) {
        for bot in &mut self.squad.bots {
            (bot.alive, bot.back_in) = (false, seconds);
        }
    }
}
