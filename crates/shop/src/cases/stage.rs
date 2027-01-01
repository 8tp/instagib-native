//! The street with the robot and the case on it, and what happens there when a case is opened:
//! `CaseStage` of `src/screens/case/stage.ts`, flat. The robot is a picture that does not wear what
//! was won, so the thing stays beside it at the end, as an intro does in the web game.

use aim_ui::prelude::*;
use ig_items::Tier;
use ig_shell::kit;

use super::air::{Confetti, Puffs, Star};
use super::crates::{Came, Crate, LARGE};
use super::deck::{Card, big};
use super::eye::{self, AT, BIGGEST, BREATH, CLOSE, Eye, GATHER, LEAN, SHELF, SIDE, TURNS, V3, View, WAIT, add, times};
use super::hero::{Hero, OVER};
use super::plan::{self, Do, Got, Plan, stays};
use super::rack::Rack;
use super::ring::{Ring, place_in_ring};
use super::robot::{Pose, Robot, worn};
use super::sparks::Sparks;
use super::spring::{Dice, Spring, in_out, part};
use crate::known::color;

mod show;

/// Once it wears what was won: the web game's own last shot.
const DONE: eye::Shot = [0.5, 1.35, 21.3, 0.5, 1.16, 17.0, 33.0];
const GOLD: [Color; 3] = [Color::hex(0xFFF3D6), Color::hex(0xFFC71F), Color::WHITE];

/// How much the street gives way to the light.
fn darkness(tier: Tier) -> f32 {
    [0.12, 0.24, 0.45, 0.62, 0.9, 1.0, 1.0][tier as usize]
}

pub fn lip(tier: Tier) -> Color {
    color(&ig_items::all().tier(tier).color)
}

/// What the page has to do about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    Sound(&'static str, f32),
    /// The words may come.
    Words,
    /// All of it has been seen.
    Done,
}

struct Show {
    t: f32,
    next: usize,
    plan: Plan,
    deck: Vec<Card>,
    got: Vec<Got>,
    was: f32,
    card: i32,
}

pub struct Stage {
    kind: String,
    eye: Eye,
    dim: Spring,
    /// The world's clock: 1 is as it should be.
    rate: Spring,
    crates: Vec<Crate>,
    puffs: Puffs,
    paper: Confetti,
    star: Star,
    pub sparks: Sparks,
    ring: Option<Ring>,
    sight: Spring,
    hero: Option<Hero>,
    shelf: Option<Rack>,
    robot: Robot,
    show: Option<Show>,
    t: f32,
    /// When the case knocks again.
    knocks: f32,
    pub dice: Dice,
    /// The worn beam's colour.
    pub ink: Color,
    pub calm: bool,
    pub fine: bool,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage {
            kind: String::new(),
            eye: Eye::default(),
            dim: Spring::new(0.0, 2.4, 0.95),
            rate: Spring::new(1.0, 7.0, 0.98),
            crates: Vec::new(),
            puffs: Puffs::default(),
            paper: Confetti::default(),
            star: Star::default(),
            sparks: Sparks::default(),
            ring: None,
            sight: Spring::new(0.0, 3.0, 0.95),
            hero: None,
            shelf: None,
            robot: Robot::default(),
            show: None,
            t: 0.0,
            knocks: 1.6,
            dice: Dice::default(),
            ink: Color::hex(0x37A6FF),
            calm: false,
            fine: true,
        }
    }
}

impl Stage {
    pub fn view(&self) -> View {
        self.eye.view()
    }

    /// What was opened stands on the shelf.
    pub fn shelved(&self) -> bool {
        self.shelf.is_some()
    }

    /// Coins leave for the case from here.
    pub fn pay(&mut self, amount: u64, from: Vec2) {
        self.sparks.pay(amount, from, self.case_place(), &mut self.dice);
    }

    /// Something is being opened before our eyes.
    pub fn busy(&self) -> bool {
        self.show.is_some()
    }

    /// The case has come down.
    pub fn ready(&self) -> bool {
        !self.crates.iter().any(Crate::falling)
    }

    /// Where the case will be on the page once the camera is back on it.
    pub fn case_place(&self) -> Vec2 {
        View::of(WAIT, 0.0, self.view().window).on(add(AT, [0.0, 0.6, 0.0])).0
    }

