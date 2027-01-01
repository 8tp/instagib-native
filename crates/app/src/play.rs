//! A match as this machine sees it: our own body, everybody else, shots and deaths. No window, no
//! picture and no sound; [`News`] tells those what happened.
//!
//! Online the server decides everything but where we look and walk. Our own shot is shown at once,
//! and whether it hit is what the server's rule says about the picture we shot at.

use std::collections::HashMap;

use aim_rt::clock::now_ns;
use ig_items::Slot;
use ig_net::{Client, Event, Id, codec::HOLD, message::Mode, message::Room};
use ig_sim::constants::*;
use ig_sim::{Input, Player, Target, Vec3, nearest_wall, shoot, view_dir};

use crate::bots::{Bot, Dice};
use crate::medals::{Medal, Medals};
use crate::people::{plain_name, skin_named, skin_of};
use crate::steps::STRIDE;
use crate::world::{MAPS, World};

/// Further than this in one tick is no walk but a respawn.
const TELEPORT: f64 = 2.0;
/// The server hides whoever died for this long.
const DEAD: f64 = 2.4;
const SAFE: f64 = 1.5;
const MOVED: f64 = 1e-4;
const HEARTBEAT: f64 = 0.25;
/// Seconds before the first shot of a match alone, the kills that end it, and how long the choice
/// of the next map lasts.
const WARM_UP: f64 = 3.0;
const LIMIT: u32 = 25;
const VOTE: f64 = 12.0;
/// The camera follows the feet onto a ledge softly, and faster down one.
const LAG_UP: f64 = 14.0;
const LAG_DOWN: f64 = 28.0;
const MOST_LAG: f64 = 0.6;
/// After a longer pause than this many ticks, time was lost and is not made up.
const MOST_TICKS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Me,
    Bot(usize),
    Peer(Id),
}

/// Somebody else, as drawn now.
#[derive(Clone, Copy, Debug)]
pub struct Person {
    pub who: Who,
    pub feet: Vec3,
    /// Smoothed, for the legs.
    pub vel: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    /// Which of the colours.
    pub skin: usize,
    /// 0 on the ground, 1 off it.
    pub air: f64,
    pub safe: bool,
    pub team: Option<u8>,
    /// Metres run, so that feet do not slide.
    pub run: f64,
}

/// Whose somebody is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Side {
    pub team: Option<u8>,
    /// In our team, and not ourselves.
    pub mate: bool,
    /// The server plays for them.
    pub bot: bool,
}

/// What a jump pushed off from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leap {
    Ground,
    Air,
    Wall,
}

