//! `BotManager` of `src/game/bots.ts`, and what `game.ts` does with it in a match without a server: the
//! bots' names, lives and scores, and what their shots hit. What is drawn and heard of it is not here.

use ig_sim::constants::{EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS, RAIL_RANGE};
use ig_sim::hill::{Fighter, HillRules};
use ig_sim::maths::hypot3;
use ig_sim::spawns::{Memory, Place, Threat};
use ig_sim::{Aabb, Vec3, ray_box};

use crate::brain::Brain;
use crate::looks::{looks_of, next_bot};
use crate::skill::Level;
use crate::spawns::pick_spawn;
use crate::tables::TAUNT;
use crate::{Chance, Objective, Shot, Target, World, hill, sub};

/// The player among the ids, which are the bots' numbers otherwise.
pub const PLAYER: usize = usize::MAX;
/// Seconds a bot is gone.
pub const RESPAWN: f64 = 1.5;
/// How often it taunts a person it has killed, and a bot.
const GLOAT_CHANCE: f64 = 0.2;
const CHEER_CHANCE: f64 = 0.07;

#[derive(Clone, Debug)]
pub struct Bot {
    /// Where it stands and looks, and what it did this tick (`brain.events`).
    pub brain: Brain,
    pub name: String,
    /// The slots and the ids of what it wears, as in a loadout on the wire.
    pub wears: &'static [(&'static str, &'static str)],
    pub alive: bool,
    /// Seconds until it is back, while it is not.
    pub back_in: f64,
    pub frags: u32,
    pub deaths: u32,
    pub shots: u32,
    pub hits: u32,
    /// Where the mode wants it. It counts from the next tick.
    pub objective: Option<Objective>,
    /// It came back in this tick, and it began a taunt in this tick.
    pub came_back: bool,
    pub taunted: bool,
    taunt_left: f64,
    /// It stands still for this one: over when it moves on.
    standing: bool,
    /// The web's id for it. How it decides about a hill hangs on that.
    key: String,
}

impl Bot {
    /// In the middle of a taunt.
    pub fn taunting(&self) -> bool {
        self.taunt_left > 0.0 && self.alive
    }

    fn taunt(&mut self) -> bool {
        let can = self.alive && self.brain.on_ground && self.taunt_left <= 0.0;
        if can {
            (self.taunt_left, self.taunted) = (TAUNT, true);
        }
        can
    }
}

/// A shot a bot took in this tick.
#[derive(Clone, Copy, Debug)]
pub struct Fired {
    pub by: usize,
    pub shot: Shot,
}

/// Where it went.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    /// The wall, or the body.
    pub end: Vec3,
    /// [`PLAYER`] or the number of a bot. Every hit is a kill.
    pub victim: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct Squad {
    pub bots: Vec<Bot>,
    /// What came of the last tick, to be given to [`Squad::resolve`] one after the other.
    pub fired: Vec<Fired>,
    targets: Vec<Target>,
    threats: Vec<Threat>,
    bodies: Vec<Vec3>,
}

impl Squad {
    /// One for each of `levels` ([`crate::skill`]), at spawns away from the player and each other.
    pub fn new(world: &World, levels: &[f64], player: Vec3, chance: Chance) -> Squad {
        let mut squad = Squad {
            bots: Vec::with_capacity(levels.len()),
            fired: Vec::with_capacity(levels.len()),
            targets: Vec::with_capacity(levels.len() + 1),
            threats: Vec::with_capacity(levels.len() + 1),
            bodies: Vec::with_capacity(levels.len() + 1),
        };
        for (i, level) in levels.iter().enumerate() {
            let avoid: Vec<Vec3> = [player].into_iter().chain(squad.bots.iter().map(|b| b.brain.pos)).collect();
            let at = pick_spawn(world.arena, &avoid, chance);
            let taken: Vec<&str> = squad.bots.iter().map(|b| b.name.as_str()).collect();
            let name = next_bot(&taken, chance).map_or_else(|| format!("Bot{i}"), |b| b.name.to_owned());
            let mut brain = Brain::new(i, at, *level, chance);
            brain.respawn(at, world.arena, chance);
            squad.bots.push(Bot {
                brain,
                wears: looks_of(&name),
                name,
                alive: true,
                back_in: 0.0,
                frags: 0,
                deaths: 0,
                shots: 0,
                hits: 0,
                objective: None,
                came_back: false,
                taunted: false,
                taunt_left: 0.0,
                standing: false,
                key: format!("bot-{i}"),
            });
        }
        squad
    }