    /// Under each place of the shelf.
    pub fn spots(&self) -> impl Iterator<Item = (Card, Vec2)> {
        let view = self.view();
        let all = self.shelf.iter().flat_map(|s| &s.all);
        all.map(move |s| (s.card, view.on([s.spot[0], 0.5, 19.0]).0))
    }

    /// A new one falls in beside the robot, which looks at it. `now`: it stands there.
    pub fn bring(&mut self, kind: &str, now: bool) {
        self.tidy();
        kind.clone_into(&mut self.kind);
        let one = Crate::new(kind, AT, LARGE, 0.0);
        self.crates.push(if now || self.calm { one } else { one.drop(3.4) });
        self.knocks = self.t + 1.6;
        self.eye.to(WAIT, 0.7);
        if self.calm {
            self.eye.end();
        }
        self.dim.to = 0.0;
        self.robot.to(Pose::Waits);
    }

    /// Waiting for the server: it knocks.
    pub fn knock(&mut self, say: &mut Vec<Said>) {
        for c in &mut self.crates {
            c.rattle(1.5, &mut self.dice);
        }
        say.push(Said::Sound("crateRattle", 0.0));
    }

    fn tidy(&mut self) {
        self.crates.iter_mut().for_each(Crate::clear);
        (self.show, self.hero, self.shelf, self.ring) = (None, None, None, None);
        self.robot.end();
        self.star.hide(true);
        self.sight.snap(0.0);
        self.rate.snap(1.0);
    }

    pub fn open(&mut self, got: Got, deck: Vec<Card>, fast: bool) {
        self.shelf = None;
        let plan = plan::one(&got, fast || !self.fine, &mut self.dice);
        self.play(plan, deck, vec![got]);
    }

    /// One shot for all of them and one ring with everything that is yours on it. When it stops, the
    /// rest is blown away, and what stays goes onto one shelf, one after another.
    pub fn open_all(&mut self, got: Vec<Got>, deck: Vec<Card>) {
        self.tidy();
        self.shelf = Some(Rack::of(&got));
        let plan = plan::all(got.len(), &mut self.dice);
        self.play(plan, deck, got);
    }

    fn play(&mut self, plan: Plan, deck: Vec<Card>, got: Vec<Got>) {
        self.show = Some(Show { t: 0.0, next: 0, plan, deck, got, was: 0.0, card: 0 });
    }

    /// Everything that is left of it, at once and without a sound.
    pub fn skip(&mut self, say: &mut Vec<Said>) {
        let Some(mut show) = self.show.take() else { return };
        let mut quiet = Vec::new();
        while let Some((_, what)) = show.plan.todo.get(show.next).copied() {
            show.next += 1;
            self.act(what, &mut show, &mut quiet, true);
        }
        show.t = show.plan.end;
        self.tween(&show);
        say.extend(quiet.into_iter().filter(|s| !matches!(s, Said::Sound(..))));
        for c in &mut self.crates {
            c.clear();
        }
        self.crates.clear();
        self.ring = None;
        self.star.hide(true);
        self.sight.snap(0.0);
        self.rate.snap(1.0);
        self.dim.end();
        self.eye.end();
        self.robot.end();
        self.sparks.clear();
        say.push(Said::Done);
    }

    fn sparks(&mut self, at: V3, n: usize, colors: &[Color], power: f32) {
        let at = self.view().on(at).0;
        self.sparks.emit(if self.fine { n } else { n / 3 }, at, power, colors, &mut self.dice);
    }

