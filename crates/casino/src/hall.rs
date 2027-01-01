//! What every machine's window shares: the table it plays at, the coins as they are to be seen, what
//! is heard, and the page that may lie over it.

use std::collections::HashMap;
use std::mem::take;

use crate::book::tables;
use crate::past::Past;
use crate::scene::{Cue, Level, Scene};
use crate::table::Table;
use crate::till::Till;
use crate::wire::{Choice, Game, No, Risk, Round};
use aim_ui::prelude::*;

/// The big button stays down for a moment, however fast the answer is.
const DOWN: f64 = 0.13;
/// A running count goes to the purse no more often than this.
const EVERY: f64 = 0.05;
/// What the "i" page says to somebody who has not bet yet.
const USUAL: i64 = 25;

/// The page over the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Info {
    Pays,
    Past,
}

/// What was chosen last at the machines that have more than a bet, for as long as the program runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Last {
    pub risk: Risk,
    pub rows: u32,
    pub mines: u32,
}

pub struct Hall {
    pub table: Table,
    pub till: Till,
    pub cues: Vec<Cue>,
    /// The bet somebody left a machine with, for as long as the program runs.
    bets: HashMap<Game, i64>,
    pub last: Last,
    /// Seconds since the program began.
    pub now: f64,
    /// Since somebody sat down here.
    pub came: f32,
    down_until: f64,
    pub level: Level,
    pub info: Option<Info>,
    pub past: Past,
    /// Somebody wants to get up.
    pub leave: bool,
    /// What is to be seen and what the server says do not go together: sit down anew.
    pub lost: bool,
    /// What the purse shows, and when that was last looked at.
    seen: (Option<i64>, f64),
}

impl Default for Hall {
    fn default() -> Hall {
        Hall {
            table: Table::default(),
            till: Till::default(),
            cues: Vec::new(),
            bets: HashMap::new(),
            last: Last { risk: Risk::Middle, rows: 12, mines: 3 },
            now: 0.0,
            came: 0.0,
            down_until: 0.0,
            level: Level::Full,
            info: None,
            past: Past::default(),
            leave: false,
            lost: false,
            seen: (None, 0.0),
        }
    }
}

impl Hall {
    pub fn cue(&mut self, name: &'static str) {
        self.cues.push(Cue { name, detail: None });
    }

    pub fn cue_at(&mut self, name: &'static str, detail: f32) {
        self.cues.push(Cue { name, detail: Some(detail) });
    }

    // --- the bet

    /// The one that is set: what somebody left here, or the third there is. A choice can have smaller
    /// bets than the one before.
    pub fn bet_of(&self, game: Game, all: &[i64]) -> i64 {
        let usual = all.get(2).or(all.last()).copied().unwrap_or(0);
        let bet = self.bets.get(&game).copied().unwrap_or(usual);
        if all.contains(&bet) { bet } else { all.last().copied().unwrap_or(0) }
    }

    pub fn keep_bet(&mut self, game: Game, bet: i64) {
        self.bets.insert(game, bet);
    }

    /// The program is printed for this one.
    pub fn bet_on_page(&self, game: Game) -> i64 {
        self.bets.get(&game).copied().unwrap_or(USUAL)
    }

    /// Why this bet is not possible now.
    pub fn why(&self, bet: i64) -> Option<String> {
        self.till.why(&self.table, bet)
    }

    pub fn bet(&mut self, game: Game, how: Choice) -> bool {
        let bet = self.bet_of(game, tables().bets(game, how));
        if bet == 0 || self.why(bet).is_some() || !self.table.bet(bet, how, self.now) {
            return false;
        }
        self.seen.1 = 0.0;
        self.cue("bet");
        true
    }

    pub fn make(&mut self, what: String) -> bool {
        self.table.make(what, self.now)
    }

    // --- the big button

    pub fn press(&mut self) {
        self.cue("press");
        self.down_until = self.now + DOWN;
    }

    pub fn down(&self) -> bool {
        self.now < self.down_until
    }

    // --- the coins

    /// As they are to be seen now.
    pub fn purse(&self) -> Option<i64> {
        self.seen.0
    }

    /// Once a frame: a running count is not shown anew with every picture.
    pub fn look(&mut self) {
        if self.now - self.seen.1 >= EVERY {
            self.seen = (self.till.purse(&self.table), self.now);
        }
    }

    pub fn settle(&mut self) {
        self.till.settle();
        self.seen.1 = 0.0;
    }

    /// Steps a machine's moving part and takes what came of it. True: its round is over there, too.
    pub fn run(&mut self, scene: &mut impl Scene, dt: f32) -> bool {
        scene.step(dt, self.level);
        let base = scene.base();
        self.cues.append(&mut base.cues);
        self.till.pay(take(&mut base.paid));
        let done = take(&mut base.done);
        if done {
            self.settle();
        }
        done
    }
}

/// One machine's window: what it does with the answers, what it shows and what can be pressed there.
pub trait Cabinet {
    /// A bet or a move was played. `got`: the whole coins it brought.
    fn round(&mut self, hall: &mut Hall, round: &Round, got: i64);
    /// One that is open already: after a lost line, or from another window.
    fn back(&mut self, _hall: &mut Hall, _round: &Round) {}
    fn no(&mut self, hall: &mut Hall, no: &No);
    fn pot(&mut self, _coins: i64) {}
    fn step(&mut self, hall: &mut Hall, dt: f32);
    fn view(&mut self, ui: &mut Ui, hall: &mut Hall);
    /// The big button, or Space.
    fn go(&mut self, hall: &mut Hall);
    /// Any other key that means something here.
    fn key(&mut self, _ui: &mut Ui, _hall: &mut Hall) {}
    /// Nothing moves any more that matters: it is somebody's turn.
    #[cfg(test)]
    fn rests(&self) -> bool;
    /// Fails unless what is to be seen here is what the server said.
    #[cfg(test)]
    fn shows(&self, round: &Round);
}
