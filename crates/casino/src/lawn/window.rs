//! The Minefield in its window: the bet buys a lawn, every piece of turf is a move, and the big button
//! takes what it is worth.

use aim_ui::prelude::*;
use ig_items::count;
use ig_shell::kit::{self, Tone};

use super::layout::{N, place};
use super::{Lawn, TILES};
use crate::book::tables;
use crate::frame::{self, Frame, Go, Part};
use crate::hall::{Cabinet, Hall};
use crate::rules::win_step;
use crate::scene::Scene;
use crate::wire::{Choice, Game, No, Round};

const GAME: Game = Game::Mines;
/// Whoever plays with keys starts in the middle.
const MIDDLE: usize = TILES / 2;

pub struct Window {
    scene: Lawn,
    /// The one that is open.
    round: Option<Round>,
    busy: bool,
    /// The bet and the mines the signs speak of.
    shown: Option<(i64, u32)>,
    counts: Vec<i64>,
    /// A new lawn, and the keyboard belongs on it.
    began: bool,
}

fn tile(i: usize) -> Id {
    Id::global("casino turf").child(i)
}

/// The focus stands on something and is to be seen.
fn by_keys(ui: &mut Ui) -> bool {
    ui.focused().is_some_and(|id| ui.peek(id).focus_visible)
}

/// Takes the press on every piece. Returns the one that is looked at, and the one that was pressed.
fn turf(ui: &mut Ui, open: &[usize]) -> (Option<usize>, Option<usize>) {
    let (mut at, mut pressed) = (None, None);
    // Tab comes in where the last one was lifted.
    let door = open.last().copied().unwrap_or(MIDDLE);
    for i in 0..TILES {
        let r = place(i);
        let el = block().at(r.x, r.y).size(r.w, r.h).quiet_focus().id(tile(i));
        let el = if open.contains(&i) { el.hoverable().focusable() } else { el.clickable() };
        let el = if i == door { el } else { el.passed_by() };
        let r = el.show(ui, |ui| {
            if ui.peek(tile(i)).focus_visible {
                ui.canvas(block().cover().inert(), |p, size| {
                    let edge = Border { width: 4.0, color: kit::CREAM };
                    p.shape(size.to_rect().inset(-8.0), Corners::round(20.0), Fill::None, Some(edge));
                });
            }
        });
        if r.hovered || (r.focused && at.is_none()) {
            at = Some(i);
        }
        if r.clicked {
            pressed = Some(i);
        }
    }
    (at, pressed)
}

impl Window {
    pub fn new() -> Window {
        let counts = (1..TILES as i64).collect();
        Window { scene: Lawn::new(), round: None, busy: false, shown: None, counts, began: false }
    }

    fn open(&self) -> &[usize] {
        self.round.as_ref().and_then(|r| r.view.open.as_deref()).unwrap_or(&[])
    }

    /// What can be taken now, in coins.
    fn worth(&self) -> i64 {
        let Some(r) = self.round.as_ref().filter(|r| r.may("take")) else { return 0 };
        r.bet * r.view.now.unwrap_or(0) / 100
    }

    fn begin(&mut self, hall: &mut Hall, r: &Round) {
        let mines = r.how.mines.unwrap_or(hall.last.mines);
        hall.keep_bet(GAME, r.bet);
        hall.last.mines = mines;
        self.shown = Some((r.bet, mines));
        self.round = Some(r.clone());
        self.scene.begin(r.bet, r.view.next.unwrap_or(0));
    }

    fn dig(&mut self, hall: &mut Hall, i: usize) {
        let may = self.round.as_ref().is_some_and(|r| r.may("open"));
        if may && !self.busy && !self.open().contains(&i) && hall.make(format!("open:{i}")) {
            self.busy = true;
        }
    }
}

impl Cabinet for Window {
    fn round(&mut self, hall: &mut Hall, r: &Round, got: i64) {
        let v = &r.view;
        let open = v.open.as_deref().unwrap_or(&[]);
        let (now, next) = (v.now.unwrap_or(0), v.next.unwrap_or(0));
        let dug = open.last().copied().filter(|_| open.len() > self.open().len());
        self.busy = r.done;
        if !r.done {
            match dug {
                Some(i) => {
                    self.scene.dig(i, now, next);
                    self.round = Some(r.clone());
                }
                None => self.begin(hall, r),
            }
            return;
        }
        self.round = None;
        self.scene.hover = None;
        let laid = v.laid.clone().unwrap_or_default();
        let over = match dug {
            Some(i) if now == 0 => {
                self.scene.bang(i, laid.into_iter().filter(|j| *j != i).collect());
                1.25
            }
            // The last one there was, or taken.
            _ => {
                let step = win_step(r.won, r.staked * 100) as u8;
                if let Some(i) = dug {
                    self.scene.dig(i, now, 0);
                    self.scene.base().later(0.6, move |l| l.take(got, laid, step));
                    1.4
                } else {
                    self.scene.base().later(0.0, move |l| l.take(got, laid, step));
                    0.8
                }
            }
        };
        self.scene.base().later(over, |l| l.base().done = true);
    }

