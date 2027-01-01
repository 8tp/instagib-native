//! The games hall: seven games for coins. Coins can't be bought for money anywhere; the server deals
//! and counts, and what is here shows it.

mod bits;
mod book;
mod cards;
mod corner;
mod diner;
mod drop;
mod fair;
mod fireworks;
mod frame;
mod hall;
mod jukebox;
#[cfg(test)]
#[path = "../examples/show/lab.rs"]
mod lab;
mod late;
mod lawn;
mod letters;
#[cfg(test)]
mod online;
mod past;
mod pen;
#[cfg(test)]
mod played;
mod program;
mod reel;
mod roll;
mod rules;
mod scene;
mod sounds;
mod spring;
mod table;
mod tally;
mod till;
mod trio;
mod when;
mod wire;
mod words;

#[cfg(test)]
extern crate self as ig_casino;

use aim_ui::prelude::*;
use ig_items::count;
use ig_shell::{Ask, Cx, Page, Pages};
use serde_json::{Value, json};

use self::corner::Corner;
use self::hall::{Cabinet, Hall, Info};
use self::scene::Level;
use self::sounds::{BACK, sits};
use self::table::Event;
use self::till::brought;
pub use self::wire::Game;
use self::wire::{By, No, Why};
use self::words::no_word;

/// What is promised is written down before the first bet can be made; without an answer it goes on
/// after so many seconds.
const NOTED: f64 = 1.5;
/// A hitch slows a motion down for a moment, it never makes it jump.
const LONGEST: f32 = 0.1;

/// The machine we sit at.
struct Sitting {
    game: Game,
    cabinet: Box<dyn Cabinet>,
    /// Since when we wait to hear what is promised.
    noting: Option<f64>,
}

#[derive(Default)]
pub struct Casino {
    corner: Corner,
    hall: Hall,
    at: Option<Sitting>,
    /// The machine the ears know of.
    audible: Option<Game>,
    /// Without a seat and a server: for pictures.
    pretends: bool,
}

fn cabinet(game: Game) -> Box<dyn Cabinet> {
    match game {
        Game::Double => Box::new(late::Window::new()),
        Game::Blackjack => Box::new(diner::Window::new()),
        Game::Mines => Box::new(lawn::Window::new()),
        Game::Drop => Box::new(drop::Window::new()),
        Game::Poker => Box::new(jukebox::Window::new()),
        Game::Popcorn | Game::Overcharge => Box::new(trio::Window::new(game)),
    }
}

impl Casino {
    /// Sits down without a seat in the Drive-in, for pictures and tests: what the server would say has
    /// to be given to `heard`.
    pub fn pretend(game: Game) -> Casino {
        let mut casino = Casino { pretends: true, ..Casino::default() };
        casino.sit(Some(game));
        casino
    }

    /// Whether there is a machine before us.
    pub fn game(&self) -> Option<Game> {
        self.at.as_ref().map(|a| a.game)
    }

    fn sit(&mut self, game: Option<Game>) {
        if self.game() == game {
            return;
        }
        self.hall.table.sit(game);
        self.hall.till = till::Till::default();
        (self.hall.came, self.hall.info) = (0.0, None);
        self.hall.past.shut();
        self.at = game.map(|game| Sitting { game, cabinet: cabinet(game), noting: None });
    }

    /// What the table has to say: rounds that were played, and refusals.
    fn answers(&mut self, cx: &mut Cx) {
        let Casino { hall, at, corner, .. } = self;
        let Some(at) = at else { return };
        for event in std::mem::take(&mut hall.table.events) {
            match event {
                Event::Round(round) => {
                    // The corner closes in the middle of a round: it is over and paid, and the window goes.
                    if round.by == Some(By::Closed) {
                        let got = brought(&round);
                        let coins = count(got.max(0) as u64);
                        let yours = if got > 0 { format!(". {coins} coins are yours") } else { String::new() };
                        cx.ask(Ask::Tell(format!("Closed for now{yours}")));
                    }
                    let got = hall.till.played(&round);
                    at.cabinet.round(hall, &round, got);
                }
                Event::No(no) => {
                    refuse(&no, corner, hall, cx);
                    at.cabinet.no(hall, &no);
                }
            }
        }
        if hall.till.back(&hall.table)
            && let Some(round) = hall.table.round.clone()
        {
            at.cabinet.back(hall, &round);
        }
    }

