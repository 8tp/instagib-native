//! `src/game/training/index.ts`: the range as the game has it. It runs a drill, the first minute or free
//! practice, keeps the bests, and tells what is to be seen and heard. This is the one surface the match
//! needs, and all of it is plain data. In every tick:
//!
//! 1. [`Range::hands`], before the player's own step. It may turn the view by a hair (the tape's grid).
//! 2. the player's step, held still while [`Range::frozen`], and the gun's wait goes down.
//! 3. [`Range::tick`].
//! 4. a shot, if the trigger was pulled, [`Range::may_fire`], and the gun is ready or [`Range::free_fire`]:
//!    [`Range::shot`].
//!
//! After any of them [`Range::news`] has what happened. The range moves the player and readies the gun by
//! itself: both are handed to it.

mod act;
mod end;
pub mod seen;
mod shown;

use std::hash::{BuildHasher, Hasher, RandomState};
use std::rc::Rc;

use aim_ui::widgets::Bind;
use ig_sim::constants::{RAIL_COOLDOWN, TICK_DT};
use ig_sim::{Input, Player, Vec3};

use crate::bests::Store;
use crate::first::FirstMinute;
use crate::keys::Keys;
use crate::places::Places;
use crate::robots::{Me, put};
use crate::runs::Runs;
use crate::session::{Actor, Free, Phase, Session, Shot, Who};
use crate::shots::Aim;
use crate::tables::{Drill, Mark, Moves, SignId, tables};
use crate::tape::Tape;
use crate::weekly::Weekly;

pub use act::Hit;
pub use end::{Outcome, Split};

const TICK_HZ: u32 = (1.0 / TICK_DT) as u32;
/// Milliseconds. A try with a longer break in it cannot count …
const PAUSE: f64 = 2000.0;
/// … nor one that stood at the start of the course for so many ticks.
const DAWDLE: u32 = 60 * TICK_HZ;
/// Seconds after the end in which a click does nothing.
const HOLD_FIRE: f64 = 0.6;
/// What the signs of free practice go through, one with every shot.
const COUNTS: [usize; 6] = [0, 1, 2, 3, 5, 8];
const MOVES: [Moves; 4] = [Moves::Strafe, Moves::Air, Moves::Mix, Moves::Still];

/// What one comes in for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Hub,
    /// The first minute, for somebody who has never played.
    First,
    /// This week's challenge.
    Weekly,
    /// Straight into one of the drills.
    Drill(Drill),
}

/// What the match has to do for the range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// The player stands somewhere else: the picture is to jump there, not to slide.
    Moved,
    /// A robot shot. `from` is its eye; the beam leaves from its gun, where that is known.
    Beam { who: Who, from: Vec3, to: Vec3 },
    /// That was us: the red edge, and the sound of it. `dead`: we are out for a moment, else it is only
    /// told.
    Hurt { dead: bool },
    /// A robot shows up in the open.
    Arrive(Vec3),
    /// A sound of the page or a sting, by its name in the bank.
    Sound(&'static str),
    /// Straight into a match, as Play on the first page.
    Play,
    /// They want to turn this fast from now on.
    Sensitivity(f64),
}

/// Somebody is out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kill {
    pub who: Who,
    pub feet: Vec3,
    pub head: bool,
}

/// What is left to do for the pages, which reach the server and the small files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Errands {
    pub save: bool,
    pub sign_up: bool,
}

#[derive(Debug)]
pub struct Range {
    places: Rc<Places>,
    pub(crate) store: Store,
    pub(crate) run: Session,
    /// How many runs there have been, free practice too. A robot's number is its own only within one.
    runs: u32,
    pub(crate) free: Free,
    pub(crate) result: Option<Outcome>,
    pub(crate) list: bool,
    /// With a controller: the line of the list it is on.
    pub(crate) line: Option<usize>,
    pub(crate) first: Option<FirstMinute>,
    /// Seconds since the drill ended.
    since: f64,
    /// The run is a try at it …
    pub(crate) week: Option<Weekly>,
    /// … that is still going …
    tape: Option<Tape>,
    /// … and our best this week before it.
    pub(crate) best: Option<f64>,
    /// This week's challenge, when that is what we came for.
    pub(crate) weekly: Option<Runs>,
    /// Milliseconds since 1970, as of the last frame.
    pub(crate) clock: f64,
    last_tick: f64,
    last_x: f64,
    /// Seconds, for the arrows and rings.
    time: f64,
    /// To be done as soon as the player is at hand.
    place: Option<(Vec3, Option<f64>)>,
    ready: bool,
    news: Vec<News>,
    pub(crate) errands: Errands,
    keys: Keys,
    /// How fast they turn, as the settings have it.
    pub sensitivity: f64,
    /// Every drill on this seed, for pictures and tests.
    pub seed: Option<u32>,
}

