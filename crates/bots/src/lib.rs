//! The web game's bots, line by line and to the last bit: the same map, the same numbers from chance and
//! the same enemies give the same bot. `tests/parity.rs` holds them against recordings of the web game.
//!
//! - [`Nav`]: where one can stand on a map and how one gets on from there (`bot-nav.ts`);
//! - [`Brain`]: one bot, its mind and its body (`bot-brain.ts`);
//! - [`Squad`]: all bots of a match without a server: names, lives, spawns, scores, shots (`bots.ts`);
//! - [`hill`]: where they want to be while there is a hill; [`looks`]: what they are called and wear.
//!
//! # Into a match
//!
//! Once a map, and kept beside it:
//!
//! ```ignore
//! let arena = world.map.head.arena();
//! let nav = Nav::new(&arena);           // 5 to 11 ms in release on an M5 Pro
//! let ways = HillWays::new(&arena, &nav); // 0.4 to 3.3 ms, and only for a match with a hill
//! ```
//!
//! On a slower machine that is a frame or more: make both on another thread
//! (`std::thread::spawn(move || ..)`; they are `Send` and `Sync`) or while the map loads. The three
//! seconds before the match are plenty.
//!
//! Once a match, and again after each vote, for a new match has new bots. `chance` is the match's own
//! dice, `&mut || dice.roll()`, and asks for 0 to 1 without the 1:
//!
//! ```ignore
//! let levels = vec![[skill::EASY, skill::MEDIUM, skill::HARD][usize::from(skill)]; bots];
//! let mut squad = Squad::new(&World::new(&arena, &nav, 0.0), &levels, arena.spawn, chance);
//! squad.set_teams(teams); // The player is in team 0 then.
//! ```
//!
//! Every tick, in this order. `ms` is the match's time since it went live; the tide hangs on it.
//!
//! ```ignore
//! spawns.step(TICK_DT);                                       // `ig_sim::spawns::Memory`, one for all
//! me.step_on(input, TICK_DT, &arena.ground(ms), frozen);      // water, doors and belts with it
//! let us = alive.then_some(Target { id: PLAYER, pos: me.pos, team, invuln: safe > 0.0 });
//! let place = hill.as_ref().map(|rules| ways.place(rules));   // None in every other mode
//! let place = place.as_ref().map(|p| p as &dyn Fn(usize) -> Place);
//! let world = World::new(&arena, &nav, ms);
//! squad.tick(TICK_DT, &world, us, frozen, &mut spawns, place, chance);
//! for i in 0..squad.fired.len() {
//!     let fired = squad.fired[i];
//!     let hit = squad.resolve(fired, &world, us, /* a kill is a point */ hill.is_none(), &mut spawns, chance);
//!     // News::Shot { by: Who::Bot(fired.by), from: fired.shot.from, to: hit.end, .. }
//!     // hit.victim: PLAYER, and then it is for the match to let us die (and `spawns.died(me.pos)`), or
//!     // another bot, which is dead already. Scores are counted. A bot's kill is never a headshot.
//!     // Once we are dead `us` is None for the shots that follow.
//! }
//! // With a hill, unless frozen, with `now` on the rules' clock in ms:
//! squad.fighters(teams, us, &mut up);
//! rules.step(now, TICK_DT * 1000.0, &up, true, chance);       // its points: `rules.events`
//! squad.seek_hill(&rules, now, teams);
//! ```
//!
//! Then, when the player shoots: `squad.hear(from, to, PLAYER, team, chance)` first, with `to` at the wall, and
//! then `squad.kill(i, &mut spawns)` for everybody hit. The point is the match's to count.
//!
//! When the player dies, and not only when they are back: `spawns.choose_for(&arena.spawns, &threats,
//! &bodies, &arena.boxes, place, chance)`, the threats being the living foes among the bots with `yaw: None`,
//! the bodies all living bots; then `arena.spawn_yaw(at)`. The bots do all this for themselves.
//!
//! What is to be drawn and heard of bot `i`, `let b = &squad.bots[i]`:
//!
//! - it is there while `b.alive`; `b.came_back` for the one tick in which it appears;
//! - `b.brain.pos` are its feet, `vel` its speed, `on_ground`; it looks along `b.brain.yaw + PI` and
//!   `b.brain.pitch`, as a [`ig_sim::Player`] would say it (a brain's yaw of 0 looks along +z);
//! - `b.brain.events` is what [`ig_sim::Player::events`] is for the player, of this tick: jumped,
//!   air_jumped, boosted, dashed, landed, stepped, leapt, door;
//! - `b.taunted` when a taunt begins, in `tick` or in `resolve`: look after both. `b.taunting()` during it;
//! - `b.name` is "Vex" ([`looks::PREFIX`] comes before it on the wire), `b.wears` its loadout: slots and ids
//!   as the server writes them, so `skin_named` of what is under "dye" is its colour.
//!
//! A bot that fell out of the world stays out, as in the web game without a server. None did in
//! half an hour of `bot-sim`; whoever wants to be sure asks [`ig_sim::Arena::lost`] and calls `brain.respawn`.
//!
//! # What it costs
//!
//! In release on an M5 Pro a bot's tick takes 0.5 to 1.6 µs in the middle, and 0.24 ms at worst, when it plans
//! a long way; 15 of them on the plaza, the largest map, 18 µs and 0.12 ms, and 0.32 ms at worst on any map.
//! `cargo run --release -p ig-bots --example speed` measures it. Once warm a tick asks for no memory.
//! `--example bot-sim` makes the web's own checks of its bots: stuck, lost, hit rates.
//!
//! # What is odd in the web game, and is so here
//!
//! - When a second failed jump drops the path in the very tick in which the watchdog loses patience, the web
//!   looks for a way to `undefined` and throws. The one thing not ported: here the bot gives its goal up.
//! - It slows down before the last spot of a path, but not in the tick in which it turns to it.
//! - Nothing keeps a jump or a dash in a fight from going through a door by accident. It plans again there.
//! - Respawned, it still shuns the links it failed on, strafes the way it did, and knows where it has been.

