//! A machine without a window and without a server: somebody who sits there, presses, and is answered
//! by a house whose rounds are known. For the pictures of this example and for the crate's tests.
#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};

use aim_ui::input::{Event, Key, KeyPress, MouseButton, NamedKey};
use aim_ui::prelude::*;
use aim_ui::{Options, Ui};
use ig_casino::{Casino, Game};
use ig_desk::Desk;
use ig_shell::pictures::Pictures;
use ig_shell::{Ask, Cx, Keep, Lobby, Page, Pages, kit};
use serde_json::{Value, json};

/// Takes what is said, and answers whenever it likes.
pub trait Line {
    fn say(&mut self, message: &Value, now: f64);
    fn heard(&mut self, now: f64) -> Vec<Value>;
}

/// What the server does, with rounds that are known: its own rules have played them.
pub struct House {
    rounds: Vec<Value>,
    game: &'static str,
    pub coins: i64,
    change: i64,
    pub left: i64,
    n: u64,
    /// The names of the rounds to come.
    pub next: VecDeque<String>,
    /// Why the next bet is refused.
    pub no: Option<String>,
    /// The open round: its answers, how far it is, and what it was bet with.
    open: Option<(Value, usize, Value)>,
    staked: i64,
    answers: Vec<Value>,
    /// Everything somebody asked for.
    pub asked: Vec<Value>,
}

pub fn rounds() -> Vec<Value> {
    serde_json::from_str(include_str!("rounds.json")).expect("the recorded rounds")
}

fn merge(to: &mut Value, more: Value) {
    let (Value::Object(to), Value::Object(more)) = (to, more) else { return };
    to.extend(more.into_iter().filter(|(_, v)| !v.is_null()));
}

impl House {
    pub fn new(game: Game) -> House {
        let coins = match game {
            Game::Double => 12340,
            Game::Drop => 9410,
            Game::Blackjack => 6120,
            Game::Poker => 8325,
            Game::Mines => 5580,
            Game::Popcorn => 3260,
            Game::Overcharge => 7450,
        };
        House {
            rounds: rounds(),
            game: game.name(),
            coins,
            change: 0,
            left: 2000,
            n: 1,
            next: VecDeque::new(),
            no: None,
            open: None,
            staked: 0,
            answers: Vec::new(),
            asked: Vec::new(),
        }
    }

    fn rest(&self) -> Value {
        json!({ "coins": self.coins, "change": self.change, "left": self.left, "day": 0 })
    }

    /// What somebody hears who asks where they are.
    pub fn state(&mut self) -> Value {
        let mut answer = self.rest();
        let round = if self.open.is_some() { self.round() } else { Value::Null };
        answer["round"] = round;
        merge(&mut answer, json!({ "type": "casino", "open": true, "next": self.n }));
        answer
    }

    fn answer(&mut self, asked: &Value) -> Option<Value> {
        match asked["type"].as_str()? {
            "casino" => return Some(self.state()),
            "casino-bet" => {
                if let Some(why) = self.no.take() {
                    let mut no = self.rest();
                    merge(
                        &mut no,
                        json!({ "type": "casino-no", "what": "bet", "n": asked["n"], "why": why, "next": self.n }),
                    );
                    return Some(no);
                }
                let name = self.next.pop_front();
                let fits = |r: &&Value| r["game"] == self.game && name.as_ref().is_none_or(|n| r["name"] == n.as_str());
                let round = self.rounds.iter().find(fits)?.clone();
                self.open = Some((round, 0, asked.clone()));
                self.staked = 0;
            }
            "casino-move" => self.open.as_mut()?.1 += 1,
            _ => return None,
        }
        Some(self.round())
    }