fn new_seed() -> u32 {
    RandomState::new().build_hasher().finish() as u32
}

impl Range {
    pub(crate) fn new(places: &Rc<Places>, store: Store, way: Way, weekly: Option<Runs>, clock: f64) -> Range {
        let mut range = Range {
            places: places.clone(),
            store,
            run: Session::new(places, None, new_seed(), 1, None),
            runs: 0,
            free: Free::default(),
            result: None,
            list: false,
            line: None,
            first: None,
            since: 0.0,
            week: None,
            tape: None,
            best: None,
            weekly,
            clock,
            last_tick: 0.0,
            last_x: tables().hub.at[0],
            time: 0.0,
            place: None,
            ready: false,
            news: Vec::new(),
            errands: Errands::default(),
            keys: Keys::default(),
            sensitivity: 1.0,
            seed: None,
        };
        range.stand(tables().hub);
        match way {
            Way::Hub => {}
            Way::First => range.begin(),
            Way::Weekly => range.start_weekly(),
            Way::Drill(drill) => range.start(drill),
        }
        range
    }

    pub fn news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    pub fn keys(&self) -> &Keys {
        &self.keys
    }

    pub fn set_keys(&mut self, keys: Keys) {
        self.keys = keys;
    }

    /// A best is kept of what goes on: every drill, and the weekly challenge. No help for a stick then.
    pub fn counts(&self) -> bool {
        self.drill().is_some()
    }

    fn sound(&mut self, name: &'static str) {
        self.news.push(News::Sound(name));
    }

    fn stand(&mut self, at: Mark) {
        self.place = Some((at.at, Some(at.yaw)));
    }

    /// Puts the player where the range wants them, if anywhere. Every tick and every shot does it too; before
    /// the mouse is heeded it keeps a view that was set at a key from being turned away again.
    pub fn settle(&mut self, you: &mut Player, gun: &mut f64) {
        if std::mem::take(&mut self.ready) {
            *gun = 0.0;
        }
        let Some((at, yaw)) = self.place.take() else { return };
        put(you, at);
        if let Some(yaw) = yaw {
            (you.yaw, you.pitch) = (yaw, 0.0);
        }
        self.news.push(News::Moved);
    }

    // --- starting and stopping

    fn begin_run(&mut self, run: Session) {
        self.end_first();
        (self.list, self.result) = (false, None);
        self.run = run;
        self.runs += 1;
    }

    pub fn start(&mut self, drill: Drill) {
        self.start_run(drill, false, None);
    }

    /// `stay`: from where we are, and not from the mark.
    fn start_run(&mut self, drill: Drill, stay: bool, week: Option<Weekly>) {
        let (seed, level, rule) = match &week {
            Some(w) => (w.seed, w.turn.level, w.rule()),
            None => (self.seed.unwrap_or_else(new_seed), self.store.level, None),
        };
        self.begin_run(Session::new(&self.places, Some(drill), seed, level, rule));
        self.tape = week.map(|_| Tape::default());
        (self.week, self.last_tick, self.ready) = (week, 0.0, true);
        if !stay {
            self.stand(self.run.mark());
        }
    }

    pub(crate) fn start_weekly(&mut self) {
        let Some(weekly) = &mut self.weekly else { return };
        let week = weekly.now(self.clock);
        let best = weekly.best(&week);
        weekly.started(self.clock);
        self.start_run(week.drill(), false, Some(week));
        self.best = best;
    }

    /// Back to free practice, where we are.
    fn stop(&mut self) {
        let mut run = Session::new(&self.places, None, new_seed(), 1, None);
        run.free = self.free;
        self.begin_run(run);
        (self.week, self.tape) = (None, None);
    }

