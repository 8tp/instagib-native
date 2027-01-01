//! A match as this machine sees it: our own body, everybody else, shots and deaths. No window, no
//! picture and no sound; [`News`] tells those what happened.
//!
//! Online the server decides everything but where we look and walk. Our own shot is shown at once,
//! and whether it hit is what the server's rule says about the picture we shot at.

pub mod range;
mod reel;
mod taunt;

use std::collections::HashMap;
use std::sync::Arc;

use aim_rt::clock::now_ns;
use ig_bots::PLAYER;
use ig_items::{Loadout, Look, Slot};
use ig_net::{
    Client, Event, Id, Profile, Status, codec::HOLD, message::Mode, message::Place, message::Point, message::Room,
};
use ig_replay::Recorder;
use ig_replay::recorder::Kill as Written;
use ig_shell::card::Card;
use ig_shell::marks::Marks;
use ig_sim::constants::*;
use ig_sim::spawns::{Memory, Place as Spot, Threat};
use ig_sim::{Input, Player, Target, Vec3, nearest_wall, shoot_through, view_dir};
use serde::Deserialize;

use crate::bots::{Against, Dice, Solo};
use crate::fx::Finisher;
use crate::medals::{Medal, Medals};
use crate::people::{plain_name, skin_named, skin_of};
use crate::steps::STRIDE;
use crate::world::{World, map_name};
use range::Drills;
use reel::{Chase, Reel};
use taunt::Taunts;

pub use reel::{Heard, Lens, Showing, Sight, Stands};

/// Further than this in one tick is no walk but a respawn.
const TELEPORT: f64 = 2.0;
/// The server hides whoever died for this long.
const DEAD: f64 = 2.4;
const SAFE: f64 = 1.5;
const MOVED: f64 = 1e-4;
const HEARTBEAT: f64 = 0.25;
/// The same at the Drive-in.
const REST: f64 = 1.0;
/// A press this long before the gun is ready shoots as soon as it is. `src/game/trigger.ts`.
const EARLY: f64 = 0.15;
/// Somebody who died is not drawn where they stood, though the snapshots still show them for as long
/// as we are behind.
const GONE: f64 = 1.4;
/// Seconds before the first shot of a match alone.
const WARM_UP: f64 = 3.0;
/// Bots that keep us company while we wait for people.
const COMPANY: usize = 3;
/// The camera follows the feet onto a ledge softly, and faster down one.
const LAG_UP: f64 = 14.0;
const LAG_DOWN: f64 = 28.0;
const MOST_LAG: f64 = 0.6;
/// After a longer pause than this many ticks, time was lost and is not made up.
const MOST_TICKS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    /// Our last kill was more than that, and how many it was of a quick chain. All it was, the greatest
    /// last.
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
    /// Somebody begins a taunt: this one, or the one they have on.
    Taunt {
        by: Who,
        look: Option<Look>,
    },
    /// We shot a robot of the training range. Nothing counts it but the range.
    Out {
        victim: Who,
        skin: usize,
        at: Vec3,
        headshot: bool,
    },
    /// A robot there shot us: for a moment we are out, or it only hurts.
    Struck {
        dead: bool,
    },
    /// One of them has just come, here.
    Came(Vec3),
    /// Somebody is back, in a film of the match.
    Back(Who),
    /// A door turned our view.
    Turned(f64),
    /// The world is another one.
    Map,
    /// A match begins, and what happened before is not of it.
    Fresh,
    Chat(ig_net::message::Said),
    Said(String),
    /// The server does not let us in, and why.
    Refused(String),
}

#[derive(Clone, Copy, Debug)]
pub struct Death {
    /// Seconds until we are back.
    pub left: f64,
    /// So much longer it may still stay, to see them taunt.
    stays: f64,
    pub by: Who,
    pub at: Vec3,
    /// Which way we looked and went.
    pub yaw: f64,
    pub pitch: f64,
    pub vel: Vec3,
}

/// What the server says of our own card.
#[derive(Debug, Deserialize)]
pub struct OurCard {
    card: Option<Card>,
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
    /// Whoever won, and their team if it was one: then they are its best. Neither: nobody told us.
    pub winner: Option<Who>,
    pub side: Option<u8>,
    pub won: bool,
    /// Of those who were there, as far as the server has them.
    pub cards: Vec<(Who, Card)>,
}

/// A match of others, seen through the eyes of one of them: they are [`Who::Me`] for as long.
#[derive(Clone, Debug, Default)]
pub struct Watch {
    /// Everybody who plays, always in the same order.
    pub all: Vec<Id>,
    pub who: Option<Id>,
    /// They are to be seen, and not waiting to come back.
    pub there: bool,
    /// The match is over, and those who play choose the next map.
    pub over: bool,
}

/// King of the Hill: where it is, and whose.
#[derive(Clone, Copy, Debug)]
pub struct Hill<'a> {
    pub now: &'a Place,
    /// Where it goes, from a while before it does.
    pub next: Option<&'a Place>,
    /// Seconds.
    pub moves_in: f64,
    /// Who gets the points.
    pub by: Option<Who>,
    /// While it is contested, one of those who want it from them.
    pub vs: Option<Who>,
    /// Whose it is where there are teams.
    pub team: Option<u8>,
    pub contested: bool,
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

/// What only whoever plays alone has to count.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Run {
    /// Not the points of a hill.
    pub kills: u32,
    pub headshots: u32,
    pub boosts: u32,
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
    /// Seconds until the next shot, as of `at`, the last step.
    pub reload: f64,
    pub(crate) at: u64,
    /// What the player has chosen that a camera has to know.
    pub sight: Sight,
    /// The match as it was, for what is shown of it again.
    tape: Recorder<Who>,
    /// The match's own clock when the tape began: who comes late has none of what was before.
    tape_from: f64,
    /// The hill, each time something about it changed.
    hills: Vec<reel::HillThen>,
    reel: Option<Reel>,
    chase: Option<Chase>,
    taunts: Taunts,
    /// Another moment is on the screen now: nothing that is in the air belongs to it.
    pub cut: bool,
    /// We are in somebody else's head, or back in ours: names stand for others now.
    pub swapped: bool,
    /// What the ears have to know of it.
    pub heard: Vec<Heard>,
    /// Everybody who was in this match, also once they have left.
    met: HashMap<Id, Profile>,
    /// The button went down a moment too early.
    early: bool,
    /// Where our last shot went, sideways, and where we look since. Only measured, never shown.
    pub shot: Option<(f64, f64)>,
    safe: f64,
    pub death: Option<Death>,
    pub vote: Option<Vote>,
    pub frags: u16,
    pub deaths: u16,
    /// Of our shots, how many there were and how many hit. Online the server counts, and only those
    /// at somebody.
    pub shots: u32,
    pub hits: u32,
    pub medals: Medals,
    /// What the server said each of them had on for their last kill, for the films too.
    finishers: HashMap<Who, Finisher>,
    /// What the server said of the cards of those who got somebody.
    cards: HashMap<Who, Card>,
    /// Our account's, for a match alone, of which the server knows nothing.
    pub ours: Option<Arc<OurCard>>,
    /// Kills, deaths and headshots of everybody, as far as we saw them.
    tallies: HashMap<Who, [u32; 3]>,
    pub run: Run,
    warm_up: f64,
    /// Metres the drawn eye still is below a ledge we stepped onto.
    lag: f64,
    /// Seconds since the beginning.
    clock: f64,
    /// Nobody has died yet.
    unbled: bool,
    /// It was said that the next kill may end the match.
    pointed: bool,
    /// How far behind we were at worst, and whether it was said that we came back from that.
    behind: u32,
    back: bool,
    /// Metres since our last step.
    stride: f64,
    pub line: Option<Client>,
    /// The open matches, as the server last said.
    pub rooms: Option<Vec<Room>>,
    pub joined: bool,
    /// The server has let us into the Drive-in, just now.
    pub arrived: bool,
    /// After how many ticks it gets to hear where we are, and which way our body stands, if not as we look.
    pub sends: (u32, Option<f64>),
    /// It counts for the ladder.
    pub ranked: bool,
    /// We are in no match but look on at one.
    pub watch: Option<Watch>,
    sent: Sent,
    /// The bots of a match without a server, or those that wait with us.
    pub solo: Option<Solo>,
    /// This is no match but the training range.
    pub range: Option<Drills>,
    /// Milliseconds since such a match went live.
    live: f64,
    /// The bots neither see nor hit us: for pictures and measurements.
    pub spared: bool,
    dice: Dice,
    spawns: Memory,
    people: Vec<Person>,
    /// Who just died, and for how long that is remembered at most.
    gone: Vec<(Id, f64)>,
    tracks: HashMap<Who, Track>,
    events: Vec<Event>,
    /// The stick since the last upload, for the server: `ig_pads::Sample::bytes`, all ones for nothing.
    pub stick: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// What the server said to the pages.
    pub said: Vec<serde_json::Value>,
    pub news: Vec<News>,
    /// There is no match for us here, or no longer, and why.
    pub ended: Option<String>,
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

