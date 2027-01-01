//! What one has done: progress, the weekly challenge, the boards, ranked, somebody's card, and the
//! page after a match.

use std::sync::Arc;

use aim_ui::input::KeyPress;
use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::{Cx, Page, Pages};
use serde_json::Value;

use crate::board::Boards;
use crate::earned::Earned;
use crate::found::Over;
use crate::line::RankedLine;
use crate::player::Player;
use crate::progress::{Progress, same};
use crate::ranked::Ranked;
use crate::report::Report;
use crate::results::Results;
use crate::weekly::Weekly;
use crate::wire::{LADDER, Ladder, PROFILE, ProfileSaid};

mod art;
mod board;
mod card;
mod earned;
mod found;
mod juice;
mod known;
mod line;
mod parts;
mod player;
mod progress;
mod ranked;
mod report;
mod results;
mod rows;
mod weekly;
mod when;
mod wire;

pub use crate::results::{Ballot, Ended, Stood, Winner};

/// The game draws the robots and things of our pages. With `false` flat pictures of them stand there, or
/// nobody does.
pub const DOLLS: bool = true;

#[derive(Default)]
pub struct Career {
    progress: Progress,
    weekly: Weekly,
    boards: Boards,
    ranked: Ranked,
    /// Where we stand with ranked, and what of it lies over every page.
    line: RankedLine,
    over: Over,
    player: Player,
    results: Results,
    /// Achievements nobody has seen yet.
    earned: Earned,
    /// Which page is shown.
    page: Option<Page>,
    /// "Report Kettle", over whatever page it was asked for on.
    report: Report,
    /// Whose answers these are: `Desk::turn`.
    turn: u32,
    you: You,
}

/// Who looks at the pages.
#[derive(Default)]
struct You {
    name: String,
    looks: Loadout,
    /// With an account: only they stand in lists.
    signed: bool,
    /// Goes up with every change, for whoever keeps something made of it.
    turn: u32,
    from: Option<Arc<ProfileSaid>>,
}

impl You {
    fn look(&mut self, cx: &mut Cx) {
        let me = cx.desk.me();
        let (name, signed) = (me.name().unwrap_or(cx.name), me.signed_in());
        if self.name != name || self.signed != signed {
            (self.name, self.signed) = (name.into(), signed);
            self.turn += 1;
        }
        let now = cx.desk.get::<ProfileSaid>(PROFILE).now;
        if !same(now.as_ref(), &self.from) {
            self.looks = now.as_ref().map(|p| p.profile.looks.clone()).unwrap_or_default();
            self.from = now;
            self.turn += 1;
        }
    }

    /// This name in a list is ours.
    fn is(&self, name: &str) -> bool {
        self.signed && self.name == name
    }

    /// What somebody in a list wears. The list may be older than our own clothes.
    fn looks_of<'a>(&'a self, name: &str, looks: &'a Loadout) -> &'a Loadout {
        if self.is(name) { &self.looks } else { looks }
    }
}

impl Career {
    /// Somebody else signed in, or nobody is any more: nothing of what was there is ours.
    fn whose(&mut self, cx: &Cx) {
        if self.turn != cx.desk.turn() {
            // A match that is over stays what it was: one may have signed in from its page.
            let (player, results) = (self.player.whose(), std::mem::take(&mut self.results));
            let (earned, page) = (std::mem::take(&mut self.earned), self.page);
            *self = Career { turn: cx.desk.turn(), player, results, earned, page, ..Career::default() };
        }
    }
}

impl Pages for Career {
    fn has(&self, page: Page) -> bool {
        matches!(page, Page::Progress | Page::Weekly | Page::Ladder | Page::Ranked | Page::Player | Page::Results)
    }

