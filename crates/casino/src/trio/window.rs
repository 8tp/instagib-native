//! Popcorn and Overcharge in their window: a bet turns the reels. No show, nothing to pick.

use aim_ui::prelude::*;
use ig_shell::kit::Tone;

use super::{Roll, Trio};
use crate::book::tables;
use crate::frame::{self, Frame, Go, Part};
use crate::hall::{Cabinet, Hall};
use crate::wire::{Choice, Game, No, Round};

pub struct Window {
    game: Game,
    scene: Trio,
    busy: bool,
}

impl Window {
    pub fn new(game: Game) -> Window {
        Window { game, scene: Trio::new(game), busy: false }
    }
}

impl Cabinet for Window {
    fn round(&mut self, hall: &mut Hall, round: &Round, got: i64) {
        self.busy = true;
        hall.keep_bet(self.game, round.bet);
        self.scene.begin(Roll::of(self.game, round, got));
    }

    fn no(&mut self, _hall: &mut Hall, _no: &No) {
        self.busy = false;
    }

    fn pot(&mut self, coins: i64) {
        self.scene.set_pot(coins);
    }

    fn step(&mut self, hall: &mut Hall, dt: f32) {
        if hall.run(&mut self.scene, dt) {
            self.busy = false;
        }
    }

    fn view(&mut self, ui: &mut Ui, hall: &mut Hall) {
        let bets = tables().bets(self.game, Choice::default());
        let bet = hall.bet_of(self.game, bets);
        let why = hall.why(bet).filter(|_| !self.busy);
        let (game, busy, mut pressed) = (self.game, self.busy, false);
        let (back, words) = if game == Game::Overcharge { ("charge", "Zap it") } else { ("cart", "Pop it") };
        let frame = Frame { back, why: why.as_deref(), calm: false };
        frame::show(ui, hall, &self.scene, frame, |ui, hall, part| match part {
            Part::Over | Part::Pick => {}
            Part::Desk => {
                if let Some(bet) = frame::counter(ui, hall, "Bet", bet, bets, busy, true) {
                    hall.keep_bet(game, bet);
                }
            }
            Part::Go => {
                let down = hall.down();
                let off = (busy && !down) || why.is_some();
                pressed = frame::go(ui, Go { words, tone: Tone::Yellow, wide: 214.0, off, down });
            }
        });
        if pressed {
            self.go(hall);
        }
    }

    fn go(&mut self, hall: &mut Hall) {
        if !self.busy && hall.bet(self.game, Choice::default()) {
            self.busy = true;
            hall.press();
        }
    }

    #[cfg(test)]
    fn rests(&self) -> bool {
        !self.busy
    }

    #[cfg(test)]
    fn shows(&self, round: &Round) {
        crate::reel::tests::stand(&self.scene.reels, round);
        assert_eq!(self.scene.roll.jackpot, round.view.jackpot);
    }
}