/// Why the Drive-in has let us go.
fn gone(why: &str) -> &'static str {
    match why {
        "asleep" => "You were away too long",
        "elsewhere" => "Already open somewhere else",
        _ => "The Drive-in is closed",
    }
}

pub fn team_name(team: u8) -> &'static str {
    if team == 0 { "Red" } else { "Blue" }
}

/// Whoever plays alone, by the number the bots know them by.
fn bot(id: usize) -> Who {
    if id == PLAYER { Who::Me } else { Who::Bot(id) }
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
            at: now,
            sight: Sight::default(),
            tape: Recorder::new(Who::Me),
            tape_from: 0.0,
            hills: Vec::new(),
            reel: None,
            chase: None,
            taunts: Taunts::default(),
            cut: false,
            swapped: false,
            heard: Vec::new(),
            met: HashMap::new(),
            early: false,
            shot: None,
            safe: SAFE,
            death: None,
            vote: None,
            frags: 0,
            deaths: 0,
            shots: 0,
            hits: 0,
            medals: Medals::default(),
            finishers: HashMap::new(),
            cards: HashMap::new(),
            ours: None,
            tallies: HashMap::new(),
            run: Run::default(),
            warm_up: 0.0,
            lag: 0.0,
            clock: 0.0,
            unbled: true,
            pointed: false,
            behind: 0,
            back: false,
            stride: 0.0,
            line: None,
            rooms: None,
            joined: false,
            arrived: false,
            sends: (1, None),
            ranked: false,
            watch: None,
            sent: Sent { pos: [f64::NAN; 3], look: [0.0; 2], tick: 0, moved: false, at: 0 },
            solo: None,
            range: None,
            live: 0.0,
            spared: false,
            dice: Dice::new(now),
            spawns: Memory::default(),
            people: Vec::new(),
            gone: Vec::new(),
            tracks: HashMap::new(),
            events: Vec::new(),
            stick: std::sync::Arc::new(u64::MAX.into()),
            said: Vec::new(),
            news: Vec::new(),
            ended: None,
        }
    }

    /// Alone with bots.
    pub fn offline(map: &str, against: Against, seed: u64) -> Result<Game, String> {
        let mut game = Game::new(World::load(map)?);
        game.dice = Dice::new(seed);
        game.joined = true;
        game.muster(against);
        Ok(game)
    }

    /// Everybody for a new match on the map that is there. We begin on its first spot.
    fn muster(&mut self, against: Against) {
        self.solo = Some(Solo::new(&self.world.arena, against, &mut self.dice));
        let spawn = self.world.arena.spawn;
        self.stand((spawn, self.world.arena.spawn_yaw(spawn)));
        self.live = 0.0;
        self.warm_up();
    }

    /// Nobody plays yet: an empty street, for behind the menu.
    pub fn idle() -> Result<Game, String> {
        Ok(Game::new(World::load(crate::front::MAP)?))
    }

    /// The same anywhere: for pictures.
    pub fn on(world: World) -> Game {
        Game::new(world)
    }

    /// Joins a room as soon as the server offers one.
    pub fn online(line: Client) -> Result<Game, String> {
        let mut game = Game::idle()?;
        game.line = Some(line);
        Ok(game)
    }

    /// Nobody moves or shoots before a match alone begins, and nobody hits us right after.
    fn warm_up(&mut self) {
        (self.warm_up, self.safe, self.unbled) = (WARM_UP, WARM_UP + SAFE, true);
    }

    /// Where to come back offline, and which way to look: the web game's own choice.
    fn come_back(&mut self) -> (Vec3, f64) {
        let (team, arena) = (self.team(), &self.world.arena);
        let up = self.solo.iter().flat_map(|s| &s.squad.bots).filter(|b| b.alive);
        let bodies: Vec<Vec3> = up.clone().map(|b| b.brain.pos).collect();
        let foes = up.filter(|b| team.is_none() || b.brain.team != team);
        let threats: Vec<Threat> = foes.map(|b| Threat { feet: b.brain.pos, yaw: None }).collect();
        let mut choose = |place: Option<&dyn Fn(usize) -> Spot>| {
            self.spawns.choose_for(&arena.spawns, &threats, &bodies, &arena.boxes, place, || self.dice.roll())
        };
        let chosen = match &self.solo {
            Some(solo) => solo.with_place(choose),
            None => choose(None),
        };
        let at = chosen.map_or(arena.spawn, |i| arena.spawns[i]);
        (at, arena.spawn_yaw(at))
    }

    /// Puts us there, looking ahead.
    fn stand(&mut self, (at, yaw): (Vec3, f64)) {
        self.put(at);
        (self.me.yaw, self.me.pitch) = (yaw, 0.0);
    }

    /// The same for a place the server names. An older one does not say which way to look.
    fn place(&self, to: Point) -> (Vec3, f64) {
        let at = to.into();
        (at, to.yaw.unwrap_or_else(|| self.world.arena.spawn_yaw(at)))
    }

    /// We are in somebody's head: our own while we live, and in a replay that of whoever it is about.
    pub fn alive(&self) -> bool {
        self.in_eyes().unwrap_or_else(|| self.lives() || self.filming() && self.death.is_none())
    }

    /// It is really us, and we can do something.
    fn lives(&self) -> bool {
        self.death.is_none() && self.vote.is_none() && self.watch.as_ref().is_none_or(|w| w.there)
    }

    /// Who [`Who::Me`] is on the server.
    fn own_id(&self) -> Option<Id> {
        match &self.watch {
            Some(watch) => watch.who,
            None => self.line.as_ref()?.me,
        }
    }

    /// Seconds that nobody can hit us, where a server says so.
    pub fn shield(&self) -> f64 {
        let plays = self.watch.is_none() && self.lives() && self.countdown() <= 0.0;
        let mine = self.line.as_ref().filter(|_| plays).and_then(|l| l.mine);
        mine.map_or(0.0, |m| f64::from(m.safe_ms) / 1000.0)
    }

    /// Nobody can shoot yet.
    pub fn countdown(&self) -> f64 {
        self.line.as_ref().map_or(self.warm_up, |l| l.until(l.resume_at))
    }

    pub fn mode(&self) -> Mode {
        let alone = || self.solo.as_ref().map_or(Mode::Ffa, |s| s.against.mode);
        self.line.as_ref().map_or_else(alone, |l| l.mode)
    }

    /// We are at the Drive-in, where nobody plays.
    pub fn hub(&self) -> bool {
        self.joined && self.line.as_ref().is_some_and(|l| l.mode == Mode::Hub)
    }

    pub fn bots(&self) -> &[ig_bots::Bot] {
        self.solo.as_ref().map_or(&[], |s| &s.squad.bots)
    }

    /// The server has nobody else in our match, and bots that it knows nothing of keep us company.
    pub fn practising(&self) -> bool {
        self.solo.as_ref().is_some_and(|s| s.practice)
    }

    /// Nobody else is in our match on the server.
    pub fn alone(&self) -> bool {
        self.line.as_ref().is_some_and(|l| l.profiles.keys().all(|id| Some(*id) == l.me))
    }

    /// We wait for somebody in a match that others find. In a ranked one they are on their way.
    pub fn waiting(&self) -> bool {
        self.joined && self.alone() && !self.ranked && self.vote.is_none() && !self.hub()
    }

    /// Milliseconds since the match went live. The water hangs on it.
    pub fn match_ms(&self) -> f64 {
        self.line.as_ref().map_or(self.live, Client::live_ms)
    }

    /// The score that ends the match, 0 for none.
    pub fn frag_limit(&self) -> u32 {
        match (&self.solo, &self.line) {
            (Some(solo), _) => solo.limit(),
            (None, Some(line)) => line.rules.frag_limit,
            _ => 0,
        }
    }

    /// What the clock shows, if one runs. Negative once the next kill wins.
    pub fn time_left(&self) -> Option<f64> {
        if let Some(solo) = &self.solo {
            let hill = solo.hill.as_ref()?;
            return Some(if hill.overtime { -1.0 } else { hill.seconds_left() });
        }
        let line = self.line.as_ref()?;
        match &line.rules {
            r if r.overtime => Some(-1.0),
            r if r.ends_at > 0.0 => Some(line.until(r.ends_at)),
            _ => None,
        }
    }

    /// There are two sides: in a team match, and on the hill with enough people.
    pub fn teams(&self) -> bool {
        match (&self.line, &self.solo) {
            (Some(l), _) => match l.mode {
                Mode::Tdm => true,
                Mode::Hill => l.rules.teams || l.team.is_some(),
                _ => false,
            },
            (None, Some(solo)) => solo.teams(),
            _ => false,
        }
    }

    pub fn team(&self) -> Option<u8> {
        let ours = match &self.line {
            Some(line) => line.team,
            None => Some(0),
        };
        ours.filter(|_| self.teams())
    }

    /// Where the hill is, in a match for it.
    pub fn hill(&self) -> Option<Hill<'_>> {
        if let Some(solo) = &self.solo {
            let (hill, now, next) = solo.hills()?;
            let r = &hill.rules;
            return Some(Hill {
                now,
                next,
                moves_in: (r.moves_at - hill.now) / 1000.0,
                by: r.holder.map(bot),
                vs: r.rival.map(bot),
                team: r.side.filter(|_| hill.teams).map(|side| side as u8),
                contested: r.contested,
            });
        }
        let line = self.line.as_ref().filter(|l| l.mode == Mode::Hill)?;
        let hill = line.hill.as_ref()?;
        Some(Hill {
            now: &hill.hill,
            next: hill.next.as_ref(),
            moves_in: line.until(hill.moves_at),
            by: hill.by.map(|id| self.who(id)),
            vs: hill.vs.map(|id| self.who(id)),
            team: hill.team,
            contested: hill.contested,
        })
    }

    /// Which of the colours somebody wears.
    pub fn skin(&self, who: Who) -> usize {
        let of = |id: &Id| skin_named(self.profile(id)?.looks.id(Slot::Dye));
        let who = self.real(who);
        let own = match who {
            Who::Me => self.own_id().as_ref().and_then(of),
            Who::Bot(_) if self.range.is_some() => self.range.as_ref().and_then(|r| r.skin(who)),
            Who::Bot(i) => self.bots().get(i).and_then(|b| skin_named(b.wears.iter().find(|w| w.0 == "dye")?.1)),
            Who::Peer(id) => of(&id),
        };
        own.unwrap_or_else(|| skin_of(self.name_really(who)))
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

    /// How far our eye is below a ledge we stepped onto.
    pub fn lag(&self) -> f64 {
        self.lag
    }

    /// Nothing we began goes on.
    pub fn still(&mut self) {
        self.stop_taunt();
    }

    /// Stands us somewhere, for pictures and tests.
    pub fn put(&mut self, feet: Vec3) {
        self.me.respawn(feet);
        self.before = feet;
    }

    /// A picture that stands still: us there, looking that way, and these people. Never advanced.
    pub fn pose(&mut self, (feet, yaw, pitch): (Vec3, f64, f64), people: Vec<Person>) {
        self.put(feet);
        (self.me.yaw, self.me.pitch, self.me.on_ground) = (yaw, pitch, true);
        self.people = people;
    }

    /// Everybody else, as of the last [`Game::advance`].
    pub fn people(&self) -> &[Person] {
        &self.people
    }

    pub fn side(&self, who: Who) -> Side {
        let ours = self.team();
        let id = match self.real(who) {
            Who::Me if self.watch.is_none() => return Side { team: ours, ..Side::default() },
            Who::Me => self.own_id(),
            Who::Bot(i) => {
                let team = self.bots().get(i).and_then(|b| b.brain.team);
                return Side { team, mate: team.is_some() && team == ours, bot: true };
            }
            Who::Peer(id) => Some(id),
        };
        let Some(p) = id.and_then(|id| self.profile(&id)) else { return Side::default() };
        let team = p.team.filter(|_| self.teams());
        Side { team, mate: team.is_some() && team == ours, bot: p.bot }
    }

    /// The kills of a team, with those of players who have left.
    fn team_kills(&self, team: u8) -> u32 {
        let Some(line) = &self.line else {
            let theirs = self.bots().iter().filter(|b| b.brain.team == Some(team)).map(|b| b.frags).sum::<u32>();
            return theirs + if self.team() == Some(team) { self.frags.into() } else { 0 };
        };
        let of = |id: &Id| line.profiles.get(id).and_then(|p| p.team) == Some(team);
        line.scores.iter().filter(|(id, _)| of(id)).map(|(_, s)| u32::from(s.0)).sum::<u32>()
            + line.rules.team_base.map_or(0, |b| b.get(usize::from(team)).copied().unwrap_or(0))
    }

    /// Our kills or our team's, and the most that anybody else has.
    pub fn standing(&self) -> (u32, u32) {
        if let Some(team) = self.team() {
            return (self.team_kills(team), self.team_kills(1 - team.min(1)));
        }
        (self.frags.into(), self.others_scores().max().unwrap_or(0))
    }

    /// The two best scores of all sides, which may be the same one: two bots that are level go on.
    fn front_two(&self) -> (u32, u32) {
        let (ours, theirs) = self.standing();
        if self.team().is_some() {
            return (ours.max(theirs), ours.min(theirs));
        }
        self.others_scores().fold((ours, 0), |(a, b), s| if s > a { (s, a) } else { (a, b.max(s)) })
    }

    fn others_scores(&self) -> impl Iterator<Item = u32> {
        let line = self.line.as_ref().filter(|_| self.solo.is_none());
        let people = line.into_iter().flat_map(|l| l.scores.iter().filter(|(id, _)| Some(**id) != l.me));
        people.map(|(_, s)| u32::from(s.0)).chain(self.bots().iter().map(|b| b.frags))
    }

    /// Of everybody who is for themselves, counted from 1. Whoever has as many shares it.
    pub fn rank(&self) -> u32 {
        self.others_scores().filter(|s| *s > self.frags.into()).count() as u32 + 1
    }

    pub fn name(&self, who: Who) -> String {
        self.name_of(who).into()
    }

    pub fn name_of(&self, who: Who) -> &str {
        self.name_really(self.real(who))
    }

    fn name_really(&self, who: Who) -> &str {
        let of = |id: &Id| self.profile(id).map(|p| plain_name(&p.name));
        match who {
            Who::Me => self.own_id().as_ref().and_then(of).unwrap_or("You"),
            Who::Bot(_) if self.range.is_some() => self.range.as_ref().and_then(|r| r.name(who)).unwrap_or("?"),
            Who::Bot(i) => self.bots().get(i).map_or("?", |b| &b.name),
            Who::Peer(id) => of(&id).unwrap_or("?"),
        }
    }

    /// What somebody wears, as the server has it.
    pub fn looks(&self, who: Who) -> Option<&Loadout> {
        let id = match self.real(who) {
            Who::Me => self.own_id()?,
            Who::Peer(id) => id,
            Who::Bot(_) => return None,
        };
        self.profile(&id).map(|p| &p.looks)
    }

    /// Somebody's card, as the server told when they first got somebody, or at the end of the match.
    pub fn card(&self, who: Who) -> Option<&Card> {
        let who = self.real(who);
        let last = self.vote.as_ref().and_then(|v| v.cards.iter().find(|c| c.0 == who).map(|c| &c.1));
        last.or_else(|| self.cards.get(&who)).or_else(|| {
            let ours = self.ours.as_ref().filter(|_| who == Who::Me && self.line.is_none());
            ours.and_then(|o| o.card.as_ref())
        })
    }

    /// Their kills, deaths and headshots since we are here.
    pub fn tally(&self, who: Who) -> [u32; 3] {
        self.tallies.get(&self.real(who)).copied().unwrap_or_default()
    }

    /// What stands beside their name.
    pub fn marks(&self, who: Who) -> Marks {
        let id = match self.real(who) {
            Who::Me => self.own_id(),
            Who::Peer(id) => Some(id),
            Who::Bot(_) => None,
        };
        id.and_then(|id| self.profile(&id)).map_or([false; 3], |p| [p.admin, p.verified, p.pad])
    }

    /// Their kills in this match.
    pub fn kills(&self, who: Who) -> u32 {
        let of = |id: &Id| self.line.as_ref().and_then(|l| l.scores.get(id)).map_or(0, |s| s.0.into());
        match self.real(who) {
            Who::Me if self.watch.is_none() => self.frags.into(),
            Who::Me => self.own_id().as_ref().map_or(0, of),
            Who::Bot(i) => self.bots().get(i).map_or(0, |b| b.frags),
            Who::Peer(id) => of(&id),
        }
    }

    /// Somebody of this match, also once they have left.
    fn profile(&self, id: &Id) -> Option<&Profile> {
        self.line.as_ref()?.profiles.get(id).or_else(|| self.met.get(id))
    }

    /// Turns the head. Called with everything the mouse did, before the shot it led to.
    pub fn look(&mut self, left: f64, up: f64) {
        // In a taunt we do not turn, or its camera would show what is behind us.
        if self.lives() && self.watch.is_none() && !self.taunting() {
            self.me.yaw += left;
            if let Some(shot) = &mut self.shot {
                shot.1 = self.me.yaw;
            }
            self.me.pitch = (self.me.pitch + up).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        }
    }

    /// Nothing goes on, until the next step.
    pub fn rest(&mut self, now: u64) {
        (self.last, self.at) = (now, now);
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
        // There it goes by ticks, as everything.
        if self.range.is_none() {
            self.reload = (self.reload - dt).max(0.0);
        }
        self.at = now;
        // Before anything moves, for it goes where the last picture showed them, as any shot.
        if !self.armed() {
            self.early = false;
        } else if self.early && self.reload <= 0.0 {
            self.shoot();
        }
        self.listen();
        self.company();
        self.warm_up = (self.warm_up - dt).max(0.0);
        self.lag *= (-if self.lag > 0.0 { LAG_UP } else { LAG_DOWN } * dt).exp();
        self.choose();
        self.safe = (self.safe - dt).max(0.0);
        let stays = self.stays_for(dt);
        if let Some(death) = &mut self.death {
            death.stays -= stays;
            death.left -= dt - stays;
            if death.left <= 0.0 {
                self.death = None;
                self.safe = SAFE;
                self.news.push(News::Respawned);
            }
        }
        // What is done in a tick is on the screen once the frame is.
        self.tape.lead = dt;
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
        self.tape.lead = 0.0;
        self.see(dt, now);
        self.write_down(dt);
        self.point();
    }

    /// Says once when one more kill ends the match.
    fn point(&mut self) {
        if self.vote.is_some() || self.watch.is_some() {
            return;
        }
        let limit = self.frag_limit();
        let (ours, theirs) = self.standing();
        // A fifth of the match behind, and then ahead of everybody.
        self.behind = self.behind.max(theirs.saturating_sub(ours));
        if !self.back && self.behind >= (limit + 2).div_euclid(5).max(2) && ours > theirs {
            self.back = true;
            self.news.push(News::Medal(Medal::Comeback, self.medals.chain));
        }
        if !self.pointed && limit > 1 && ours.max(theirs) + 1 == limit {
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
        let frozen = self.countdown() > 0.0;
        if !frozen {
            self.live += TICK_DT * 1000.0;
        }
        self.spawns.step(TICK_DT);
        self.before = self.me.pos;
        if self.death.is_some() {
            self.wakes(input);
        } else if self.lives() && self.joined {
            let input = self.held_still(input);
            match self.range {
                Some(_) => self.train(input, now),
                None => self.go(input, frozen, now),
            }
        }
        if self.vote.is_none() {
            self.bots_go(frozen);
        }
    }

    fn go(&mut self, input: Input, frozen: bool, now: u64) {
        let ground = self.world.arena.ground(self.match_ms());
        self.me.step_on(input, TICK_DT, &ground, frozen);
        let e = self.me.events;
        if let Some(door) = e.door {
            // As if the room we came from went on behind the door we come out of.
            self.before = door.carried(self.before);
            self.news.push(News::Turned(door.turn));
        }
        if e.stepped != 0.0 {
            self.before[1] += e.stepped;
            self.lag = (self.lag + e.stepped).clamp(-MOST_LAG, MOST_LAG);
        }
        if let Some(at) = e.boosted {
            self.run.boosts += 1;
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
        if self.range.is_none() && self.world.arena.lost(self.me.pos) {
            let at = self.come_back();
            self.stand(at);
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
        // Also when nothing is sent: a stick at rest says nothing.
        let stick = self.stick.swap(u64::MAX, std::sync::atomic::Ordering::Relaxed);
        let Some(line) = &self.line else { return };
        let (every, turned) = self.sends;
        if !self.tick.is_multiple_of(every) {
            return;
        }
        let (pos, look) = (self.me.pos, [turned.unwrap_or(self.me.yaw), self.me.pitch]);
        // NaN stands for not sent yet.
        let far = |a: &[f64], b: &[f64]| a.iter().zip(b).any(|(a, b)| b.is_nan() || (a - b).abs() > MOVED);
        let moved = far(&pos, &self.sent.pos) || far(&look, &self.sent.look);
        let quiet = now.saturating_sub(self.sent.at) as f64 / 1e9;
        if !moved && !self.sent.moved && quiet < if self.hub() { REST } else { HEARTBEAT } {
            return;
        }
        let flags = if self.sent.at != 0 && self.tick - self.sent.tick > every { HOLD } else { 0 };
        line.upload(pos, look[0], look[1], self.tick, flags, (stick != u64::MAX).then(|| stick.to_le_bytes()));
        self.sent = Sent { pos, look, tick: self.tick, moved, at: now };
    }

    /// We may shoot, if the gun is ready.
    fn armed(&self) -> bool {
        let may = self.range.as_ref().is_none_or(Drills::may_fire);
        self.lives() && self.joined && self.countdown() <= 0.0 && !self.taunting() && may
    }

    /// Pulls the trigger now. False while the gun is not ready.
    pub fn fire(&mut self) -> bool {
        self.fire_at(self.at)
    }

    /// The same when the button went down at `t`, since the last step. Just before the gun is ready it
    /// is remembered, and the shot goes where we look then.
    pub fn fire_at(&mut self, t: u64) -> bool {
        let since = if self.range.is_some() { 0.0 } else { t.saturating_sub(self.at) as f64 / 1e9 };
        let left = self.reload - since;
        self.early = self.armed() && left > 0.0 && left <= EARLY;
        let now = self.armed() && left <= 0.0;
        if now {
            self.shoot();
        }
        now
    }

    fn shoot(&mut self) {
        if self.range.is_some() {
            return self.shoot_there();
        }
        (self.reload, self.safe, self.early) = (RAIL_COOLDOWN, 0.0, false);
        self.shot = Some((self.me.yaw, self.me.yaw));
        let dir = view_dir(self.me.yaw, self.me.pitch);
        let from = along(self.eye(), dir, RAIL_START);
        let wall = nearest_wall(from, dir, &self.world.walls);
        let reach = wall.map_or(RAIL_RANGE, |w| w.0);
        let team = self.team();
        let friend = |p: &Person| p.team.is_some() && p.team == team;
        let targets = self.people.iter().enumerate().filter(|(_, p)| !p.safe && !friend(p));
        let hits = shoot_through(from, dir, reach, targets.map(|(index, p)| Target { feet: p.feet, index }));
        let hits: Vec<(Who, bool)> = hits.into_iter().map(|h| (self.people[h.index].who, h.headshot)).collect();
        self.news.push(News::Shot { by: Who::Me, from, to: along(from, dir, reach), normal: wall.map(|w| w.1) });
        let seems = match &self.line {
            Some(line) => {
                line.shoot(from, dir, reach);
                // Where people are only guessed to be, the server may well see them elsewhere.
                !line.guessing()
            }
            None => {
                self.shots += 1;
                self.hits += u32::from(!hits.is_empty());
                true
            }
        };
        if let Some((_, headshot)) = hits.first().filter(|_| seems) {
            self.news.push(News::Hit { headshot: *headshot });
        }
        let end = along(from, dir, reach);
        self.tape.shot(Who::Me, from, end, 0.0);
        if let Some(solo) = &mut self.solo {
            let team = solo.teams().then_some(0);
            solo.squad.hear(from, end, PLAYER, team, &mut || self.dice.roll());
        }
        for (who, headshot) in hits {
            let (Who::Bot(i), Some(solo)) = (who, &mut self.solo) else { continue };
            let at = solo.squad.bots[i].brain.pos;
            solo.squad.kill(i, &mut self.spawns);
            self.frags += u16::from(solo.hill.is_none());
            self.fell_here(Who::Me, who, headshot, at);
        }
    }

    /// How the bots see us.
    fn target(&self) -> Option<ig_bots::Target> {
        let there = self.joined && self.lives() && !self.spared;
        there.then(|| ig_bots::Target { id: PLAYER, pos: self.me.pos, team: self.team(), invuln: self.safe > 0.0 })
    }

    fn bots_go(&mut self, frozen: bool) {
        let (us, ms) = (self.target(), self.match_ms());
        let Some(solo) = &mut self.solo else { return };
        solo.tick((&self.world.arena, ms), us, frozen, (&mut self.spawns, &mut self.dice));
        if frozen {
            return;
        }
        for k in 0..solo.squad.fired.len() {
            self.bot_shoots(k, ms);
        }
        let us = self.target();
        let Some(solo) = &mut self.solo else { return };
        self.frags += solo.climb(us, &mut self.dice) as u16;
        let taunts: Vec<Who> = self.bots().iter().enumerate().filter(|b| b.1.taunted).map(|b| Who::Bot(b.0)).collect();
        for by in taunts {
            self.they_taunt(by, None);
        }
        let (ours, theirs) = self.standing();
        let (first, second) = self.front_two();
        let hill = self.solo.as_mut().and_then(|s| s.hill.as_mut());
        if hill.is_some_and(|h| h.over(first, second)) && self.vote.is_none() {
            let best = |game: &Game| {
                let other = |b: &&ig_bots::Bot| b.brain.team.is_none() || b.brain.team != game.team();
                let all = game.bots().iter().enumerate().filter(|(_, b)| other(b));
                all.max_by_key(|(_, b)| b.frags).map_or(Who::Me, |(i, _)| Who::Bot(i))
            };
            self.over(if ours > theirs { Who::Me } else { best(self) });
        }
    }

    fn bot_shoots(&mut self, k: usize, ms: f64) {
        let us = self.target();
        let Some(solo) = &mut self.solo else { return };
        let fired = solo.squad.fired[k];
        let hit = solo.resolve(fired, (&self.world.arena, ms), us, (&mut self.spawns, &mut self.dice));
        let (by, from) = (Who::Bot(fired.by), fired.shot.from);
        // A beam ends in whoever it hits.
        let wall = nearest_wall(from, fired.shot.dir, &self.world.walls).filter(|_| hit.victim.is_none());
        self.news.push(News::Shot { by, from, to: hit.end, normal: wall.map(|w| w.1) });
        self.tape.shot(by, from, hit.end, 0.0);
        match hit.victim {
            None => {}
            Some(PLAYER) => self.we_fall(by),
            Some(i) => {
                let at = self.bots()[i].brain.pos;
                self.fell_here(by, Who::Bot(i), false, at);
            }
        }
    }

    /// Somebody gets us, for tests.
    pub fn fall_to(&mut self, by: Who) {
        self.we_fall(by);
    }

    fn we_fall(&mut self, by: Who) {
        let at = self.me.pos;
        self.deaths += 1;
        self.spawns.died(at);
        let back = self.come_back();
        self.die(by, at, back, None);
        self.fell_here(by, Who::Me, false, at);
    }

    /// Somebody died where nobody else decides it, and the score is counted.
    fn fell_here(&mut self, killer: Who, victim: Who, headshot: bool, at: Vec3) {
        self.write_kill(killer, victim, headshot, at);
        let first = std::mem::take(&mut self.unbled);
        self.fell(killer, victim, [self.name(killer), self.name(victim)], headshot, first, at);
        let (ours, theirs) = self.standing();
        // On the hill the points end it, and while we wait for people nothing does.
        let ends = self.solo.as_ref().is_some_and(|s| s.hill.is_none() && !s.practice);
        if ends && ours.max(theirs) >= self.frag_limit() && self.vote.is_none() {
            self.over(killer);
        }
    }

    /// Bots that only keep us company: while we wait for somebody in a match that others can join.
    /// The server does not know them, and nothing that happens with them counts.
    pub fn practise(&mut self) {
        if !self.waiting() || self.solo.is_some() {
            return;
        }
        let against = match self.mode() {
            Mode::Duel => Against { mode: Mode::Duel, bots: 1, skill: 0 },
            _ => Against { mode: Mode::Ffa, bots: COMPANY, skill: 0 },
        };
        let mut solo = Solo::new(&self.world.arena, against, &mut self.dice);
        solo.practice = true;
        self.solo = Some(solo);
        self.fresh();
        (self.safe, self.unbled) = (WARM_UP + SAFE, true);
    }

    /// They leave as soon as there is anybody, and take everything they brought with them.
    fn company(&mut self) {
        let online = self.line.as_ref().is_some_and(|l| l.status == Status::Online);
        if !self.practising() || self.alone() && online && self.vote.is_none() {
            return;
        }
        (self.solo, self.death, self.safe) = (None, None, 0.0);
        self.fresh();
    }

    /// The end of a match alone. There is no vote on what comes next: whoever wants to, plays again.
    pub fn over(&mut self, winner: Who) {
        let side = self.side(winner).team;
        let winner = side.and_then(|team| self.best_of(team)).unwrap_or(winner);
        let won = side.map_or(winner == Who::Me, |team| self.team() == Some(team));
        self.vote = Some(Vote { winner: Some(winner), side, won, ..Vote::default() });
        self.death = None;
        let by_kill = self.solo.as_ref().is_none_or(|s| s.hill.is_none());
        if !self.begin_reel(Some(winner), None, by_kill) {
            self.news.push(News::Over { won });
        }
    }

    /// The seconds of the vote.
    fn choose(&mut self) {
        if let (Some(vote), Some(line)) = (&mut self.vote, &self.line) {
            vote.left = line.until(vote.ends_at);
        }
    }

    /// Our vote for the next map.
    pub fn want(&mut self, map: &str) {
        if let Some(line) = &self.line {
            line.vote(map);
        }
    }

    /// Nothing has happened yet in this match.
    fn fresh(&mut self) {
        (self.frags, self.deaths, self.shots, self.hits) = (0, 0, 0, 0);
        self.tape.reset(Who::Me);
        self.hills.clear();
        self.met.clear();
        (self.pointed, self.behind, self.back) = (false, 0, false);
        (self.medals, self.run) = (Medals::default(), Run::default());
        self.finishers.clear();
        self.cards.clear();
        self.tallies.clear();
        self.news.push(News::Fresh);
    }

    /// How those fall apart who somebody gets, if the server has said so. What we have on we know ourselves.
    pub fn finisher(&self, who: Who) -> Option<Finisher> {
        self.finishers.get(&self.real(who)).copied()
    }

    /// Somebody died, whoever decided it.
    fn fell(&mut self, killer: Who, victim: Who, names: [String; 2], headshot: bool, first: bool, at: Vec3) {
        let (skins, sides) = ([killer, victim].map(|w| self.skin(w)), [killer, victim].map(|w| self.side(w)));
        self.news.push(News::Kill { killer, victim, names, sides, skins, headshot, at });
        if killer != victim {
            let theirs = self.tallies.entry(self.real(killer)).or_default();
            (theirs[0], theirs[2]) = (theirs[0] + 1, theirs[2] + u32::from(headshot));
        }
        self.tallies.entry(self.real(victim)).or_default()[1] += 1;
        if self.watch.is_some() {
            // Theirs, not ours.
        } else if victim == Who::Me {
            self.medals.died();
        } else if killer == Who::Me {
            self.run.kills += 1;
            self.run.headshots += u32::from(headshot);
            let airborne = !self.me.on_ground;
            let medals = self.medals.killed(self.clock, headshot, first, airborne);
            self.news.extend(medals.into_iter().map(|m| News::Medal(m, self.medals.chain)));
        }
    }

    /// `hit`: our feet where whoever got us saw them.
    pub(crate) fn die(&mut self, by: Who, at: Vec3, back: (Vec3, f64), hit: Option<Vec3>) {
        self.stop_taunt();
        self.set_out(by, hit);
        let Player { yaw, pitch, vel, .. } = self.me;
        self.death = Some(Death { left: DEAD, stays: taunt::STAYS, by, at, yaw, pitch, vel });
        (self.early, self.reload) = (false, 0.0);
        self.stand(back);
    }

    fn who(&self, id: Id) -> Who {
        if self.own_id() == Some(id) { Who::Me } else { Who::Peer(id) }
    }

    /// The eyes of somebody else: the next ones, or those before.
    pub fn watch_next(&mut self, back: bool) {
        let Some(watch) = self.watch.as_ref().filter(|w| !w.all.is_empty()) else { return };
        let (now, count) = (watch.all.iter().position(|id| Some(*id) == watch.who), watch.all.len());
        self.watch_nth(now.map_or(0, |i| (i + if back { count - 1 } else { 1 }) % count));
    }

    pub fn watch_nth(&mut self, nth: usize) {
        let Some(watch) = &mut self.watch else { return };
        let Some(id) = watch.all.get(nth).copied().filter(|id| Some(*id) != watch.who) else { return };
        (watch.who, self.reload) = (Some(id), 0.0);
        self.tracks.clear();
    }

    /// Whoever is watched may have left, and others may have come.
    fn watchable(&mut self) {
        let (Some(watch), Some(line)) = (&mut self.watch, &self.line) else { return };
        watch.all.clear();
        watch.all.extend(line.profiles.keys().filter(|id| Some(**id) != line.me));
        watch.all.sort_unstable();
        if watch.who.is_none_or(|id| !watch.all.contains(&id)) {
            watch.who = None;
            self.watch_nth(0);
        }
    }

    /// The next match, on this map. Nothing has changed when it is not there.
    fn enter(&mut self, map: &str, spawn: Option<Point>) -> Result<(), String> {
        if self.world.map.head.id != map {
            self.world =
                World::load(map).map_err(|e| format!("This version doesn't have the map {}: {e}", map_name(map)))?;
            self.spawns = Memory::default();
            self.news.push(News::Map);
        }
        let at = match spawn {
            Some(to) => self.place(to),
            None => self.come_back(),
        };
        let hold_to_hop = self.me.hold_to_hop;
        self.me = Player::new(at.0);
        self.me.hold_to_hop = hold_to_hop;
        self.stand(at);
        (self.death, self.vote, self.reload, self.lag) = (None, None, 0.0, 0.0);
        if self.reel.take().is_some() {
            self.heard.push(Heard::End(0.0));
        }
        self.chase = None;
        self.taunts = Taunts::default();
        self.early = false;
        self.tracks.clear();
        self.gone.clear();
        self.people.clear();
        Ok(())
    }

    /// The same where the server plays. A match we cannot show is none.
    fn follow(&mut self, map: &str, spawn: Option<Point>) {
        self.fresh();
        if let Err(why) = self.enter(map, spawn) {
            self.joined = false;
            self.ended = Some(why);
            if let Some(line) = &mut self.line {
                line.leave();
            }
        }
    }

    fn listen(&mut self) {
        let Some(line) = &mut self.line else { return };
        let mut events = std::mem::take(&mut self.events);
        line.poll_through(&mut events, &self.world.arena.ways);
        for event in events.drain(..) {
            self.hear(event);
        }
        self.events = events;
        let Some(line) = self.line.as_ref().filter(|_| !self.practising()) else { return };
        if let Some(mine) = line.mine {
            (self.frags, self.deaths) = (mine.frags, mine.deaths);
        }
        (self.shots, self.hits) = line.me.map_or((0, 0), |me| line.tally(&me));
    }

    fn hear(&mut self, event: Event) {
        match event {
            Event::Room(id) => {
                if let Some(line) = &mut self.line {
                    line.join(&id);
                }
            }
            Event::Joined(joined) => {
                (self.joined, self.ranked, self.watch) = (true, joined.ranked, None);
                self.solo = None;
                self.sends = (1, None);
                self.arrived = joined.mode == Mode::Hub;
                self.follow(&joined.map_id, Some(joined.spawn));
            }
            Event::Watching(watched) => {
                // The same eyes as before the line was lost.
                let who = self.watch.take().and_then(|w| w.who);
                (self.joined, self.ranked) = (false, false);
                self.watch = Some(Watch { who, ..Watch::default() });
                self.solo = None;
                self.follow(&watched.map_id, None);
            }
            Event::Refused(why, more) => {
                (self.joined, self.watch) = (false, None);
                self.ended = Some(refusal(&why, more));
            }
            Event::Trouble(why) => self.news.push(News::Refused(why)),
            Event::Kill(kill) => {
                let (killer, victim) = (self.who(kill.killer_id), self.who(kill.victim_id));
                let (at, hit) = (kill.victim_pos.into(), kill.hit_pos.map(Into::into));
                if let Some(what) = kill.finisher.as_deref().filter(|_| killer != Who::Me) {
                    self.finishers.insert(killer, Finisher::of(what));
                }
                if let Some(card) = Card::of(kill.killer_card.as_ref()) {
                    self.cards.insert(self.real(killer), card);
                }
                if self.watch.is_none() {
                    let written = Written {
                        server: kill.t,
                        hit,
                        shot: kill.shot.map(reel::told_facts),
                        hill: kill.hill.and_then(reel::told_hill),
                        ..reel::plain_kill(killer, victim, kill.headshot)
                    };
                    self.tape.kill(written, self.line.as_ref().map_or(0.0, |l| l.until_shown(kill.t)));
                }
                if victim == Who::Me && self.watch.is_none() {
                    self.die(killer, at, self.place(kill.respawn_pos), hit);
                } else {
                    self.gone.push((kill.victim_id, GONE));
                }
                let paid = kill.xp.iter().map(|p| p.xp).sum();
                if paid > 0 {
                    self.news.push(News::Paid(paid));
                }
                let names = [kill.killer_name, kill.victim_name].map(|n| plain_name(&n).to_owned());
                self.fell(killer, victim, names, kill.headshot, kill.first_blood, at);
            }
            Event::Moved(to) => self.stand(self.place(to)),
            Event::Beam { by, from, to, t } => {
                let dir = sub(to, from);
                let far = dir.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-6);
                let dir = dir.map(|v| v / far);
                let wall = nearest_wall(from, dir, &self.world.walls).filter(|w| (w.0 - far).abs() < 0.2);
                let by = self.who(by);
                if self.watch.is_none() {
                    self.tape.shot(by, from, to, self.line.as_ref().map_or(0.0, |l| l.until_shown(t)));
                }
                if self.keeps_secret(by) {
                    return;
                }
                if by == Who::Me {
                    self.reload = RAIL_COOLDOWN;
                }
                self.news.push(News::Shot { by, from, to, normal: wall.map(|w| w.1) });
            }
            Event::Vote { .. } if self.watch.is_some() => {
                if let Some(watch) = &mut self.watch {
                    watch.over = true;
                }
            }
            Event::Vote { maps, ends_at, winner, winner_team, order, by, play, cards } => {
                // Of a team that won, the first on the board stands for it.
                let of = |side| order.iter().map(|id| self.who(*id)).find(|who| self.side(*who).team == Some(side));
                let who = winner_team.and_then(of).or(winner.map(|id| self.who(id)));
                let won = match winner_team {
                    Some(team) => self.team() == Some(team),
                    None => who == Some(Who::Me),
                };
                let by = by.into_iter().map(|(id, map)| (self.who(id), map)).collect();
                let cards = cards.into_iter().filter_map(|(id, card)| Some((self.who(id), Card::of(Some(&card))?)));
                let cards = cards.collect();
                let vote = Vote { maps, by, ends_at, winner: who, side: winner_team, won, cards, ..Vote::default() };
                (self.vote, self.death) = (Some(vote), None);
                // Whoever comes while the others choose is not told who won.
                let told = winner.is_some() || winner_team.is_some();
                if told && !self.begin_reel(who, play, false) {
                    self.news.push(News::Over { won });
                }
            }
            Event::Votes(by) => {
                let by = by.into_iter().map(|(id, map)| (self.who(id), map)).collect();
                if let Some(vote) = &mut self.vote {
                    vote.by = by;
                }
            }
            Event::NextMap { map, spawn, .. } => {
                if let Some(watch) = &mut self.watch {
                    watch.over = false;
                }
                self.follow(&map, spawn);
            }
            Event::Taunt { by, look } => {
                let by = self.who(by);
                self.they_taunt(by, look);
            }
            Event::Chat(said) => self.news.push(News::Chat(said)),
            Event::Rooms(rooms) => self.rooms = Some(rooms),
            Event::Page(message) => {
                if message["type"] == "hub-out" {
                    self.joined = false;
                    self.ended = Some(gone(message["why"].as_str().unwrap_or_default()).into());
                }
                self.said.push(message);
            }
        }
    }

    /// Where everybody else is now, and how they got there.
    fn see(&mut self, dt: f64, now: u64) {
        if self.range.is_some() {
            return self.see_robots(dt, now);
        }
        self.watchable();
        if let Some(went) = self.run_reel(dt) {
            self.gather_cast();
            self.follow_feet(went, now);
            return self.be_star();
        }
        self.people.clear();
        // Behind the results nobody is to be seen.
        if self.vote.is_some() && !self.filming() {
            return;
        }
        let share = (self.owed / TICK_DT).clamp(0.0, 1.0);
        for i in 0..self.bots().len() {
            let who = Who::Bot(i);
            let (skin, team) = (self.skin(who), self.side(who).team);
            let Some(solo) = self.solo.as_ref().filter(|s| s.squad.bots[i].alive) else { continue };
            let at = solo.drawn(&self.world.arena, i, share);
            self.people.push(Person {
                who,
                feet: at.feet,
                vel: [0.0; 3],
                yaw: at.yaw,
                pitch: at.pitch,
                skin,
                air: 0.0,
                safe: false,
                team,
                run: 0.0,
            });
        }
        let teams = self.teams();
        if let Some(line) = &self.line {
            let others = line.others();
            self.gone.retain_mut(|(id, left)| {
                *left -= dt;
                *left > 0.0 && others.iter().any(|o| o.row.id == *id)
            });
            for other in others.iter().filter(|o| self.gone.iter().all(|g| g.0 != o.row.id)) {
                let who = self.who(other.row.id);
                self.people.push(Person {
                    who,
                    feet: other.row.pos,
                    vel: [0.0; 3],
                    yaw: other.row.yaw,
                    pitch: other.row.pitch,
                    skin: self.skin(who),
                    air: 0.0,
                    safe: other.row.safe_ms > 0,
                    team: other.team.filter(|_| teams),
                    run: 0.0,
                });
            }
        }
        self.meet();
        self.fly(dt);
        self.swing(dt);
        self.follow_feet(dt, now);
        self.look_through();
    }

    /// Who is here, for when they no longer are.
    fn meet(&mut self) {
        let Some(line) = &self.line else { return };
        if line.profiles.keys().any(|id| !self.met.contains_key(id)) {
            self.met.extend(line.profiles.iter().map(|(id, p)| (*id, p.clone())));
        }
    }

    /// How everybody got to where they are, for their legs.
    fn follow_feet(&mut self, dt: f64, now: u64) {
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

    /// We stand where whoever we watch does, and nobody sees themselves.
    fn look_through(&mut self) {
        let Some(watch) = &mut self.watch else { return };
        let at = self.people.iter().position(|p| p.who == Who::Me);
        watch.there = at.is_some();
        // Else the picture stays where it was.
        if let Some(p) = at.map(|i| self.people.remove(i)) {
            (self.me.pos, self.before, self.me.vel) = (p.feet, p.feet, p.vel);
            (self.me.yaw, self.me.pitch, self.me.on_ground) = (p.yaw, p.pitch, p.air < 0.5);
            self.lag = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn against(mode: Mode, bots: usize, skill: u8) -> Against {
        Against { mode, bots, skill }
    }

    fn run(game: &mut Game, seconds: f64) {
        for _ in 0..(seconds * 100.0) as u32 {
            let now = game.at + 10_000_000;
            game.step_time(0.01, now, &mut Input::default);
        }
    }

    #[test]
    fn bots_shoot_each_other() {
        let mut game = Game::offline("causeway", against(Mode::Ffa, 5, 2), 3).unwrap();
        run(&mut game, WARM_UP);
        // Not us: we are not there.
        game.joined = false;
        run(&mut game, 60.0);
        let (kills, deaths) = game.bots().iter().fold((0, 0), |n, b| (n.0 + b.frags, n.1 + b.deaths));
        assert!(kills >= 3, "{kills} in a minute");
        assert_eq!((kills, game.deaths), (deaths, 0));
    }

    #[test]
    fn each_mode_has_its_own_rules_alone() {
        let duel = Game::offline("library", against(Mode::Duel, 7, 1), 3).unwrap();
        assert_eq!((duel.bots().len(), duel.frag_limit(), duel.teams(), duel.time_left()), (1, 15, false, None));
        let mut tdm = Game::offline("causeway", against(Mode::Tdm, 5, 2), 3).unwrap();
        assert_eq!((tdm.frag_limit(), tdm.team()), (40, Some(0)));
        let side = |game: &Game, team| (0..5).filter(|i| game.side(Who::Bot(*i)).team == Some(team)).count();
        assert_eq!((side(&tdm, 0), side(&tdm, 1)), (2, 3), "we are one of the three");
        run(&mut tdm, WARM_UP);
        tdm.joined = false;
        run(&mut tdm, 40.0);
        let kills = |team| {
            (0..5).filter(|i| tdm.side(Who::Bot(*i)).team == Some(team)).map(|i| tdm.bots()[i].frags).sum::<u32>()
        };
        assert_eq!(tdm.standing(), (kills(0), kills(1)));
        assert!(tdm.standing().0 + tdm.standing().1 > 0);
    }

    #[test]
    fn the_hill_counts_its_seconds_alone() {
        let mut game = Game::offline("causeway", against(Mode::Hill, 2, 2), 3).unwrap();
        assert!(!game.teams() && game.hill().is_some_and(|h| h.by.is_none() && !h.contested));
        assert!(game.time_left().is_some_and(|t| t > 0.0));
        run(&mut game, WARM_UP);
        game.solo.as_mut().unwrap().away(1e9);
        let hill = game.hill().unwrap().now.clone();
        game.put([hill.x, hill.y, hill.z]);
        run(&mut game, 5.0);
        assert!((3..=5).contains(&game.standing().0), "{:?}", game.standing());
        assert_eq!(game.hill().unwrap().by, Some(Who::Me));
        assert!(Game::offline("causeway", against(Mode::Hill, 5, 0), 3).unwrap().teams());
    }

    #[test]
    fn a_film_has_the_hill_of_its_moment() {
        let mut game = Game::offline("causeway", against(Mode::Hill, 2, 2), 3).unwrap();
        run(&mut game, WARM_UP);
        game.solo.as_mut().unwrap().away(1e9);
        let hill = game.hill().unwrap().now.clone();
        run(&mut game, 1.0);
        game.put([hill.x, hill.y, hill.z]);
        run(&mut game, 2.0);
        game.fell_here(Who::Me, Who::Bot(0), false, game.bots()[0].brain.pos);
        run(&mut game, 1.0);
        // It is ours then, and nobody's by the time the match is over.
        game.put([hill.x + 20.0, hill.y, hill.z]);
        run(&mut game, 1.0);
        assert!(game.hill_seen().is_some_and(|h| h.by.is_none()));
        game.over(Who::Me);
        assert!(game.hill_seen().is_none());
        let mut seen = Vec::new();
        for _ in 0..3000 {
            run(&mut game, 0.01);
            seen.extend(game.hill_seen().map(|h| (h.now.id.clone(), h.by)));
        }
        assert!(seen.iter().all(|s| s.0 == hill.id) && seen.iter().any(|s| s.1 == Some(Who::Me)), "{}", seen.len());
        assert!(game.hill_seen().is_none());
    }

    #[test]
    fn a_film_has_the_clock_of_its_moment() {
        let mut game = Game::offline("deepend", against(Mode::Ffa, 5, 2), 3).unwrap();
        game.spared = true;
        let killed = |game: &mut Game| {
            run(game, 0.01);
            let ms = game.seen_ms();
            let kills =
                game.news.drain(..).filter_map(|n| if let News::Kill { killer, .. } = n { Some(killer) } else { None });
            kills.map(|killer| (killer, ms)).collect::<Vec<_>>()
        };
        let mut live = Vec::new();
        while live.len() < 5 && game.match_ms() < 120_000.0 {
            live.extend(killed(&mut game));
        }
        assert_eq!(game.seen_ms(), game.match_ms());
        game.over(live.last().expect("somebody fell").0);
        let again: Vec<f64> = (0..3000).flat_map(|_| killed(&mut game)).map(|k| k.1).collect();
        assert!(
            !again.is_empty() && again.iter().all(|a| live.iter().any(|l| (l.1 - a).abs() < 60.0)),
            "{live:?} {again:?}"
        );
    }

    /// Whoever shot last is not always who did most for it.
    #[test]
    fn the_best_of_a_team_stand_for_it() {
        let mut game = Game::offline("nuketown", against(Mode::Tdm, 5, 2), 3).unwrap();
        run(&mut game, WARM_UP);
        let side = game.bots()[0].brain.team;
        let other = game.bots().iter().rposition(|b| b.brain.team == side).expect("they are two");
        game.solo.as_mut().unwrap().squad.bots[other].frags = 7;
        game.fell_here(Who::Bot(0), Who::Me, false, [0.0; 3]);
        run(&mut game, 0.1);
        game.over(Who::Bot(0));
        assert_eq!(game.portrayed()[0], Some(Who::Bot(other)));
    }

    /// In a match on a server that says nothing.
    fn waiting() -> (Game, std::net::TcpListener) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("ws://{}/ws", server.local_addr().unwrap());
        let mut line = Client::connect(&url, &[], None).unwrap();
        (line.status, line.me) = (Status::Online, Id::new(b"me"));
        let mut game = Game::online(line).unwrap();
        game.enter("causeway", None).unwrap();
        game.joined = true;
        (game, server)
    }

    /// Two that did the same are on the server's board in an order of its own.
    #[test]
    fn the_server_says_who_is_the_best_of_a_team() {
        let (mut game, _server) = waiting();
        game.line.as_mut().unwrap().mode = Mode::Tdm;
        for (id, name, team) in [("a", "Zelda", 1), ("b", "alice", 1), ("c", "Quill", 0)] {
            let one = serde_json::json!({ "id": id, "name": name, "team": team, "seat": 1 });
            let line = game.line.as_mut().unwrap();
            line.profiles.insert(Id::new(id.as_bytes()).unwrap(), serde_json::from_value(one).unwrap());
        }
        let id = |id: &str| Id::new(id.as_bytes()).unwrap();
        game.hear(Event::Vote {
            maps: Vec::new(),
            ends_at: 0.0,
            winner: None,
            winner_team: Some(1),
            order: ["c", "b", "a"].map(id).to_vec(),
            by: Vec::new(),
            play: None,
            cards: Vec::new(),
        });
        let vote = game.vote.as_ref().unwrap();
        assert_eq!((vote.winner, vote.side), (Some(Who::Peer(id("b"))), Some(1)));
    }

    #[test]
    fn bots_keep_us_company_until_somebody_comes() {
        let (mut game, _server) = waiting();
        assert!(game.waiting() && !game.practising());
        game.practise();
        assert_eq!((game.bots().len(), game.practising(), game.frag_limit()), (COMPANY, true, 0));
        run(&mut game, WARM_UP + SAFE);
        game.we_fall(Who::Bot(0));
        assert!(game.deaths == 1 && game.death.is_some() && game.vote.is_none());
        run(&mut game, DEAD + 0.1);
        assert!(game.alive() && game.practising());
        let line = game.line.as_mut().unwrap();
        let other = serde_json::json!({ "id": "other", "name": "Quill", "team": null, "seat": 1 });
        line.profiles.insert(Id::new(b"other").unwrap(), serde_json::from_value(other).unwrap());
        run(&mut game, 0.02);
        assert!(!game.waiting() && !game.practising() && game.bots().is_empty());
        assert_eq!((game.deaths, game.frags), (0, 0), "nothing of it counts");
        game.practise();
        assert!(!game.practising(), "not with somebody there");
    }

    #[test]
    fn whoever_gets_somebody_has_a_card() {
        let (mut game, _server) = waiting();
        let other = Who::Peer(Id::new(b"other").unwrap());
        for (victim, headshot, card) in [
            ("third", false, serde_json::json!({ "level": 42, "style": "card.ember", "stats": [] })),
            ("me", true, serde_json::Value::Null),
        ] {
            let at = serde_json::json!({ "x": 0.0, "y": 0.0, "z": 0.0 });
            let said = serde_json::json!({
                "killerId": "other", "killerName": "Quill", "victimId": victim, "victimName": "Juniper",
                "headshot": headshot, "victimPos": at, "respawnPos": at, "killerCard": card,
            });
            game.hear(Event::Kill(serde_json::from_value(said).unwrap()));
        }
        let card = game.card(other).expect("it came with the first");
        assert_eq!((card.level, card.style.as_str()), (42, "card.ember"));
        assert_eq!((game.tally(other), game.tally(Who::Me)), ([2, 0, 1], [0, 1, 0]));
        game.fresh();
        assert!(game.card(other).is_none() && game.tally(other) == [0; 3]);
    }

    #[test]
    fn they_fall_apart_as_the_server_says() {
        let (mut game, _server) = waiting();
        let other = Who::Peer(Id::new(b"other").unwrap());
        let mut kill = |killer: &str, finisher: Option<&str>| {
            let at = serde_json::json!({ "x": 0.0, "y": 0.0, "z": 0.0 });
            let said = serde_json::json!({
                "killerId": killer, "killerName": "Quill", "victimId": "third", "victimName": "Juniper",
                "headshot": false, "victimPos": at, "respawnPos": at, "finisher": finisher,
            });
            game.hear(Event::Kill(serde_json::from_value(said).unwrap()));
            [game.finisher(other), game.finisher(Who::Me)]
        };
        assert_eq!(kill("other", None), [None; 2], "what they wear has to do");
        assert_eq!(kill("other", Some("shatter")), [Some(Finisher::Shatter), None]);
        assert_eq!(kill("me", Some("nova")), [Some(Finisher::Shatter), None], "ours we know ourselves");
        assert_eq!(kill("other", Some("newer than this")), [Some(Finisher::Pulse), None]);
        game.fresh();
        assert_eq!(game.finisher(other), None);
    }

    #[test]
    fn one_comes_back_looking_ahead() {
        let mut game = Game::offline("causeway", against(Mode::Ffa, 2, 0), 5).unwrap();
        run(&mut game, WARM_UP);
        game.look(300.0, 1.0);
        game.we_fall(Who::Bot(0));
        let death = game.death.expect("we died");
        assert!((death.yaw - 300.0).abs() < 4.0 && death.pitch > 0.9, "the body lies as it stood");
        assert!(game.me.yaw.abs() <= std::f64::consts::PI && game.me.pitch == 0.0);
        assert!(game.world.map.head.spawns.contains(&game.me.pos));
    }

    #[test]
    fn a_map_that_is_not_there_changes_nothing() {
        let mut game = Game::offline("causeway", against(Mode::Ffa, 1, 0), 5).unwrap();
        let at = game.me.pos;
        assert!(game.enter("atlantis", None).is_err());
        assert_eq!((game.world.map.head.id.as_str(), game.me.pos), ("causeway", at));
        game.follow("atlantis", None);
        assert!(game.ended.is_some() && !game.joined);
    }
}
