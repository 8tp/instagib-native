//! Blackjack in its window. What can be done with a hand is what the table says it can.

use aim_ui::prelude::*;
use ig_shell::kit::{Tone, slab};

use super::Diner;
use super::plan::{self, Had};
use crate::book::tables;
use crate::frame::{self, Frame, Go, Part};
use crate::hall::{Cabinet, Hall};
use crate::wire::{Choice, Game, No, Round};

const GAME: Game = Game::Blackjack;

pub struct Window {
    scene: Diner,
    had: Had,
    /// Cards are on their way.
    busy: bool,
    /// What can be done. Nothing: there is no round.
    can: Vec<String>,
}

impl Window {
    pub fn new() -> Window {
        Window { scene: Diner::new(), had: Had::default(), busy: false, can: Vec::new() }
    }

    fn can(&self, what: &str) -> bool {
        self.can.iter().any(|c| c == what)
    }

    fn make(&mut self, hall: &mut Hall, what: &str) {
        if self.busy || !self.can(what) || !hall.make(what.to_owned()) {
            return;
        }
        self.busy = true;
        hall.press();
        if what == "stand" {
            hall.cue("stand");
        }
    }
}

impl Cabinet for Window {
    fn round(&mut self, hall: &mut Hall, round: &Round, got: i64) {
        self.busy = true;
        self.can.clone_from(&round.can);
        hall.keep_bet(GAME, round.bet);
        plan::play(&mut self.scene, &mut self.had, round, got);
    }

    fn back(&mut self, hall: &mut Hall, round: &Round) {
        self.busy = false;
        self.can.clone_from(&round.can);
        hall.keep_bet(GAME, round.bet);
        plan::lay(&mut self.scene, &mut self.had, round);
    }

    fn no(&mut self, _hall: &mut Hall, _no: &No) {
        self.busy = false;
    }

    fn step(&mut self, hall: &mut Hall, dt: f32) {
        let over = hall.run(&mut self.scene, dt);
        if over || std::mem::take(&mut self.scene.ready) {
            self.busy = false;
        }
    }

    fn view(&mut self, ui: &mut Ui, hall: &mut Hall) {
        let bets = tables().bets(GAME, Choice::default());
        let bet = hall.bet_of(GAME, bets);
        let (on, busy) = (!self.can.is_empty(), self.busy);
        let why = hall.why(bet).filter(|_| !on && !busy);
        let mut pressed = None;
        let frame = Frame { back: "diner-back", why: why.as_deref(), calm: false };
        frame::show(ui, hall, &self.scene, frame, |ui, hall, part| match part {
            Part::Over | Part::Pick => {}
            Part::Desk => {
                if let Some(bet) = frame::counter(ui, hall, "Bet", bet, bets, on || busy, true) {
                    hall.keep_bet(GAME, bet);
                }
                if on {
                    row().gap(8.0).pads(0.0, 26.0, 0.0, 0.0).rigid().key("more").show(ui, |ui| {
                        for (what, words) in [("double", "Double"), ("split", "Split")] {
                            let s = slab(words).key(what).small().pad(12.0).center().min_height(42.0);
                            if s.off(busy || !self.can(what)).show(ui).clicked {
                                pressed = Some(what);
                            }
                        }
                    });
                }
            }
            Part::Go if on => {
                row().gap(8.0).rigid().show(ui, |ui| {
                    let two = Go { words: "Hit", tone: Tone::Yellow, wide: 126.0, off: false, down: hall.down() };
                    if frame::go(ui, two) {
                        pressed = Some("hit");
                    }
                    let two = Go { words: "Stand", tone: Tone::Paper, wide: 126.0, off: false, down: false };
                    if frame::go(ui, two) {
                        pressed = Some("stand");
                    }
                });
            }
            Part::Go => {
                let down = hall.down();
                let off = (busy && !down) || why.is_some();
                if frame::go(ui, Go { words: "Deal", tone: Tone::Yellow, wide: 214.0, off, down }) {
                    pressed = Some("deal");
                }
            }
        });
        match pressed {
            Some("deal") => self.go(hall),
            Some(what) => self.make(hall, what),
            None => {}
        }
    }

    fn go(&mut self, hall: &mut Hall) {
        if !self.can.is_empty() {
            self.make(hall, "hit");
        } else if !self.busy && hall.bet(GAME, Choice::default()) {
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
        self.scene.shows(round);
        assert_eq!(self.can, round.can);
    }
}