#[derive(Clone, Debug)]
pub enum News {
    /// `from` is where the beam is seen to start for everybody but us.
    Shot {
        by: Who,
        from: Vec3,
        to: Vec3,
        normal: Option<Vec3>,
    },
    /// The picture says our shot hit. The kill follows from the server.
    Hit {
        headshot: bool,
    },
    Kill {
        killer: Who,
        victim: Who,
        names: [String; 2],
        sides: [Side; 2],
        skins: [usize; 2],
        headshot: bool,
        at: Vec3,
    },
    /// Our last kill was more than that, and how many it was of a quick chain.
    Medal(Medal, usize),
    /// One more kill ends the match.
    Point,
    /// It has ended.
    Over {
        won: bool,
    },
    /// What the server gives for it.
    Paid(u32),
    Respawned,
    Jumped(Leap),
    /// A foot came down, this fast.
    Stepped(f64),
    Landed(f64),
    Dashed {
        forward: f64,
        right: f64,
    },
    Boosted(Vec3),
    /// The world is another one.
    Map,
    Chat {
        name: String,
        text: String,
    },
    Said(String),
    /// The server does not let us in, and why.
    Refused(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Death {
    /// Seconds until we are back.
    pub left: f64,
    pub by: Who,
    pub at: Vec3,
}

/// The match is over, and everybody chooses where the next one is.
#[derive(Clone, Debug, Default)]
pub struct Vote {
    pub maps: Vec<(String, Mode)>,
    /// Who wants which.
    pub by: Vec<(Who, String)>,
    /// Seconds.
    pub left: f64,
    ends_at: f64,
    /// Whoever won, by name, or the team.
    pub winner: String,
    pub won: bool,
}

#[derive(Clone, Copy)]
struct Track {
    feet: Vec3,
    vel: Vec3,
    run: f64,
    still: f64,
    air: f64,
    seen: u64,
}

struct Sent {
    pos: Vec3,
    look: [f64; 2],
    tick: u32,
    moved: bool,
    at: u64,
}

pub struct Game {
    pub world: World,
    pub me: Player,
    /// Where we were a tick before.
    before: Vec3,
    /// Time not yet walked through, in seconds.
    owed: f64,
    tick: u32,
    started: u64,
    last: u64,
    /// Seconds until the next shot.
    pub reload: f64,
    /// Where our last shot went, sideways, and where we look since. Only measured, never shown.
    pub shot: Option<(f64, f64)>,
    safe: f64,
    pub death: Option<Death>,
    pub vote: Option<Vote>,
    pub frags: u16,
    pub deaths: u16,
    /// Of our shots, how many there were and how many hit.
    pub shots: u32,
    pub hits: u32,
    pub medals: Medals,
    warm_up: f64,
    /// Metres the drawn eye still is below a ledge we stepped onto.
    lag: f64,
    /// Seconds since the beginning.
    clock: f64,
    /// Nobody has died yet.
    unbled: bool,
    /// It was said that the next kill may end the match.
    pointed: bool,
    /// Metres since our last step.
    stride: f64,
    pub line: Option<Client>,
    /// The open matches, as the server last said.
    pub rooms: Option<Vec<Room>>,
    pub joined: bool,
    sent: Sent,
    pub bots: Vec<Bot>,
    dice: Dice,
    people: Vec<Person>,
    tracks: HashMap<Who, Track>,
    events: Vec<Event>,
    /// What the server said to the pages.
    pub said: Vec<serde_json::Value>,
    pub news: Vec<News>,
}

/// In a sentence.
fn refusal(why: &str, more: Option<String>) -> String {
    let words = match why {
        "full" => "That match is full",
        "afk" => "You were away too long",
        "duplicate" => "You are already in a match somewhere else",
        "rate" => "Too many new matches. Wait a moment",
        "suspended" => "Suspended",
        "ranked" => "That match is for two others",
        "deleted" => "This account was deleted",
        "" => return more.unwrap_or("The server refused".into()),
        _ => "That match is gone",
    };
    match more {
        Some(more) => format!("{words}: {more}"),
        None => words.into(),
    }
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn along(from: Vec3, dir: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| from[i] + dir[i] * t)
}

impl Game {
    fn new(world: World) -> Game {
        let spawn = world.map.head.spawn;
        let now = now_ns();
        Game {
            me: Player::new(spawn),
            before: spawn,
            world,
            owed: 0.0,
            tick: 0,
            started: now,
            last: now,
            reload: 0.0,
            shot: None,
            safe: SAFE,
            death: None,
            vote: None,
            frags: 0,
            deaths: 0,
            shots: 0,
            hits: 0,
            medals: Medals::default(),
            warm_up: 0.0,
            lag: 0.0,
            clock: 0.0,
            unbled: true,
            pointed: false,
            stride: 0.0,
            line: None,
            rooms: None,
            joined: false,
            sent: Sent { pos: [f64::NAN; 3], look: [0.0; 2], tick: 0, moved: false, at: 0 },
            bots: Vec::new(),
            dice: Dice::new(now),
            people: Vec::new(),
            tracks: HashMap::new(),
            events: Vec::new(),
            said: Vec::new(),
            news: Vec::new(),
        }
    }

    /// Alone with bots.
    pub fn offline(map: &str, bots: usize, skill: u8, seed: u64) -> Result<Game, String> {
        let mut game = Game::new(World::load(map)?);
        game.dice = Dice::new(seed);
        for i in 0..bots {
            let at = game.free_spawn();
            game.bots.push(Bot::new(i, at, skill, &mut game.dice));
        }
        (game.joined, game.warm_up) = (true, WARM_UP);
        Ok(game)
    }

    /// Nobody plays yet: an empty street, for behind the menu.
    pub fn idle() -> Result<Game, String> {
        Ok(Game::new(World::load(crate::front::MAP)?))
    }

    /// Joins a room as soon as the server offers one.
    pub fn online(line: Client) -> Result<Game, String> {
        let mut game = Game::idle()?;
        game.line = Some(line);
        Ok(game)
    }

    /// Where to come back offline: of a few places, the one furthest from everybody.
    fn free_spawn(&mut self) -> Vec3 {
        let mut best = (-1.0, self.world.map.head.spawn);
        for _ in 0..6 {
            let at = *self.dice.pick(&self.world.map.head.spawns);
            let bodies = self.bots.iter().map(|b| b.body.pos).chain([self.me.pos]);
            let near = bodies.map(|p| sub(p, at).iter().map(|v| v * v).sum::<f64>()).fold(f64::MAX, f64::min);
            if near > best.0 {
                best = (near, at);
            }
        }
        best.1
    }

    pub fn alive(&self) -> bool {
        self.death.is_none() && self.vote.is_none()
    }

    /// Nobody can shoot yet.
    pub fn countdown(&self) -> f64 {
        self.line.as_ref().map_or(self.warm_up, |l| l.until(l.resume_at))
    }

    pub fn mode(&self) -> Mode {
        self.line.as_ref().map_or(Mode::Ffa, |l| l.mode)
    }

    /// The kills that end the match, 0 for none.
    pub fn frag_limit(&self) -> u32 {
        self.line.as_ref().map_or(LIMIT, |l| l.rules.frag_limit)
    }

    /// What the clock shows, if one runs. Negative once the next kill wins.
    pub fn time_left(&self) -> Option<f64> {
        let line = self.line.as_ref()?;
        match &line.rules {
            r if r.overtime => Some(-1.0),
            r if r.ends_at > 0.0 => Some(line.until(r.ends_at)),
            _ => None,
        }
    }

    pub fn team(&self) -> Option<u8> {
        self.line.as_ref().filter(|l| l.mode == Mode::Tdm).and_then(|l| l.team)
    }

    /// Which of the colours somebody wears.
    pub fn skin(&self, who: Who) -> usize {
        let chosen = |l: &Client, id: &Id| skin_named(l.profiles.get(id)?.looks.id(Slot::Dye));
        let of = |id: &Id| self.line.as_ref().and_then(|l| chosen(l, id));
        let own = match who {
            Who::Me => self.line.as_ref().and_then(|l| l.me).as_ref().and_then(of),
            Who::Bot(_) => None,
            Who::Peer(id) => of(&id),
        };
        own.unwrap_or_else(|| skin_of(&self.name(who)))
    }

    /// Where the camera is: between the last two ticks, so that it moves with every frame.
    pub fn eye(&self) -> Vec3 {
        let [a, b] = [self.before, self.me.pos];
        let step = sub(b, a);
        let share = if step.iter().map(|v| v.abs()).sum::<f64>() > TELEPORT {
            1.0
        } else {
            (self.owed / TICK_DT).clamp(0.0, 1.0)
        };
        let mut eye = along(a, step, share);
        eye[1] += EYE_HEIGHT - self.lag;
        eye
    }

    /// Stands us somewhere, for pictures and tests.
    pub fn put(&mut self, feet: Vec3) {
        self.me.respawn(feet);
        self.before = feet;
    }

    /// Everybody else, as of the last [`Game::advance`].
    pub fn people(&self) -> &[Person] {
        &self.people
    }

    pub fn side(&self, who: Who) -> Side {
        let ours = self.team();
        match who {
            Who::Me => Side { team: ours, ..Side::default() },
            Who::Bot(_) => Side::default(),
            Who::Peer(id) => {
                let Some(p) = self.line.as_ref().and_then(|l| l.profiles.get(&id)) else { return Side::default() };
                let team = ours.and(p.team);
                Side { team, mate: team.is_some() && team == ours, bot: p.bot }
            }
        }
    }

    pub fn name(&self, who: Who) -> String {
        match who {
            Who::Me => self.line.as_ref().and_then(|l| l.me.map(|me| l.name(&me).to_owned())).unwrap_or("You".into()),
            Who::Bot(i) => self.bots[i].name.into(),
            Who::Peer(id) => self.line.as_ref().map_or("?", |l| plain_name(l.name(&id))).into(),
        }
    }

    /// Turns the head. Called with everything the mouse did, before the shot it led to.
    pub fn look(&mut self, left: f64, up: f64) {
        if self.alive() {
            self.me.yaw += left;
            if let Some(shot) = &mut self.shot {
                shot.1 = self.me.yaw;
            }
            self.me.pitch = (self.me.pitch + up).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        }
    }

    /// Once a frame. `input` is asked once a tick, for the keys held and those pressed since.
    pub fn advance(&mut self, mut input: impl FnMut() -> Input) {
        let now = now_ns();
        let dt = (now.saturating_sub(self.last) as f64 / 1e9).min(0.1);
        self.last = now;
        self.step_time(dt, now, &mut input);
    }

    /// The same with a clock of one's own, for tests and recorded pictures.
    pub fn step_time(&mut self, dt: f64, now: u64, input: &mut impl FnMut() -> Input) {
        self.clock += dt;
        self.listen();
        self.reload = (self.reload - dt).max(0.0);
        self.warm_up = (self.warm_up - dt).max(0.0);
        self.lag *= (-if self.lag > 0.0 { LAG_UP } else { LAG_DOWN } * dt).exp();
        self.choose(dt);
        self.safe = (self.safe - dt).max(0.0);
        if let Some(death) = &mut self.death {
            death.left -= dt;
            if death.left <= 0.0 {
                self.death = None;
                self.safe = SAFE;
                self.news.push(News::Respawned);
            }
        }
        self.owed += dt;
        let mut ticks = 0;
        while self.owed >= TICK_DT {
            if ticks == MOST_TICKS {
                self.owed = 0.0;
                break;
            }
            self.owed -= TICK_DT;
            ticks += 1;
            self.walk(input(), now);
        }
        self.see(dt, now);
        self.point();
    }

    /// Says once when one more kill ends the match.
    fn point(&mut self) {
        let most = match &self.line {
            Some(line) if self.mode() == Mode::Tdm => {
                let kills = |team: u8| {
                    let of = |id: &Id| line.profiles.get(id).and_then(|p| p.team) == Some(team);
                    line.scores.iter().filter(|(id, _)| of(id)).map(|(_, s)| u32::from(s.0)).sum::<u32>()
                        + line.rules.team_base.map_or(0, |b| b.get(usize::from(team)).copied().unwrap_or(0))
                };
                kills(0).max(kills(1))
            }
            Some(line) => line.scores.values().map(|s| s.0.into()).max().unwrap_or(0),
            None => self.bots.iter().map(|b| b.frags).chain([self.frags]).max().unwrap_or(0).into(),
        };
        let limit = self.frag_limit();
        if !self.pointed && self.vote.is_none() && limit > 1 && most + 1 == limit {
            self.pointed = true;
            self.news.push(News::Point);
        }
    }

    fn walk(&mut self, input: Input, now: u64) {
        self.tick += 1;
        // The server times our steps by their number, so it must keep up with the clock.
        let due = (now.saturating_sub(self.started) as f64 / 1e9 / TICK_DT) as u32;
        if due > self.tick + 2 {
            self.tick = due;
        }
        for i in 0..self.bots.len() {
            self.bot(i);
        }
        if !self.alive() || !self.joined {
            self.before = self.me.pos;
            return;
        }
        self.before = self.me.pos;
        self.me.step(input, TICK_DT, &self.world.walls, false);
        let e = self.me.events;
        if e.stepped != 0.0 {
            self.before[1] += e.stepped;
            self.lag = (self.lag + e.stepped).clamp(-MOST_LAG, MOST_LAG);
        }
        if let Some(at) = e.boosted {
            self.news.push(News::Boosted(at));
        } else if e.wall_jumped {
            self.news.push(News::Jumped(Leap::Wall));
        } else if e.air_jumped {
            self.news.push(News::Jumped(Leap::Air));
        } else if e.jumped {
            self.news.push(News::Jumped(Leap::Ground));
        }
        if let Some(speed) = e.landed {
            self.news.push(News::Landed(speed));
        }
        if let Some([x, z]) = e.dashed {
            let (sin, cos) = self.me.yaw.sin_cos();
            self.news.push(News::Dashed { forward: -x * sin - z * cos, right: x * cos - z * sin });
        }
        self.tread();
        if self.world.lost(self.me.pos) {
            let spawn = self.free_spawn();
            self.me.respawn(spawn);
            self.before = spawn;
        }
        self.upload(now);
    }

    /// Our feet, one after the other. None while a dash carries us.
    fn tread(&mut self) {
        let speed = self.me.speed();
        if !self.me.on_ground {
            self.stride = STRIDE * 0.5;
        } else if speed > 1.5 && !self.me.dashing() {
            self.stride += speed * TICK_DT;
            if self.stride >= STRIDE {
                self.stride -= STRIDE;
                self.news.push(News::Stepped(speed));
            }
        }
    }

    fn upload(&mut self, now: u64) {
        let Some(line) = &self.line else { return };
        let (pos, look) = (self.me.pos, [self.me.yaw, self.me.pitch]);
        // NaN stands for not sent yet.
        let far = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| b.is_nan() || (a - b).abs() > MOVED);
        let moved = far(&pos, &self.sent.pos) || far(&look, &self.sent.look);
        let quiet = now.saturating_sub(self.sent.at) as f64 / 1e9;
        if !moved && !self.sent.moved && quiet < HEARTBEAT {
            return;
        }
        let flags = if self.sent.at != 0 && self.tick - self.sent.tick > 1 { HOLD } else { 0 };
        line.upload(pos, look[0], look[1], self.tick, flags);
        self.sent = Sent { pos, look, tick: self.tick, moved, at: now };
    }

    /// Pulls the trigger at this very moment. False while the gun is not ready.
    pub fn fire(&mut self) -> bool {
        if !self.alive() || !self.joined || self.reload > 0.0 || self.countdown() > 0.0 {
            return false;
        }
        (self.reload, self.safe) = (RAIL_COOLDOWN, 0.0);
        self.shots += 1;
        self.shot = Some((self.me.yaw, self.me.yaw));
        let dir = view_dir(self.me.yaw, self.me.pitch);
        let from = along(self.eye(), dir, RAIL_START);
        let wall = nearest_wall(from, dir, &self.world.walls);
        let reach = wall.map_or(RAIL_RANGE, |w| w.0);
        let friend = |p: &Person| p.team.is_some() && Some(p.team) == self.line.as_ref().map(|l| l.team);
        let targets = self.people.iter().enumerate().filter(|(_, p)| !p.safe && !friend(p));
        let hit = shoot(from, dir, reach, targets.map(|(index, p)| Target { feet: p.feet, index }));
        self.news.push(News::Shot { by: Who::Me, from, to: along(from, dir, reach), normal: wall.map(|w| w.1) });
        if let Some(line) = &self.line {
            line.shoot(from, dir, reach);
        }
        if let Some(hit) = hit {
            self.hits += 1;
            self.news.push(News::Hit { headshot: hit.headshot });
            if let Who::Bot(i) = self.people[hit.index].who {
                self.kill(Who::Me, Who::Bot(i), hit.headshot);
            }
        }
        true
    }

    /// Offline, where nobody else decides it.
    fn kill(&mut self, killer: Who, victim: Who, headshot: bool) {
        let at = match victim {
            Who::Bot(i) => {
                let spawn = self.free_spawn();
                let bot = &mut self.bots[i];
                let at = bot.body.pos;
                (bot.dead, bot.deaths) = (DEAD, bot.deaths + 1);
                bot.body.respawn(spawn);
                at
            }
            _ => {
                let at = self.me.pos;
                self.deaths += 1;
                let spawn = self.free_spawn();
                self.die(killer, at, spawn);
                at
            }
        };
        match killer {
            Who::Bot(i) => self.bots[i].frags += 1,
            _ => self.frags += 1,
        }
        let first = std::mem::take(&mut self.unbled);
        self.fell(killer, victim, [self.name(killer), self.name(victim)], headshot, first, at);
        let most = self.bots.iter().map(|b| b.frags).chain([self.frags]).max().unwrap_or(0);
        if u32::from(most) >= LIMIT {
            self.over(killer);
        }
    }

    /// Alone nobody else votes: three maps, and where nothing is chosen any of them.
    pub fn over(&mut self, winner: Who) {
        let mut maps: Vec<&str> = MAPS.iter().map(|m| m.0).filter(|m| *m != self.world.map.head.id).collect();
        while maps.len() > 3 {
            let i = (self.dice.roll() * maps.len() as f64) as usize;
            maps.remove(i.min(maps.len() - 1));
        }
        self.vote = Some(Vote {
            maps: maps.into_iter().map(|m| (m.into(), Mode::Ffa)).collect(),
            left: VOTE,
            winner: self.name(winner),
            won: winner == Who::Me,
            ..Vote::default()
        });
        self.death = None;
        self.news.push(News::Over { won: winner == Who::Me });
    }

    /// The seconds of the vote, and offline its end.
    fn choose(&mut self, dt: f64) {
        let Some(vote) = &mut self.vote else { return };
        if let Some(line) = &self.line {
            vote.left = line.until(vote.ends_at);
            return;
        }
        vote.left = (vote.left - dt).max(0.0);
        if vote.left > 0.0 {
            return;
        }
        let any = self.dice.pick(&vote.maps).0.clone();
        let map = vote.by.first().map_or(any, |b| b.1.clone());
        self.enter(&map, None);
        (self.warm_up, self.unbled) = (WARM_UP, true);
        self.fresh();
        for i in 0..self.bots.len() {
            let at = self.free_spawn();
            let bot = &mut self.bots[i];
            (bot.frags, bot.deaths, bot.dead) = (0, 0, 0.0);
            bot.body.respawn(at);
        }
        let at = self.free_spawn();
        self.put(at);
    }

    /// Our vote for the next map.
    pub fn want(&mut self, map: &str) {
        if let Some(line) = &self.line {
            line.vote(map);
        } else if let Some(vote) = &mut self.vote {
            vote.by = vec![(Who::Me, map.to_owned())];
            vote.left = vote.left.min(3.0);
        }
    }

    /// Nothing has happened yet in this match.
    fn fresh(&mut self) {
        (self.frags, self.deaths, self.shots, self.hits) = (0, 0, 0, 0);
        self.pointed = false;
        self.medals = Medals::default();
    }

    /// Somebody died, whoever decided it.
    fn fell(&mut self, killer: Who, victim: Who, names: [String; 2], headshot: bool, first: bool, at: Vec3) {
        let (skins, sides) = ([killer, victim].map(|w| self.skin(w)), [killer, victim].map(|w| self.side(w)));
        self.news.push(News::Kill { killer, victim, names, sides, skins, headshot, at });
        if victim == Who::Me {
            self.medals.died();
        } else if killer == Who::Me {
            let airborne = !self.me.on_ground;
            let medal = self.medals.killed(self.clock, headshot, first, airborne);
            self.news.extend(medal.map(|m| News::Medal(m, self.medals.chain)));
        }
    }

    pub(crate) fn die(&mut self, by: Who, at: Vec3, back: Vec3) {
        self.death = Some(Death { left: DEAD, by, at });
        self.me.respawn(back);
        self.before = back;
    }

    fn bot(&mut self, i: usize) {
        let ready = self.joined && self.alive() && self.safe <= 0.0 && self.warm_up <= 0.0;
        let enemy = ready.then_some(self.me.pos);
        let bot = &mut self.bots[i];
        if bot.dead > 0.0 {
            bot.dead -= TICK_DT;
            bot.safe = SAFE;
            return;
        }
        let shot = bot.step(&self.world.walls, enemy, &mut self.dice);
        if self.world.lost(bot.body.pos) {
            let spawn = self.free_spawn();
            self.bots[i].body.respawn(spawn);
        }
        let Some((from, dir)) = shot else { return };
        let wall = nearest_wall(from, dir, &self.world.walls);
        let reach = wall.map_or(RAIL_RANGE, |w| w.0);
        let us = enemy.map(|feet| Target { feet, index: 0 });
        let hit = shoot(from, dir, reach, us.into_iter());
        let to = along(from, dir, reach);
        self.news.push(News::Shot { by: Who::Bot(i), from, to, normal: wall.map(|w| w.1) });
        if let Some(hit) = hit {
            self.kill(Who::Bot(i), Who::Me, hit.headshot);
        }
    }

    fn who(&self, id: Id) -> Who {
        if self.line.as_ref().is_some_and(|l| l.me == Some(id)) { Who::Me } else { Who::Peer(id) }
    }

    fn enter(&mut self, map: &str, spawn: Option<Vec3>) {
        if self.world.map.head.id != map {
            match World::load(map) {
                Ok(world) => self.world = world,
                Err(e) => return self.news.push(News::Said(format!("This version doesn't have the map {map} ({e})"))),
            }
            self.news.push(News::Map);
        }
        let spawn = spawn.unwrap_or(self.world.map.head.spawn);
        self.me.respawn(spawn);
        (self.before, self.death, self.vote, self.reload, self.lag) = (spawn, None, None, 0.0, 0.0);
        self.tracks.clear();
    }

    fn listen(&mut self) {
        let Some(line) = &mut self.line else { return };
        let mut events = std::mem::take(&mut self.events);
        line.poll(&mut events);
        for event in events.drain(..) {
            self.hear(event);
        }
        self.events = events;
        if let Some(mine) = self.line.as_ref().and_then(|l| l.mine) {
            (self.frags, self.deaths) = (mine.frags, mine.deaths);
        }
    }

    fn hear(&mut self, event: Event) {
        match event {
            Event::Room(id) => {
                if let Some(line) = &mut self.line {
                    line.join(&id);
                }
            }
            Event::Joined(joined) => {
                self.fresh();
                self.joined = true;
                self.bots.clear();
                self.enter(&joined.map_id, Some(joined.spawn.into()));
            }
            Event::Refused(why, more) => self.news.push(News::Refused(refusal(&why, more))),
            Event::Kill(kill) => {
                let (killer, victim) = (self.who(kill.killer_id), self.who(kill.victim_id));
                let at = kill.victim_pos.into();
                if victim == Who::Me {
                    self.die(killer, at, kill.respawn_pos.into());
                }
                let paid = kill.xp.iter().map(|p| p.xp).sum();
                if paid > 0 {
                    self.news.push(News::Paid(paid));
                }
                let names = [kill.killer_name, kill.victim_name].map(|n| plain_name(&n).to_owned());
                self.fell(killer, victim, names, kill.headshot, kill.first_blood, at);
            }
            Event::Moved(to) => {
                self.me.respawn(to);
                self.before = to;
            }
            Event::Beam { by, from, to } => {
                let dir = sub(to, from);
                let far = dir.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
                let dir = dir.map(|v| v / far);
                let wall = nearest_wall(from, dir, &self.world.walls).filter(|w| (w.0 - far).abs() < 0.2);
                self.news.push(News::Shot { by: self.who(by), from, to, normal: wall.map(|w| w.1) });
            }
            Event::Vote { maps, ends_at, winner, winner_team } => {
                let who = winner.map(|id| self.who(id));
                let (name, won) = match (winner_team, who) {
                    (Some(team), _) => {
                        let name = if team == 0 { "Red" } else { "Blue" };
                        (name.to_owned(), self.team() == Some(team))
                    }
                    (None, Some(who)) => (self.name(who), who == Who::Me),
                    _ => (String::new(), false),
                };
                (self.vote, self.death) = (Some(Vote { maps, ends_at, winner: name, won, ..Vote::default() }), None);
                self.news.push(News::Over { won });
            }
            Event::Votes(by) => {
                let by = by.into_iter().map(|(id, map)| (self.who(id), map)).collect();
                if let Some(vote) = &mut self.vote {
                    vote.by = by;
                }
            }
            Event::NextMap { map, spawn, .. } => {
                self.fresh();
                self.enter(&map, spawn);
            }
            Event::Chat { name, text } => self.news.push(News::Chat { name, text }),
            Event::Rooms(rooms) => self.rooms = Some(rooms),
            Event::Page(message) => self.said.push(message),
        }
    }

    /// Where everybody else is now, and how they got there.
    fn see(&mut self, dt: f64, now: u64) {
        self.people.clear();
        let ahead = self.owed;
        for (i, bot) in self.bots.iter().enumerate().filter(|(_, b)| b.dead <= 0.0) {
            self.people.push(Person {
                who: Who::Bot(i),
                feet: along(bot.body.pos, bot.body.vel, ahead - TICK_DT),
                vel: [0.0; 3],
                yaw: bot.body.yaw,
                pitch: bot.body.pitch,
                skin: skin_of(bot.name),
                air: 0.0,
                safe: bot.safe > 0.0,
                team: None,
                run: 0.0,
            });
        }
        if let Some(line) = &self.line {
            for other in line.others() {
                self.people.push(Person {
                    who: Who::Peer(other.row.id),
                    feet: other.row.pos,
                    vel: [0.0; 3],
                    yaw: other.row.yaw,
                    pitch: other.row.pitch,
                    skin: self.skin(Who::Peer(other.row.id)),
                    air: 0.0,
                    safe: other.row.safe_ms > 0,
                    team: if line.mode == Mode::Tdm { other.team } else { None },
                    run: 0.0,
                });
            }
        }
        for p in &mut self.people {
            let track = self.tracks.entry(p.who).or_insert(Track {
                feet: p.feet,
                vel: [0.0; 3],
                run: 0.0,
                still: 0.0,
                air: 0.0,
                seen: now,
            });
            let step = sub(p.feet, track.feet);
            if dt > 0.0 && step.iter().all(|v| v.abs() < TELEPORT) {
                let k = 1.0 - (-18.0 * dt).exp();
                for i in 0..3 {
                    track.vel[i] += (step[i] / dt - track.vel[i]) * k;
                }
                track.run += track.vel[0].hypot(track.vel[2]) * dt;
            }
            (track.feet, track.seen) = (p.feet, now);
            // Nobody says whether they stand; whoever neither rises nor falls does.
            track.still = if track.vel[1].abs() < 0.8 { track.still + dt } else { 0.0 };
            let air = f64::from(u8::from(track.still < 0.05));
            track.air += (air - track.air) * (1.0 - (-14.0 * dt).exp());
            (p.vel, p.run, p.air) = (track.vel, track.run, track.air);
        }
        self.tracks.retain(|_, t| t.seen == now);
    }
}