    fn act(&mut self, what: Do, show: &mut Show, say: &mut Vec<Said>, skipped: bool) {
        let whole = show.got.len() > 1 || self.shelf.is_some();
        let middle = add(AT, [0.0, if whole { 0.5 } else { 0.72 * 0.55 * LARGE }, 0.0]);
        let fast = show.plan.fast;
        match what {
            Do::Begin => {
                self.robot.to(Pose::Turned);
                if whole {
                    self.eye.to(TURNS, 0.9);
                } else if !fast {
                    self.crates.iter_mut().for_each(|c| c.rattle(1.6, &mut self.dice)); // It knows.
                    say.push(Said::Sound("crateRattle", 0.0));
                }
            }
            Do::Drop(i) => {
                let off = [[0.0, 0.0, 0.0], [0.66, 0.0, -0.5], [0.2, 0.0, 0.62]][i];
                self.crates.push(Crate::new(&self.kind, add(AT, off), 0.9, i as f32 * 0.4).drop(1.3));
            }
            Do::Shot => {
                self.robot.shoot(add(middle, times([0.93, -0.25, 0.27], 7.0)));
                for (i, c) in self.crates.iter_mut().enumerate() {
                    let dir = if whole { [0.6 - i as f32 * 0.3, 0.0, -0.5] } else { [0.93, 0.0, 0.36] };
                    c.burst(dir, &mut self.dice);
                }
                self.puffs.ring(AT, 14, 1.2, 1.2, &mut self.dice);
                self.eye.nudge(0.7);
                self.sparks(middle, 26, &GOLD, 1.3);
                say.push(Said::Sound("crateShot", 0.0));
                if whole {
                    self.dim.to = 0.5;
                } else {
                    (self.rate.hz, self.rate.to) = (9.0, 0.35);
                    self.eye.to(TURNS, if fast { 0.9 } else { 0.5 });
                    self.dim.to = 0.3;
                }
            }
            Do::Ring => {
                let n = show.got.len();
                let place = |i| if whole { place_in_ring(i, n) } else { 0 };
                let wins: Vec<(i32, Card)> = show.got.iter().enumerate().map(|(i, g)| (place(i), g.card)).collect();
                self.ring = Ring::new(show.deck.clone(), &wins, show.plan.spin.land);
            }
            Do::Aim => {
                self.rate.to = 1.0;
                self.robot.to(Pose::Aims);
                self.sight.to = 1.0;
            }
            Do::Lean => {
                self.eye.to(LEAN, if fast { 0.8 } else { 0.32 });
                self.dim.to = 0.85;
            }
            Do::Breath => {
                self.eye.to(BREATH, 0.3);
                self.dim.to = 1.0;
            }
            Do::Land => {
                say.push(Said::Sound("reelLand", 0.0));
                let p = show.plan.spin.at(show.plan.spin.stop);
                if let Some(ring) = &mut self.ring {
                    ring.blow(p, &mut self.dice);
                }
                self.sight.to = 0.0;
                self.eye.nudge(if whole { 0.8 } else { 0.9 });
                self.robot.knocked(2.6);
                if whole {
                    self.eye.to(GATHER, 0.8);
                    self.robot.to(Pose::Waits);
                    self.crates.iter_mut().for_each(Crate::clear);
                } else {
                    self.sparks(Ring::mark(0), 18, &[GOLD[0], GOLD[2]], 1.1);
                }
            }
            Do::Free => {
                if let Some(ring) = &mut self.ring {
                    ring.release(0);
                }
                self.hero = Some(Hero::new(show.got[0].card));
                self.robot.to(Pose::Waits);
            }
            Do::Clear => {
                self.ring = None;
                self.sight.snap(0.0);
                self.crates.iter_mut().for_each(Crate::clear);
            }
            Do::Glow => {
                let got = show.got[0];
                let (tier, rank) = (got.card.tier, got.card.tier as usize as f32);
                self.dim.to = darkness(tier);
                self.star.show_up(lip(tier), rank);
                say.push(Said::Sound("reveal", if got.anomalous { 7.0 } else { rank }));
                if rank >= 2.0 {
                    self.sparks(OVER, 8 + rank as usize * 7, &[lip(tier), Color::WHITE], 0.7 + rank * 0.16);
                }
                let (shot, hz) = if big(tier) { (BIGGEST, 0.3) } else { (CLOSE, 0.5) };
                self.eye.to(shot, hz);
            }
            Do::Words => say.push(Said::Words),
            Do::Paper if skipped => {}
            Do::Paper => {
                let n = if self.fine { 70 } else { 20 };
                let colors = [lip(show.got[0].card.tier), kit::YELLOW, kit::CREAM];
                self.paper.throw([-1.2, 0.3, 17.2], [1.6, 8.4, 0.3], n, &colors, &mut self.dice);
                self.paper.throw([3.6, 0.3, 17.2], [-1.6, 8.4, 0.3], n, &colors, &mut self.dice);
                self.eye.nudge(0.6);
            }
            Do::Hop => {
                self.star.hide(false);
                self.robot.to(if crate::DOLLS { Pose::Waits } else { Pose::Turned });
            }
            Do::Worn => {
                let slot = show.got[0].card.slot;
                if let Some(name) = worn(slot) {
                    say.push(Said::Sound(name, 0.0));
                }
                if !stays(slot) {
                    self.hero = None;
                }
            }
            Do::Settle => {
                self.eye.to(if stays(show.got[0].card.slot) { SIDE } else { DONE }, 0.45);
                self.dim.to = 0.1;
            }
            Do::Leave(i) => {
                let Some(stood) = self.shelf.as_mut().and_then(|s| s.all.get_mut(i)) else { return };
                stood.out = true;
                if let Some(ring) = &mut self.ring {
                    ring.release(stood.ring);
                }
            }
            Do::Stand(i) => {
                let Some(stood) = self.shelf.as_mut().and_then(|s| s.all.get_mut(i)) else { return };
                stood.stands = true;
                let (spot, tier) = (stood.spot, stood.card.tier);
                let rank = tier as usize;
                let name = if rank >= 2 { ("reveal", rank as f32) } else { ("pip", (i % 3) as f32) };
                say.push(Said::Sound(name.0, name.1));
                self.sparks(spot, 5 + rank * 4, &[lip(tier), GOLD[0]], 0.7);
            }
            Do::ToShelf => self.eye.to(SHELF, 0.9),
        }
    }