    pub fn to_hub(&mut self) {
        self.stop();
        self.stand(tables().hub);
    }

    /// The first minute.
    pub fn begin(&mut self) {
        self.stop();
        self.first = Some(FirstMinute::new(&self.places));
        self.stand(tables().first.start);
    }

    fn end_first(&mut self) {
        if self.first.take().is_some() {
            self.store.first = true;
            self.errands.save = true;
        }
    }

    fn play(&mut self) {
        self.end_first();
        self.news.push(News::Play);
    }

    /// The same again. In free practice: back to the hub.
    pub fn restart(&mut self) {
        match self.drill() {
            _ if self.first.is_some() => self.begin(),
            _ if self.week.is_some() => self.start_weekly(),
            Some(drill) => self.start(drill),
            None => self.to_hub(),
        }
    }

    // --- what one chooses

    /// A key or a button of the mouse, when it goes down. True: it was for the range, and the match does
    /// not get it.
    pub fn press(&mut self, bind: Bind) -> bool {
        if Some(bind) == self.keys.restart {
            self.restart();
            return true;
        }
        if Some(bind) == self.keys.list {
            self.toggle_list();
            return true;
        }
        let Bind::Key(code) = bind else { return false };
        let name = code.to_string();
        if matches!(name.as_str(), "Enter" | "NumpadEnter") && self.offers() {
            self.take();
            return true;
        }
        let digit = name.strip_prefix("Digit").or_else(|| name.strip_prefix("Numpad"));
        digit.and_then(|d| d.parse().ok()).is_some_and(|n| self.digit(n))
    }

    pub fn toggle_list(&mut self) {
        (self.list, self.line) = (!self.list, None);
        self.sound("uiClick");
    }

    /// A digit chooses from the open list. True: it did.
    pub fn digit(&mut self, n: usize) -> bool {
        if !self.choosing() {
            return false;
        }
        self.sound("uiClick");
        match n.checked_sub(1).and_then(|i| Drill::ALL.get(i)) {
            Some(drill) => self.start(*drill),
            None => self.to_hub(),
        }
        true
    }

    /// The list is open, and it is one to choose from.
    pub fn choosing(&self) -> bool {
        self.list && self.week.is_none()
    }

    /// [`Range::take`] has something to take.
    pub fn offers(&self) -> bool {
        if let Some(weekly) = self.weekly.as_ref().filter(|_| self.week.is_some()) {
            return weekly.news().is_some_and(|n| n.is_guest());
        }
        let result = self.result.as_ref();
        self.first.is_some() || result.is_some_and(|r| r.drill == Drill::Warmup || r.tip.is_some())
    }

    /// A controller has no digits: up and down through the list, 0 takes the line it is on.
    pub fn step_list(&mut self, by: i32) {
        let n = Drill::ALL.len() as i32;
        let line = self.line.unwrap_or(0) as i32;
        if by == 0 {
            self.digit(line as usize + 1);
            return;
        }
        self.line = Some((line + by).rem_euclid(n) as usize);
        self.sound("uiClick");
    }

    /// What a board or a result offers with Enter: a match, another sensitivity, an account.
    pub fn take(&mut self) {
        if !self.offers() {
            return;
        }
        if self.week.is_some() {
            self.errands.sign_up = true;
            return;
        }
        let Some(result) = self.result.as_mut().filter(|_| self.first.is_none()) else { return self.play() };
        let Some(tip) = result.tip.filter(|_| result.drill != Drill::Warmup) else { return self.play() };
        let to = match self.store.undo.take_if(|_| result.tried) {
            Some(before) => before,
            None => {
                self.store.undo = Some(self.sensitivity);
                ig_sim::maths::round(self.sensitivity * (1.0 + tip) * 100.0) / 100.0
            }
        };
        result.tried = !result.tried;
        self.sensitivity = to;
        self.news.push(News::Sensitivity(to));
        self.store.flicks.clear();
        self.errands.save = true;
        self.sound("uiClick");
    }

    /// Changes free practice, as its four signs do.
    pub fn set_free(&mut self, free: Free) {
        let moves = free.moves != self.free.moves;
        self.free = free;
        match self.drill() {
            Some(_) => {}
            None if moves => self.stop(),
            None => self.run.free = free,
        }
    }