    pub fn set_level(&mut self, level: f64) {
        self.bots.iter_mut().for_each(|b| b.brain.level = Level::new(level));
    }

    /// Two teams as even as they get, the player in the first. Or none.
    pub fn set_teams(&mut self, teams: bool) {
        let first = (self.bots.len() + 1).div_ceil(2).saturating_sub(1);
        for (i, b) in self.bots.iter_mut().enumerate() {
            b.brain.team = teams.then_some(u8::from(i >= first));
        }
    }

    /// One tick of them all, after the player's. `player`: None while dead; their id is [`PLAYER`], and
    /// `invuln` while nobody may hit them. `frozen`: the match has not begun. `spawns`: the match's own,
    /// which the player's spawns come from too. `place`: what the mode says about each of them. The shots
    /// are in `fired`.
    #[allow(clippy::too_many_arguments)] // Each is somebody else's, and a struct for them would be used once.
    pub fn tick(
        &mut self,
        dt: f64,
        world: &World,
        player: Option<Target>,
        frozen: bool,
        spawns: &mut Memory,
        place: Option<&dyn Fn(usize) -> Place>,
        chance: Chance,
    ) {
        self.fired.clear();
        // Everybody as they stood before the first of them moved.
        self.targets.clear();
        self.targets.extend(player);
        self.targets.extend(self.bots.iter().enumerate().filter(|(_, b)| b.alive).map(|(id, b)| Target {
            id,
            pos: b.brain.pos,
            team: b.brain.team,
            invuln: false,
        }));
        for (i, b) in self.bots.iter_mut().enumerate() {
            (b.came_back, b.taunted) = (false, false);
            if frozen {
                b.brain.freeze();
            } else if b.alive {
                if let Some(shot) = b.brain.tick(dt, world, &self.targets, b.objective, chance) {
                    self.fired.push(Fired { by: i, shot });
                }
                if b.brain.take_taunt() {
                    b.standing = b.taunt();
                }
            } else {
                b.brain.events = Default::default();
                b.back_in -= dt;
                if b.back_in <= 0.0 {
                    let team = b.brain.team;
                    let others = self.targets.iter().filter(|e| e.id != i);
                    let foes = others.clone().filter(|e| team.is_none() || e.team != team);
                    self.threats.clear();
                    self.threats.extend(foes.map(|e| Threat { feet: e.pos, yaw: None }));
                    self.bodies.clear();
                    self.bodies.extend(others.map(|e| e.pos));
                    let a = world.arena;
                    let to = spawns.choose_for(&a.spawns, &self.threats, &self.bodies, &a.boxes, place, &mut *chance);
                    b.brain.respawn(to.map_or(a.spawn, |s| a.spawns[s]), a, chance);
                    (b.alive, b.came_back) = (true, true);
                }
            }
            if b.taunt_left > 0.0 {
                b.taunt_left -= dt;
                if b.standing && !b.brain.resting() {
                    b.taunt_left = 0.0;
                }
                if b.taunt_left <= 0.0 || !b.alive {
                    b.standing = false;
                }
            }
        }
    }