    /// Where the things are that move from one place to another at this moment.
    fn tween(&mut self, show: &Show) {
        let (t, plan) = (show.t, &show.plan);
        if let Some(h) = &mut self.hero {
            h.tween(t, plan);
        }
        if let Some(shelf) = &mut self.shelf {
            shelf.tween(t, plan.free);
        }
    }

    pub fn step(&mut self, dt: f32, window: Vec2, say: &mut Vec<Said>) {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt;
        let world = dt * self.rate.step(dt).max(0.02);
        if self.show.is_none() && self.t > self.knocks && !self.calm && self.ready() && !self.crates.is_empty() {
            self.knocks = self.t + 2.4 + self.dice.one() * 1.6;
            self.crates.iter_mut().for_each(|c| c.rattle(1.0, &mut self.dice));
            say.push(Said::Sound("crateRattle", 0.0));
        }
        if let Some(mut show) = self.show.take() {
            show.t += dt;
            while let Some((_, what)) = show.plan.todo.get(show.next).copied().filter(|(at, _)| *at <= show.t) {
                show.next += 1;
                self.act(what, &mut show, say, false);
            }
            self.turn(&mut show, dt, world, say);
            self.tween(&show);
            if show.t < show.plan.end {
                self.show = Some(show);
            } else {
                say.push(Said::Done);
            }
        }
        let (mut landed, alone) = (false, self.shelf.is_none());
        self.crates.retain_mut(|c| match c.step(world) {
            Came::Gone => false,
            came => {
                landed |= came == Came::Landed;
                true
            }
        });
        if landed {
            say.push(Said::Sound("crateDrop", 0.0));
            if alone {
                self.puffs.ring(AT, 16, 1.4, 1.1, &mut self.dice);
                self.robot.knocked(1.4);
                self.eye.nudge(0.25);
            }
        }
        let mut paid = false;
        self.sparks.step(dt, &mut self.dice, |i, last| {
            say.push(Said::Sound("coinOut", i as f32));
            paid = last;
        });
        if paid {
            self.knock(say);
        }
        self.eye.step(dt, window);
        self.dim.step(dt);
        self.sight.step(dt);
        self.star.step(dt);
        self.puffs.step(world);
        self.paper.step(dt);
        self.robot.step(dt, world);
    }

    /// The ring: where it stands is read from the spin, a tick for every card that passes.
    fn turn(&mut self, show: &mut Show, dt: f32, world: f32, say: &mut Vec<Said>) {
        let Some(ring) = &mut self.ring else { return };
        let t = (show.t - show.plan.from).max(0.0);
        if show.t >= show.plan.stop {
            return ring.after(dt, world);
        }
        let (spin, p) = (&show.plan.spin, show.plan.spin.at(t));
        let went = p - show.was;
        let focus = if self.shelf.is_some() { 0.0 } else { in_out(part(t, spin.slow, 0.7)) };
        ring.turn((t, dt), p, went, add(AT, [0.0, 0.45, 0.0]), focus);
        let card = p.round() as i32;
        if card != show.card {
            let speed = if dt > 0.0 { went.abs() / dt } else { 0.0 };
            say.push(Said::Sound("reelTick", 1.0 - (speed / 15.0).min(1.0).powf(0.55)));
        }
        (show.card, show.was) = (card, p);
    }
}