mod brain;
mod build;
pub mod hill;
mod index;
pub mod looks;
mod nav;
mod path;
pub mod skill;
mod spawns;
mod squad;
#[rustfmt::skip]
mod tables;

use ig_sim::{Arena, Vec3, water::Pool};

pub use brain::{Brain, GLOAT, Stats};
pub use index::BoxIndex;
pub use nav::{DoorLink, Kind, Link, Nav, Node};
pub use path::{MOST, Search, Taste};
pub use spawns::{Ranked, free_spot, pick_spawn, rank_spawns};
pub use squad::{Bot, Fired, PLAYER, RESPAWN, Squad, Strike};

/// Half as wide as a bot is where it walks, and how high it is. Shots take it for a player.
pub const RADIUS: f64 = 0.45;
pub const HEIGHT: f64 = 1.8;
/// Its eyes above its feet.
pub const EYE: f64 = HEIGHT * 0.85;

/// A source of numbers from 0 to 1, 1 not among them. The same numbers, the same bots.
pub type Chance<'a> = &'a mut dyn FnMut() -> f64;

/// What bots live in, at one moment of the match. Small: make one each tick.
#[derive(Clone, Copy, Debug)]
pub struct World<'a> {
    pub arena: &'a Arena,
    pub nav: &'a Nav,
    /// The water, on the maps that have some.
    pub pool: Option<Pool>,
}

impl<'a> World<'a> {
    /// `match_ms`: milliseconds since the match went live.
    pub fn new(arena: &'a Arena, nav: &'a Nav, match_ms: f64) -> World<'a> {
        World { arena, nav, pool: arena.pool(match_ms) }
    }
}

/// Somebody who can be fought.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub id: usize,
    /// The feet.
    pub pos: Vec3,
    pub team: Option<u8>,
    /// Nobody can hit them yet. Bots look, and hold their fire as a person would.
    pub invuln: bool,
}

/// A shot a bot takes: from its eye, and the way, of length 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub from: Vec3,
    pub dir: Vec3,
}

/// Somewhere worth being, as a hill is. Bots go there and mill about on it; a fight on the way does not
/// stop them, and in a fight on it they do not strafe off it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Objective {
    pub pos: Vec3,
    pub radius: f64,
    /// A rectangle instead of the circle, along x and along z.
    pub size: Option<[f64; 2]>,
}

fn rand(chance: Chance, lo: f64, hi: f64) -> f64 {
    lo + chance() * (hi - lo)
}

/// Any one of them. There has to be one.
fn pick(list: &[u32], chance: Chance) -> u32 {
    list[(chance() * list.len() as f64) as usize]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// An angle from -π to π.
fn wrap(mut a: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}