    /// What a bot's shot hits: the nearest of the player and the other bots before the nearest wall, and
    /// nobody of its own team. Everybody hears it; a bot it hits is dead, and the scores are counted.
    /// A player it hits is for the match to bury. `frags`: whether a kill is a point.
    pub fn resolve(
        &mut self,
        fired: Fired,
        world: &World,
        player: Option<Target>,
        frags: bool,
        spawns: &mut Memory,
        chance: Chance,
    ) -> Strike {
        let Fired { by, shot: Shot { from, dir } } = fired;
        let team = self.bots[by].brain.team;
        self.bots[by].shots += 1;
        // Of length 1 already, but for the last bit, which the web rounds once more.
        let scale = 1.0 / hypot3(dir[0], dir[1], dir[2]);
        let dir = dir.map(|v| v * scale);
        let mut reach = RAIL_RANGE;
        for b in &world.arena.boxes {
            if let Some(t) = ray_box(from, dir, b).filter(|t| *t > 0.0 && *t < reach) {
                reach = t;
            }
        }
        let friend = |other: Option<u8>| team.is_some() && other == team;
        let us = player.filter(|p| !p.invuln && !friend(p.team)).map(|p| (PLAYER, p.pos));
        let them = self.bots.iter().enumerate().filter(|(i, b)| b.alive && *i != by && !friend(b.brain.team));
        let mut victim = None;
        for (id, p) in us.into_iter().chain(them.map(|(i, b)| (i, b.brain.pos))) {
            if let Some(t) = ray_box(from, dir, &body(p)).filter(|t| *t > 0.0 && *t < reach) {
                (reach, victim) = (t, Some(id));
            }
        }
        let end = [from[0] + dir[0] * reach, from[1] + dir[1] * reach, from[2] + dir[2] * reach];
        self.hear(from, end, by, team, chance);
        let Some(dead) = victim else { return Strike { end, victim } };
        self.bots[by].hits += 1;
        self.bots[by].frags += u32::from(frags);
        if dead != PLAYER {
            self.kill(dead, spawns);
        }
        // Now and then it is pleased with itself. It stands still for a person, where nobody else sees it.
        let roll = chance();
        if dead == PLAYER {
            let eye = |p: Vec3| [p[0], p[1] + EYE_HEIGHT, p[2]];
            let me = eye(self.bots[by].brain.pos);
            let mut others = self.bots.iter().enumerate().filter(|(i, b)| *i != by && b.alive);
            if roll < GLOAT_CHANCE && !others.any(|(_, b)| clear_line(&world.arena.boxes, me, eye(b.brain.pos))) {
                self.bots[by].brain.gloat();
            }
        } else if roll < CHEER_CHANCE {
            self.bots[by].taunt();
        }
        Strike { end, victim }
    }

    /// Somebody shot, from there to there: call it for the player's shots too.
    pub fn hear(&mut self, from: Vec3, to: Vec3, by: usize, team: Option<u8>, chance: Chance) {
        self.bots.iter_mut().filter(|b| b.alive).for_each(|b| b.brain.hear(from, to, by, team, chance));
    }

    /// A bot is dead. Whose point that is, is for the caller to say.
    pub fn kill(&mut self, victim: usize, spawns: &mut Memory) {
        let b = &mut self.bots[victim];
        if b.alive {
            (b.alive, b.back_in, b.deaths) = (false, RESPAWN, b.deaths + 1);
            spawns.died(b.brain.pos);
        }
    }

    /// Everybody alive, as the rules of the hill want them, into `out`. `teams`: as the match is.
    pub fn fighters(&self, teams: bool, player: Option<Target>, out: &mut Vec<Fighter>) {
        out.clear();
        let bots = self.bots.iter().enumerate().filter(|(_, b)| b.alive);
        out.extend(bots.map(|(id, b)| Fighter { id, side: side(teams, id, b.brain.team), pos: b.brain.pos }));
        out.extend(player.map(|p| Fighter { id: PLAYER, side: side(teams, PLAYER, p.team), pos: p.pos }));
    }

    /// After a step of the hill's rules: to where each of them goes next. `now`: on the rules' clock.
    pub fn seek_hill(&mut self, r: &HillRules, now: f64, teams: bool) {
        for (id, b) in self.bots.iter_mut().enumerate() {
            let side = side(teams, id, b.brain.team);
            b.objective = Some(hill::goal(r, now, id, side, &b.key, b.brain.pos));
        }
    }
}

fn side(teams: bool, id: usize, team: Option<u8>) -> usize {
    team.filter(|_| teams).map_or(id, usize::from)
}

/// `clearLine` of `src/game/replay-camera.ts`.
fn clear_line(boxes: &[Aabb], a: Vec3, b: Vec3) -> bool {
    let to = sub(b, a);
    let len = hypot3(to[0], to[1], to[2]);
    let dir = to.map(|v| v / len);
    len < 1e-3 || !boxes.iter().any(|b| ray_box(a, dir, b).is_some_and(|t| t < len - 0.05))
}

/// What can be hit of somebody: a bot is as wide there as a player, and wider only where it walks.
fn body(p: Vec3) -> Aabb {
    Aabb {
        min: [p[0] - PLAYER_RADIUS, p[1], p[2] - PLAYER_RADIUS],
        max: [p[0] + PLAYER_RADIUS, p[1] + PLAYER_HEIGHT, p[2] + PLAYER_RADIUS],
    }
}
