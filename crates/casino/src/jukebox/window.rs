//! Video poker in its window: five cards, hold what you like, the others are drawn once.

use aim_ui::prelude::*;
use ig_shell::kit::{self, Tone};

use super::layout::{CARD, KEY, KEY_HIGH, card_x};
use super::{FIVE, Jukebox};
use crate::book::tables;
use crate::cards::SIZE;
use crate::frame::{self, Frame, Go, Part};
use crate::hall::{Cabinet, Hall};
use crate::rules::{poker, win_step};
use crate::scene::Scene;
use crate::wire::{Choice, Game, No, Round};

const GAME: Game = Game::Poker;

pub struct Window {
    scene: Jukebox,
    /// Cards are dealt, and the others may be drawn.
    open: bool,
    busy: bool,
}

/// Where a hand stands among the strips.
fn strip(hand: Option<&str>) -> Option<usize> {
    let hand = hand?;
    tables().hands.iter().position(|h| h.id == hand && h.pays > 0)
}

/// A card with the key under it.
fn place(i: usize) -> Rect {
    let top = CARD - SIZE.y / 2.0;
    rect(card_x(i) - SIZE.x / 2.0 - 4.0, top - 12.0, SIZE.x + 8.0, KEY + KEY_HIGH / 2.0 - top + 20.0)
}

/// Takes the press on every card.
fn picks(ui: &mut Ui, busy: bool) -> Option<usize> {
    let mut pressed = None;
    for i in 0..FIVE {
        let id = Id::global("casino card").child(i);
        let r = place(i);
        let el = block().at(r.x, r.y).size(r.w, r.h).quiet_focus().id(id);
        let el = if busy { el } else { el.clickable() };
        let r = el.show(ui, |ui| {
            if ui.peek(id).focus_visible {
                ui.canvas(block().cover().inert(), |p, size| {
                    let edge = Border { width: 4.0, color: kit::CREAM };
                    p.shape(size.to_rect().inset(-8.0), Corners::round(20.0), Fill::None, Some(edge));
                });
            }
        });
        if r.clicked {
            pressed = Some(i);
        }
    }
    pressed
}

impl Window {
    pub fn new() -> Window {
        Window { scene: Jukebox::new(), open: false, busy: false }
    }

    fn toggle(&mut self, i: usize) {
        if self.open && !self.busy {
            self.scene.toggle(i);
        }
    }
}

impl Cabinet for Window {
    fn round(&mut self, hall: &mut Hall, r: &Round, got: i64) {
        let cards = r.view.cards.as_deref().unwrap_or(&[]);
        let hand = strip(r.view.hand.as_deref());
        self.busy = true;
        self.open = r.may("draw");
        let scene = &mut self.scene;
        if !r.done {
            hall.keep_bet(GAME, r.bet);
            scene.deal(cards);
            return scene.base().later(0.85, move |j| {
                if let Some(hand) = hand {
                    j.mark(hand);
                }
                (j.live, j.ready) = (true, true);
            });
        }
        let lit = poker::made(cards, r.view.hand.as_deref().unwrap_or("nothing"));
        let step = win_step(r.won, r.staked * 100);
        let wait = scene.draw_new(cards, r.view.held.as_deref().unwrap_or(&[]));
        scene.base().later(wait, move |j| {
            let over = match hand {
                Some(hand) if step as u8 > 0 => {
                    j.win(hand, &lit, got, step as u8);
                    0.95
                }
                Some(hand) if got > 0 => {
                    j.back(hand, &lit, got);
                    0.4
                }
                _ => {
                    j.lose();
                    0.4
                }
            };
            j.base.later(over, |j| j.base.done = true);
        });
    }

    fn back(&mut self, hall: &mut Hall, r: &Round) {
        self.scene.lay(r.view.cards.as_deref().unwrap_or(&[]));
        if let Some(hand) = strip(r.view.hand.as_deref()) {
            self.scene.mark(hand);
        }
        hall.keep_bet(GAME, r.bet);
        (self.open, self.busy) = (r.may("draw"), false);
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
        let (on, busy) = (self.open, self.busy);
        let why = hall.why(bet).filter(|_| !on && !busy);
        let (mut pressed, mut picked) = (false, None);
        let frame = Frame { back: "jukebox", why: why.as_deref(), calm: false };
        frame::show(ui, hall, &self.scene, frame, |ui, hall, part| match part {
            Part::Pick if on => picked = picks(ui, busy),
            Part::Over | Part::Pick => {}
            Part::Desk => {
                if let Some(bet) = frame::counter(ui, hall, "Bet", bet, bets, busy || on, true) {
                    hall.keep_bet(GAME, bet);
                }
            }
            Part::Go => {
                let down = hall.down();
                let words = if on { "Draw" } else { "Deal" };
                let off = (busy && !down) || why.is_some();
                pressed = frame::go(ui, Go { words, tone: Tone::Yellow, wide: 214.0, off, down });
            }
        });
        if let Some(i) = picked {
            self.toggle(i);
        }
        if pressed {
            self.go(hall);
        }
    }

    fn go(&mut self, hall: &mut Hall) {
        if self.busy {
            return;
        }
        let played = if self.open {
            let held = self.scene.held().map(|i| i.to_string());
            hall.make(format!("draw:{}", held.collect::<String>()))
        } else {
            hall.bet(GAME, Choice::default())
        };
        if played {
            self.busy = true;
            hall.press();
        }
    }

    /// 1 to 5 hold a card.
    fn key(&mut self, ui: &mut Ui, _hall: &mut Hall) {
        for (i, key) in ["1", "2", "3", "4", "5"].into_iter().enumerate() {
            if ui.take_key(|k| k.letter(key) && !k.repeat) {
                self.toggle(i);
            }
        }
    }

    #[cfg(test)]
    fn rests(&self) -> bool {
        !self.busy
    }

    #[cfg(test)]
    fn shows(&self, round: &Round) {
        let (j, v) = (&self.scene, &round.view);
        assert_eq!(j.slots.iter().filter_map(|s| s.card).collect::<Vec<_>>(), v.cards.clone().unwrap());
        assert!(j.slots.iter().all(|s| s.flip == 1.0 && s.y.x > -0.2));
        assert_eq!(j.hit, strip(v.hand.as_deref()));
        assert_eq!((self.open, j.live), (!round.done, !round.done));
    }
}
