//! Drop in its window. The next head can go while the ones before still fall: each is a bet of its own,
//! and pays when it lands.

use aim_ui::prelude::*;
use ig_shell::kit::Tone;

use super::Drop;
use crate::book::tables;
use crate::frame::{self, Frame, Go, Part};
use crate::hall::{Cabinet, Hall};
use crate::wire::{Asked, Choice, Game, No, Risk, Round};

const GAME: Game = Game::Drop;
/// In the air.
const MOST: usize = 12;
const RISKS: [(Risk, &str); 3] = [(Risk::Low, "Low"), (Risk::Middle, "Mid"), (Risk::High, "High")];
const ROWS: [(u32, &str); 3] = [(8, "8"), (12, "12"), (16, "16")];

pub struct Window {
    scene: Drop,
    shown: Option<(Risk, u32)>,
    /// Bet, and not down yet.
    up: usize,
}

fn choice(hall: &Hall) -> Choice {
    Choice { risk: Some(hall.last.risk), rows: Some(hall.last.rows), mines: None }
}

impl Window {
    pub fn new() -> Window {
        Window { scene: Drop::new(), shown: None, up: 0 }
    }

    /// The pickups there are for what is chosen.
    fn set(&mut self, hall: &Hall) {
        let want = (hall.last.risk, hall.last.rows);
        if self.shown != Some(want) {
            self.shown = Some(want);
            self.scene.set(tables().pockets(want.0, want.1));
        }
    }
}

impl Cabinet for Window {
    fn round(&mut self, hall: &mut Hall, round: &Round, got: i64) {
        self.set(hall);
        let way = round.view.path.as_deref().unwrap_or_default();
        self.scene.drop(way.chars().map(|c| c == 'r').collect(), got);
    }

    fn no(&mut self, _hall: &mut Hall, no: &No) {
        if no.what == Asked::Bet {
            self.up = self.up.saturating_sub(1);
        }
    }

    fn step(&mut self, hall: &mut Hall, dt: f32) {
        self.set(hall);
        hall.run(&mut self.scene, dt);
        self.up = self.up.saturating_sub(std::mem::take(&mut self.scene.landed));
    }

    fn view(&mut self, ui: &mut Ui, hall: &mut Hall) {
        let bets = tables().bets(GAME, choice(hall));
        let bet = hall.bet_of(GAME, bets);
        let why = hall.why(bet);
        let (flies, mut pressed) = (self.up > 0, false);
        let frame = Frame { back: "drop", why: why.as_deref(), calm: false };
        frame::show(ui, hall, &self.scene, frame, |ui, hall, part| match part {
            Part::Over | Part::Pick => {}
            Part::Desk => {
                if let Some(bet) = frame::counter(ui, hall, "Bet", bet, bets, false, true) {
                    hall.keep_bet(GAME, bet);
                }
                if let Some(risk) = frame::few(ui, hall, "Risk", hall.last.risk, &RISKS, flies) {
                    hall.last.risk = risk;
                }
                if let Some(rows) = frame::few(ui, hall, "Rows", hall.last.rows, &ROWS, flies) {
                    hall.last.rows = rows;
                }
            }
            Part::Go => {
                let go = Go { words: "Drop", tone: Tone::Yellow, wide: 214.0, off: why.is_some(), down: hall.down() };
                pressed = frame::go(ui, go);
            }
        });
        if pressed {
            self.go(hall);
        }
    }

    fn go(&mut self, hall: &mut Hall) {
        if self.up < MOST && hall.bet(GAME, choice(hall)) {
            self.up += 1;
            hall.press();
        }
    }

    #[cfg(test)]
    fn rests(&self) -> bool {
        self.up == 0
    }

    #[cfg(test)]
    fn shows(&self, round: &Round) {
        self.scene.shows(round);
    }
}
