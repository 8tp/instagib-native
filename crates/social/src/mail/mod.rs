//! Mail: letters from us, a field for a code, and what's new in the game. Who isn't signed in has no
//! letters and sees only the last of these. `src/screens/live/pages/Mail.tsx`.

mod fly;
mod letter;
mod letters;
mod news;
mod wire;

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::{self, MID, slab, symbols};
use ig_shell::{Ask, Cx, Doll, Page, Shown};
use serde_json::Value;

use crate::home::data::Known;
use crate::known::skin;
use crate::parts::{behind, coins, dot};
use letters::{Lead, Letters, Us};
use news::News;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Letters,
    News,
}

#[derive(Default)]
pub struct Mail {
    tab: Tab,
    letters: Letters,
    pub news: News,
}

impl Mail {
    /// The letters, unless it was opened for the news or there is nothing else to see.
    pub fn opened(&mut self, cx: &mut Cx, page: Page, waiting: u32) {
        let news = page == Page::News || (waiting == 0 && self.news.due(cx));
        self.tab = if news { Tab::News } else { Tab::Letters };
        self.letters.opened(cx);
    }

    /// We are somebody else.
    pub fn forget(&mut self) {
        self.letters = Letters::default();
    }

    pub fn step(&mut self, cx: &mut Cx) {
        self.letters.step(cx);
    }

    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) -> bool {
        Letters::heard(kind, message, cx)
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, known: &Known) {
        kit::wear(&kit::MENU);
        let at = kit::room(ui);
        behind(ui);
        let account = cx.desk.me().signed_in();
        if kit::top_bar(ui, if account { "Mail" } else { "What’s new" }) {
            ui.cue(Cue::Back);
            cx.ask(Ask::Back);
        }
        if account {
            row().inset(Len::Auto, 38.0, at.edge, Len::Auto).show(ui, |ui| coins(ui, known.coins(), MID));
            self.tabs(ui, cx, at, known.mail.waiting);
        }
        if account && self.tab == Tab::Letters {
            self.robot(cx, at, &known.looks);
            let name = cx.desk.me().name().unwrap_or_default().to_owned();
            let us = Us { name, level: known.me.as_ref().map_or(0, |m| m.level), coins: known.coins() };
            match self.letters.view(ui, cx, at, &us) {
                Some(Lead::News) => self.tab = Tab::News,
                Some(Lead::Page(page)) => cx.open(page),
                Some(Lead::Play) => {
                    cx.sound("go");
                    cx.ask(Ask::Online(None));
                }
                None => {}
            }
        } else {
            self.news.seen(cx);
            self.news.view(ui, cx, at, if account { 178.0 } else { 112.0 });
        }
    }

    fn tabs(&mut self, ui: &mut Ui, cx: &mut Cx, at: kit::Room, waiting: u32) {
        let due = self.tab != Tab::News && self.news.due(cx);
        row().at(at.edge, 112.0).gap(10.0).show(ui, |ui| {
            let count = (waiting > 0).then(|| waiting.to_string());
            let all = [(Tab::Letters, "Letters", symbols::MAIL), (Tab::News, "What’s new", symbols::FLAG)];
            let mut shoulders = kit::Shoulders::default();
            for (tab, word, symbol) in all {
                let one = slab(word).key(word).sym(symbol).small().min_height(42.0).pad(13.0).chosen(self.tab == tab);
                let count = count.iter().filter(|_| tab == Tab::Letters);
                let one = count.fold(one, |one, n| one.count(n));
                let r = one.holding(ui, |ui, _| {
                    if tab == Tab::News && due {
                        dot(ui);
                    }
                });
                shoulders.one(r.id, self.tab == tab);
                if r.clicked {
                    self.tab = tab;
                    ui.again();
                }
            }
            if let Some(to) = shoulders.lead(ui, false) {
                self.tab = all[to].0;
                ui.again();
            }
        });
    }

    /// Ours, at the left.
    fn robot(&self, cx: &mut Cx, at: kit::Room, looks: &Loadout) {
        let high = 400.0;
        let box_ = rect(at.edge + 250.0 - high / 2.0, at.h - 150.0 - high, high, high);
        let name = cx.desk.me().name().unwrap_or_default().to_owned();
        let what = Shown::Robot { skin: skin(&name, looks), looks: looks.clone(), doing: None };
        cx.dolls.push(Doll { at: box_, what, turn: 0.0, near: 1.0 });
    }
}