    // --- every tick

    /// We cannot move.
    pub fn frozen(&self) -> bool {
        self.run.frozen()
    }

    pub fn may_fire(&self) -> bool {
        // A shot is written down with its tick, and before the first there is none.
        if self.tape.as_ref().is_some_and(|tape| tape.ticks == 0) {
            return false;
        }
        if self.run.phase == Phase::Done { self.since > HOLD_FIRE } else { self.run.can_fire() }
    }

    /// The gun needs no time to load.
    pub fn free_fire(&self) -> bool {
        self.drill().is_none() && self.free.fast
    }

    /// Before the player's own step, with what the hands do in it. `now`: milliseconds of any clock that
    /// goes on while nothing is played.
    pub fn hands(&mut self, input: &mut Input, you: &mut Player, gun: &mut f64, now: f64) {
        self.settle(you, gun);
        let Some(tape) = &self.tape else { return };
        let paused = self.last_tick != 0.0 && now - self.last_tick > PAUSE;
        if paused || (self.run.phase == Phase::Ready && tape.ticks > DAWDLE) {
            self.start_weekly();
            self.settle(you, gun);
        }
        self.last_tick = now;
        if self.tape.as_ref().is_some_and(Tape::is_full) {
            self.tape = None;
            self.weekly.iter_mut().for_each(Runs::too_long);
        }
        let (Some(tape), Some(weekly)) = (&mut self.tape, &mut self.weekly) else { return };
        tape.hands(&self.run, input, you);
        if tape.ticks == TICK_HZ {
            weekly.begun();
        }
    }

    /// After it. `gun`: seconds until it is loaded.
    pub fn tick(&mut self, dt: f64, you: &mut Player, gun: &mut f64) {
        self.settle(you, gun);
        let me = Me::of(you, *gun);
        if self.first.is_some() {
            self.step_first(dt, &me);
        } else {
            self.step_run(dt, &me);
        }
        self.settle(you, gun);
    }

    /// Our shot, from the eye over `feet` along `aim`, as far as `reach` from where the rail begins: the
    /// first wall. `feet` is where we were drawn when the button went down. Says who is out, and whether
    /// they were hit in the head.
    pub fn shot(&mut self, you: &mut Player, gun: &mut f64, feet: Vec3, aim: Aim, reach: f64) -> Vec<Kill> {
        self.settle(you, gun);
        *gun = if self.free_fire() { 0.0 } else { RAIL_COOLDOWN };
        let out = self.shoot(you.pos, feet, aim, reach);
        self.settle(you, gun);
        out
    }

    /// Who is there: of the first minute, or of the run.
    pub(crate) fn actors(&self) -> impl Iterator<Item = Actor> + '_ {
        let robot = self.first.as_ref().and_then(|f| f.robot.as_ref()).map(|r| Actor {
            who: Who::Robot(r.id),
            name: &tables().bots[0],
            pos: r.body.pos,
            yaw: r.yaw,
            pitch: r.pitch,
            heads_only: false,
            ready: true,
        });
        robot.into_iter().chain(self.run.actors().filter(|_| self.first.is_none()))
    }

    fn sign(&mut self, id: SignId) {
        fn next<T: Copy + PartialEq>(all: &[T], now: T) -> T {
            all[all.iter().position(|x| *x == now).map_or(0, |i| (i + 1) % all.len())]
        }
        self.sound("uiClick");
        let free = self.free;
        match id {
            SignId::Robots => self.set_free(Free { robots: next(&COUNTS, free.robots), ..free }),
            SignId::Moves => self.set_free(Free { moves: next(&MOVES, free.moves), ..free }),
            SignId::Shoot => self.set_free(Free { shoot: !free.shoot, ..free }),
            SignId::Gun => self.set_free(Free { fast: !free.fast, ..free }),
            SignId::Range => self.stand(tables().range.mark),
            _ => {
                if let Some(drill) = id.drill() {
                    self.start(drill);
                }
            }
        }
    }
}

/// For a robot's number.
fn shot_of(hit: &Hit) -> Option<Shot> {
    match hit.what {
        act::What::Robot(who) => Some(Shot { who, head: hit.head }),
        _ => None,
    }
}