    fn view(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx) {
        self.whose(cx);
        kit_menu();
        self.you.look(cx);
        match page {
            Page::Progress => self.progress.view(ui, cx, &self.you),
            Page::Weekly => self.weekly.view(ui, cx, &self.you),
            Page::Ladder => self.boards.view(ui, cx, &self.you),
            Page::Ranked => self.ranked.view(ui, cx, &self.you, &mut self.line),
            Page::Player => self.player.view(ui, cx, &self.you, &mut self.report),
            Page::Results => {
                let Career { results, line, report, earned, you, .. } = self;
                results.view(ui, cx, you, line, report, earned);
            }
            _ => {}
        }
    }

    fn over(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx) {
        self.earned.view(ui, page, cx);
        self.report.view(ui, cx);
        self.over.view(page, ui, cx, &self.you, &mut self.line);
    }

    fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        self.results.heard(kind, message);
        self.earned.heard(kind, message, cx);
        let before = self.line.searching.is_some();
        if self.line.heard(kind, message, cx) {
            if !before && self.line.searching.is_some() {
                // Our rating, for beside theirs.
                cx.desk.refresh(LADDER);
            }
            return;
        }
        self.ranked.heard(kind, message);
        self.player.heard(kind, message, cx);
    }

    fn opened(&mut self, page: Page, cx: &mut Cx) {
        self.whose(cx);
        self.page = Some(page);
        self.line.said = false;
        self.line.caught = matches!(page, Page::Match | Page::Plaza);
        self.results.opened(page, cx);
        if matches!(page, Page::Home | Page::Match) {
            self.line.parted();
        }
        match page {
            Page::Progress => self.progress.opened(cx),
            Page::Weekly => self.weekly.opened(cx),
            Page::Ladder => self.boards.opened(cx),
            Page::Ranked => self.ranked.opened(cx),
            Page::Player => self.player.opened(cx),
            _ => {}
        }
    }

    fn player(&mut self, name: &str) {
        self.player.show(name);
    }

    fn key(&mut self, press: &KeyPress, cx: &mut Cx) -> bool {
        found::key(&mut self.line, press, cx)
    }

    fn searching(&self) -> bool {
        self.line.searching.is_some()
    }

    fn is_promised(&self) -> bool {
        self.line.is_promised()
    }

    fn step(&mut self, _dt: f32, cx: &mut Cx) {
        self.earned.step(self.page, cx);
        self.progress.step(cx);
        self.line.step(cx);
        self.results.step(cx);
        if self.line.searching.is_some() {
            self.you.look(cx);
            let me = cx.desk.get::<Ladder>(LADDER).now;
            self.over.rating = me.and_then(|l| l.me.as_ref().filter(|me| !me.provisional)?.rating);
        }
    }
}

impl Career {
    /// A match is over, and [`Page::Results`] can be opened. See [`Ended::message`] for the other way.
    pub fn ended(&mut self, ended: Ended) {
        self.results.ended(ended);
    }

    /// Who wants which map now, and until when that can be said.
    pub fn votes(&mut self, by: Vec<(String, String)>, ends_at: f64) {
        self.results.votes(by, ends_at);
    }

    /// The next match is on, and begins at `starts`. The page goes to it by itself when it may.
    pub fn next_map(&mut self, map: &str, starts: f64) {
        self.results.next_map(map, starts);
    }
}

/// These pages are made of what the menu is made of, whatever was built before them.
fn kit_menu() {
    ig_shell::kit::wear(&ig_shell::kit::MENU);
}

#[cfg(test)]
mod tried {
    use ig_desk::Desk;
    use ig_shell::{Ask, Cx, Keep, Lobby};

    /// What something makes the game do, with a server that says nothing.
    pub fn asks(clock: f64, f: impl FnOnce(&mut Cx)) -> Vec<Ask> {
        let (mut asks, mut dolls) = (Vec::new(), Vec::new());
        let (mut desk, keep, lobby) = (Desk::pretend(Default::default()), Keep(None), Lobby::default());
        f(&mut Cx {
            desk: &mut desk,
            asks: &mut asks,
            dolls: &mut dolls,
            keep: &keep,
            now: 0.0,
            clock,
            calm: false,
            fine: true,
            online: true,
            name: "tester",
            lobby: &lobby,
        });
        asks
    }
}