    fn round(&mut self) -> Value {
        let Some((round, step, bet)) = self.open.clone() else { return Value::Null };
        let mut a = round["answers"][step].clone();
        let (staked, won, done) = (a["staked"].as_i64().unwrap(), a["won"].as_i64().unwrap(), a["done"] == true);
        self.coins += self.staked - staked + (self.change + won) / 100;
        self.change = (self.change + won) % 100;
        self.staked = staked;
        let n = self.n;
        if done {
            self.n += 1;
            self.open = None;
        }
        let more = json!({ "type": "casino-round", "n": n, "step": step, "game": self.game, "next": self.n, "bet": bet["bet"],
            "risk": bet["risk"], "rows": bet["rows"], "mines": bet["mines"] });
        merge(&mut a, more);
        merge(&mut a, self.rest());
        a
    }
}

impl Line for House {
    fn say(&mut self, message: &Value, _now: f64) {
        self.asked.push(message.clone());
        let answer = self.answer(message);
        self.answers.extend(answer);
    }

    fn heard(&mut self, _now: f64) -> Vec<Value> {
        std::mem::take(&mut self.answers)
    }
}

pub struct Lab<L> {
    pub casino: Casino,
    pub line: L,
    pub desk: Desk,
    pub keep: Keep,
    lobby: Lobby,
    pub ui: Ui,
    /// Some: everything is painted, too.
    pub pictures: Option<Pictures>,
    pub now: f64,
    /// The server's clock, in milliseconds since 1970.
    pub clock: f64,
    pub calm: bool,
    pub fine: bool,
    asks: Vec<Ask>,
    /// When since the last `act`, what, and its detail.
    pub sounds: Vec<(f64, &'static str, f32)>,
    pub acted: f64,
    /// What was said to somebody in words.
    pub told: Vec<String>,
    /// Behind everything there is a picture of this name.
    pub ground: bool,
}

impl<L: Line> Lab<L> {
    pub fn new(casino: Casino, line: L, (w, h): (u32, u32), desk: Desk) -> Lab<L> {
        let mut ui = Ui::new(Options { system_fonts: false });
        ui.set_theme(kit::theme());
        ui.set_window(w, h, kit::scale(w, h));
        Lab {
            casino,
            line,
            desk,
            keep: Keep(None),
            lobby: Lobby::default(),
            ui,
            pictures: None,
            now: 100.0,
            clock: 1_767_200_000_000.0,
            calm: false,
            fine: true,
            asks: Vec::new(),
            sounds: Vec::new(),
            acted: 100.0,
            told: Vec::new(),
            ground: false,
        }
    }

    pub fn with(&mut self, f: impl FnOnce(&mut Casino, &mut Cx, &mut Ui)) {
        let mut dolls = Vec::new();
        let mut cx = Cx {
            desk: &mut self.desk,
            asks: &mut self.asks,
            dolls: &mut dolls,
            keep: &self.keep,
            now: self.now,
            clock: self.clock,
            calm: self.calm,
            fine: self.fine,
            online: true,
            name: "tester",
            lobby: &self.lobby,
        };
        f(&mut self.casino, &mut cx, &mut self.ui);
    }

    pub fn hear(&mut self, message: &Value) {
        let kind = message["type"].as_str().unwrap_or_default();
        self.with(|c, cx, _| c.heard(kind, message, cx));
    }

    /// Opens the page: what is promised is asked for, and after a moment the machine is there.
    pub fn open(&mut self) {
        self.with(|c, cx, _| c.opened(Page::Machine, cx));
    }

    /// What the last frame asked for, and the answers to it.
    pub fn answer(&mut self) {
        loop {
            for ask in std::mem::take(&mut self.asks) {
                match ask {
                    Ask::Say(m) => self.line.say(&m, self.now),
                    Ask::Sound(name, d) => self.sounds.push((self.now - self.acted, name, d)),
                    Ask::Tell(words) => self.told.push(words),
                    _ => {}
                }
            }
            for message in self.line.heard(self.now) {
                self.hear(&message);
            }
            if self.asks.is_empty() {
                return;
            }
        }
    }

    /// Time goes on, and nobody looks.
    pub fn tick(&mut self, dt: f64) {
        self.now += dt;
        self.desk.step();
        self.with(|c, cx, _| c.step(dt as f32, cx));
        self.answer();
    }

