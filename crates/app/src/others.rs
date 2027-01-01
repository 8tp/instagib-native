//! The pages that live in crates of their own, and what they share: what the server knows of us,
//! small files, and the line that stays on top for a moment.

use std::collections::HashMap;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use aim_ui::input::KeyPress;
use aim_ui::prelude::*;
use ig_desk::Desk;
use ig_shell::{Ask, Cx, Doll, Keep, Lobby, Page, Pages};
use ig_training::Link;
use serde_json::Value;

use crate::kit;

/// Seconds that something told stays.
const TOLD: f64 = 4.0;

/// How things are, for the pages of this frame.
#[derive(Clone, Debug, Default)]
pub struct Now {
    pub seconds: f64,
    /// Milliseconds the server's clock is ahead of ours.
    pub ahead: f64,
    pub calm: bool,
    pub fine: bool,
    pub online: bool,
    pub name: String,
}

pub struct Others {
    pub desk: Desk,
    /// Between the pages of the training range and whoever runs the match.
    pub range: Link,
    all: Vec<Box<dyn Pages>>,
    /// What the page that is shown wants drawn behind itself.
    pub dolls: Vec<Doll>,
    keep: Keep,
    pub lobby: Lobby,
    pub now: Now,
    told: Vec<(f64, String)>,
    /// The page they were last told of.
    shown: Option<Page>,
    /// Ours, as far as one of them knows.
    pub level: Option<u32>,
    /// The server looks for a ranked match for us.
    pub searching: bool,
}

/// Every crate with pages.
fn all(training: ig_training::Training) -> Vec<Box<dyn Pages>> {
    vec![
        #[cfg(feature = "social")]
        Box::new(ig_social::Social::default()),
        #[cfg(feature = "shop")]
        Box::new(ig_shop::Shop::default()),
        #[cfg(feature = "career")]
        Box::new(ig_career::Career::default()),
        #[cfg(feature = "plaza")]
        Box::new(ig_plaza::Plaza::default()),
        #[cfg(feature = "casino")]
        Box::new(ig_casino::Casino::default()),
        Box::new(training),
    ]
}

pub fn clock() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

impl Default for Others {
    /// Without a server.
    fn default() -> Others {
        Others::new(Desk::pretend(HashMap::new()), None)
    }
}

impl Others {
    /// `folder`: where the pages keep their small files.
    pub fn new(desk: Desk, folder: Option<&Path>) -> Others {
        let training = ig_training::Training::default();
        Others {
            desk,
            range: training.link(),
            all: all(training),
            dolls: Vec::new(),
            keep: Keep(folder.map(Into::into)),
            lobby: Lobby::default(),
            now: Now::default(),
            told: Vec::new(),
            shown: None,
            level: None,
            searching: false,
        }
    }

    fn each(&mut self, asks: &mut Vec<Ask>, mut f: impl FnMut(&mut dyn Pages, &mut Cx)) {
        let Others { desk, all, dolls, keep, lobby, now, .. } = self;
        let mut cx = Cx {
            desk,
            asks,
            dolls,
            keep,
            now: now.seconds,
            clock: clock() + now.ahead,
            calm: now.calm,
            fine: now.fine,
            online: now.online,
            name: &now.name,
            lobby,
        };
        for pages in all {
            f(pages.as_mut(), &mut cx);
        }
    }

    pub fn has(&self, page: Page) -> bool {
        self.all.iter().any(|p| p.has(page))
    }

    /// The page, if it is one of theirs, and what lies on top of every page.
    pub fn view(&mut self, page: Page, ui: &mut Ui, asks: &mut Vec<Ask>) {
        // The program begins on a page that nobody opened.
        if self.shown.is_none() {
            self.opened(page, asks);
        }
        self.dolls.clear();
        self.each(asks, |pages, cx| {
            if pages.has(page) {
                pages.view(page, ui, cx);
            }
        });
        self.each(asks, |pages, cx| pages.over(page, ui, cx));
        self.say(ui);
    }

    pub fn step(&mut self, dt: f32, asks: &mut Vec<Ask>) {
        self.desk.step();
        let now = self.now.seconds;
        self.told.retain(|(until, _)| *until > now);
        let (mut level, mut searching) = (None, false);
        self.lobby.held = self.all.iter().any(|p| self.shown.is_some_and(|page| p.has(page)) && p.holds());
        self.each(asks, |pages, cx| {
            pages.step(dt, cx);
            level = level.or_else(|| pages.level(cx));
            searching |= pages.searching();
        });
        (self.level, self.searching) = (level, searching);
    }

    pub fn heard(&mut self, message: &Value, asks: &mut Vec<Ask>) {
        let kind = message.get("type").and_then(Value::as_str).unwrap_or_default();
        self.each(asks, |pages, cx| pages.heard(kind, message, cx));
    }

    /// A key during a match. True: one of the pages has something up that it was for.
    pub fn key(&mut self, press: &KeyPress, asks: &mut Vec<Ask>) -> bool {
        let mut taken = false;
        self.each(asks, |pages, cx| taken = taken || pages.key(press, cx));
        taken
    }

    pub fn opened(&mut self, page: Page, asks: &mut Vec<Ask>) {
        self.shown = Some(page);
        self.each(asks, |pages, cx| pages.opened(page, cx));
    }

    pub fn player(&mut self, name: &str) {
        for pages in &mut self.all {
            pages.player(name);
        }
    }

    /// Stays on top for a moment, an open question included.
    pub fn tell(&mut self, words: String) {
        self.told.retain(|(_, old)| *old != words);
        self.told.push((self.now.seconds + TOLD, words));
    }

    fn say(&self, ui: &mut Ui) {
        if self.told.is_empty() {
            return;
        }
        let over = col().inset(0.0, 34.0, 0.0, Len::Auto).gap(8.0).align(Align::Center).inert();
        ui.float("told", Level::Toast, Place::Window, false, |ui| {
            over.show(ui, |ui| {
                for (_, words) in self.told.iter().rev().take(3) {
                    let plate =
                        row().key(words).pads(18.0, 11.0, 18.0, 11.0).fill(kit::NIGHT.alpha(0.9)).corners(kit::ROUND);
                    plate.show(ui, |ui| _ = text(words, kit::TEXT).color(kit::BRIGHT).show(ui));
                }
            });
        });
    }
}