    fn back(&mut self, hall: &mut Hall, r: &Round) {
        self.begin(hall, r);
        let v = &r.view;
        self.scene.lay(v.open.as_deref().unwrap_or(&[]), v.now.unwrap_or(0), v.next.unwrap_or(0));
        self.busy = false;
    }

    fn no(&mut self, _hall: &mut Hall, _no: &No) {
        (self.busy, self.began) = (false, false);
    }

    fn step(&mut self, hall: &mut Hall, dt: f32) {
        // Before the bet the signs already say what there is to win.
        let mines = hall.last.mines;
        let bet = hall.bet_of(GAME, tables().bets(GAME, Choice { mines: Some(mines), ..Choice::default() }));
        if self.shown != Some((bet, mines)) {
            self.shown = Some((bet, mines));
            if self.round.is_none() && !self.busy {
                self.scene.begin(bet, tables().mine_pays(mines, 1));
            }
        }
        if hall.run(&mut self.scene, dt) {
            self.busy = false;
        }
    }

    fn view(&mut self, ui: &mut Ui, hall: &mut Hall) {
        let mines = hall.last.mines;
        let bets = tables().bets(GAME, Choice { mines: Some(mines), ..Choice::default() });
        let bet = hall.bet_of(GAME, bets);
        let (on, busy, worth) = (self.round.is_some(), self.busy, self.worth());
        let why = hall.why(bet).filter(|_| !on && !busy);
        let words = match (on, worth) {
            (false, _) => "Play".to_owned(),
            (true, 0) => "Take".to_owned(),
            (true, worth) => format!("Take {}", count(worth as u64)),
        };
        let mut pressed = false;
        let (mut looked, mut dug) = (None, None);
        if on && std::mem::take(&mut self.began) {
            ui.focus(tile(MIDDLE));
        }
        let frame = Frame { back: "lawn", why: why.as_deref(), calm: false };
        frame::show(ui, hall, &self.scene, frame, |ui, hall, part| match part {
            Part::Pick if on => (looked, dug) = turf(ui, self.open()),
            Part::Over | Part::Pick => {}
            Part::Desk => {
                if let Some(bet) = frame::counter(ui, hall, "Bet", bet, bets, busy || on, true) {
                    hall.keep_bet(GAME, bet);
                }
                let many = frame::counter(ui, hall, "Mines", i64::from(mines), &self.counts, busy || on, false);
                if let Some(mines) = many {
                    hall.last.mines = mines as u32;
                }
            }
            Part::Go => {
                let down = hall.down();
                let off = (busy && !down && worth == 0) || why.is_some() || (on && worth == 0);
                pressed = frame::go(ui, Go { words: &words, tone: Tone::Yellow, wide: 214.0, off, down });
            }
        });
        self.scene.hover = looked;
        if let Some(i) = dug {
            self.dig(hall, i);
        }
        if pressed {
            self.began = !on && by_keys(ui);
            self.go(hall);
        }
    }

    fn go(&mut self, hall: &mut Hall) {
        let played = match &self.round {
            _ if self.busy => false,
            Some(r) => r.may("take") && hall.make("take".to_owned()),
            None => hall.bet(GAME, Choice { mines: Some(hall.last.mines), ..Choice::default() }),
        };
        if played {
            self.busy = true;
            hall.press();
        }
    }

    fn key(&mut self, ui: &mut Ui, _hall: &mut Hall) {
        let Some(i) = (0..TILES).find(|i| self.round.is_some() && ui.focused() == Some(tile(*i))) else { return };
        let (x, y) = (i % N, i / N);
        for (key, to) in [
            (NamedKey::ArrowLeft, (x > 0).then(|| i - 1)),
            (NamedKey::ArrowRight, (x + 1 < N).then(|| i + 1)),
            (NamedKey::ArrowUp, (y > 0).then(|| i - N)),
            (NamedKey::ArrowDown, (y + 1 < N).then(|| i + N)),
        ] {
            if ui.take_key(|k| k.is(key))
                && let Some(to) = to
            {
                ui.focus(tile(to));
            }
        }
    }

    #[cfg(test)]
    fn rests(&self) -> bool {
        !self.busy && self.scene.now().quiet()
    }

    #[cfg(test)]
    fn shows(&self, round: &Round) {
        self.scene.shows(&round.view);
        assert_eq!(self.round.is_some(), !round.done);
        let worth = if round.may("take") { round.bet * round.view.now.unwrap() / 100 } else { 0 };
        assert_eq!(self.worth(), worth);
    }
}