    pub fn step(&mut self, dt: f64) {
        self.tick(dt);
        self.draw();
        self.answer();
    }

    pub fn draw(&mut self) {
        loop {
            if let Some(pictures) = &mut self.pictures {
                pictures.deliver(&mut self.ui, true);
            }
            let (now, ground) = (self.now, self.ground);
            self.ui.invalidate();
            let mut dolls = Vec::new();
            let Lab { casino, ui, desk, asks, keep, lobby, calm, fine, clock, .. } = self;
            ui.frame(now, |ui| {
                if ground {
                    let w = ui.window();
                    ui.canvas(block().cover().inert(), |g, _| {
                        let id = g.res.images.get("ground");
                        g.image(id, w.to_rect(), Corners::default(), 1.0);
                    });
                }
                let mut cx = Cx {
                    desk,
                    asks,
                    dolls: &mut dolls,
                    keep,
                    now,
                    clock: *clock,
                    calm: *calm,
                    fine: *fine,
                    online: true,
                    name: "tester",
                    lobby,
                };
                casino.view(Page::Machine, ui, &mut cx);
            });
            let Some(pictures) = &mut self.pictures else { return };
            pictures.collect(&mut self.ui);
            if !pictures.waiting() {
                return;
            }
        }
    }

    /// From the machine's own 1440x810 to pixels.
    fn at(&self, x: f32, y: f32) -> Vec2 {
        let [w, h] = self.ui.window_px().map(|v| v as f32);
        let k = (w / 1440.0).min(h / 810.0);
        vec2((w - 1440.0 * k) / 2.0 + x * k, (h - 810.0 * k) / 2.0 + y * k)
    }

    pub fn hover(&mut self, x: f32, y: f32) {
        let at = self.at(x, y);
        self.ui.event(Event::PointerMoved(at));
    }

    pub fn click(&mut self, x: f32, y: f32) {
        let at = self.at(x, y);
        self.press(at);
    }

    /// In the middle of these words, if they are there.
    pub fn click_words(&mut self, words: &str) -> bool {
        self.draw();
        let at = self.ui.written().iter().find(|(w, _)| w.eq_ignore_ascii_case(words)).map(|(_, r)| r.center());
        at.map(|at| self.press(at)).is_some()
    }

    fn press(&mut self, at: Vec2) {
        self.ui.event(Event::PointerMoved(at));
        self.draw();
        self.ui.event(Event::PointerDown(MouseButton::Left));
        self.ui.event(Event::PointerUp(MouseButton::Left));
        self.draw();
        self.answer();
    }

    pub fn key(&mut self, name: &str) {
        let key = match name {
            "Enter" => KeyPress::named(NamedKey::Enter),
            "Escape" => KeyPress::named(NamedKey::Escape),
            "Tab" => KeyPress::named(NamedKey::Tab),
            "ArrowLeft" => KeyPress::named(NamedKey::ArrowLeft),
            "ArrowRight" => KeyPress::named(NamedKey::ArrowRight),
            "ArrowUp" => KeyPress::named(NamedKey::ArrowUp),
            "ArrowDown" => KeyPress::named(NamedKey::ArrowDown),
            "Space" => character(" "),
            other => character(other),
        };
        self.ui.event(Event::Key(key.clone()));
        self.ui.event(Event::Key(KeyPress { down: false, ..key }));
        self.draw();
        self.answer();
    }

    /// The big button, wherever the focus is.
    pub fn go(&mut self) {
        (self.acted, self.sounds) = (self.now, Vec::new());
        self.ui.blur();
        self.key("Space");
    }
}

fn character(c: &str) -> KeyPress {
    KeyPress { key: Key::Character(c.into()), ..KeyPress::named(NamedKey::Enter) }
}

/// What the web's `/api` said once, by its path.
pub fn said(answers: Value) -> HashMap<String, Value> {
    answers.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.clone())).collect()
}