    fn sounds(&mut self, cx: &mut Cx) {
        let game = self.game();
        if game != self.audible {
            cx.sound(sits(game));
            self.audible = game;
        }
        for cue in self.hall.cues.drain(..) {
            if game.is_some() {
                cx.sound_of(cue.name, cue.detail.unwrap_or(0.0));
            }
        }
    }

    fn ready(&self) -> bool {
        self.at.as_ref().is_some_and(|a| a.noting.is_none())
    }
}

fn refuse(no: &No, corner: &Corner, hall: &mut Hall, cx: &mut Cx) {
    let Some(words) = no_word(no, corner.gate.as_ref()) else { return };
    cx.ask(Ask::Tell(words));
    if no.why == Why::Limit {
        hall.cue("limit");
    } else {
        cx.sound("uiError");
    }
}

impl Pages for Casino {
    fn has(&self, page: Page) -> bool {
        page == Page::Machine
    }

    fn view(&mut self, _page: Page, ui: &mut Ui, cx: &mut Cx) {
        let ready = self.ready();
        let Some(at) = self.at.as_mut().filter(|_| ready) else { return };
        let hall = &mut self.hall;
        at.cabinet.view(ui, hall);
        match hall.info {
            Some(Info::Pays) => program::view(ui, hall, at.game),
            Some(Info::Past) => past::view(ui, hall, cx, at.game),
            None => {
                // Space presses the big button, wherever the focus is not on something else.
                let free = ui.focused().is_none();
                if free && ui.take_key(|k| k.letter(" ") && !k.repeat) {
                    at.cabinet.go(hall);
                    ui.again();
                }
                at.cabinet.key(ui, hall);
                if ui.shortcut(NamedKey::Escape) {
                    hall.cue(BACK);
                    hall.leave = true;
                }
            }
        }
        if std::mem::take(&mut hall.leave) {
            cx.ask(Ask::Say(json!({ "type": "hub-stand" })));
        }
        ui.keep_animating();
    }

    fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        self.hall.now = cx.now;
        let account = cx.desk.me();
        if self.corner.hear(kind, message, account.name()) {
            if !self.pretends {
                // A new line asks anew where we are, even on the same seat.
                if matches!(kind, "welcome" | "joined" | "hub-out") {
                    self.sit(None);
                }
                self.sit(self.corner.game());
            }
        } else if self.hall.table.hear(kind, message, cx.now) {
            self.answers(cx);
        }
    }

    fn step(&mut self, dt: f32, cx: &mut Cx) {
        self.hall.now = cx.now;
        self.hall.past.hear(cx);
        if std::mem::take(&mut self.hall.lost) || std::mem::take(&mut self.hall.table.lost) {
            let game = self.game();
            self.sit(None);
            self.sit(game);
        }
        let hall = &mut self.hall;
        let Some(at) = &mut self.at else { return self.sounds(cx) };
        hall.level = match (cx.calm, cx.fine) {
            (true, _) => Level::Off,
            (_, true) => Level::Full,
            _ => Level::Low,
        };
        if let Some(since) = at.noting
            && (hall.past.noted() || cx.now - since > NOTED)
        {
            at.noting = None;
        }
        hall.table.step(cx.now, cx.clock);
        for say in hall.table.out.drain(..) {
            // It is made of numbers and words only.
            cx.ask(Ask::Say(serde_json::to_value(say).unwrap_or_default()));
        }
        if let Some(pot) = self.corner.pots.get(&at.game) {
            at.cabinet.pot(*pot);
        }
        let dt = dt.min(LONGEST);
        hall.came += dt;
        at.cabinet.step(hall, dt);
        hall.look();
        self.sounds(cx);
    }

    fn opened(&mut self, page: Page, cx: &mut Cx) {
        if let Some(at) = self.at.as_mut().filter(|_| page == Page::Machine) {
            self.hall.came = 0.0;
            at.noting = Some(cx.now);
            self.hall.past.ask_fair(cx);
        }
    }
}
