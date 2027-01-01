//! Home, and everything about people: accounts, friends, mail, news, the first visit, and what
//! reaches us from others whatever page is shown.

mod account;
mod calls;
mod duel;
mod feedback;
mod first;
mod friends;
mod home;
mod known;
mod line;
mod mail;
mod manners;
mod parts;

use aim_ui::prelude::*;
use ig_shell::{Ask, Cx, Mode, Page, Pages};
use serde::Deserialize;
use serde_json::Value;

use account::Account;
use duel::Duel;
use feedback::Feedback;
use first::{End, First};
use friends::list::Friends;
use home::{Around, Door, Home};
use line::Line;
use mail::Mail;
use manners::{Manners, Stop, What};

#[derive(Default)]
pub struct Social {
    line: Line,
    friends: Friends,
    page: friends::Page,
    manners: Manners,
    duel: Duel,
    home: Home,
    account: Account,
    mail: Mail,
    first: First,
    feedback: Feedback,
    /// What the account page is opened for.
    then: Option<Page>,
    /// [`ig_desk::Desk::turn`] when we last looked.
    turn: u32,
}

impl Pages for Social {
    fn has(&self, page: Page) -> bool {
        matches!(page, Page::Home | Page::Account | Page::Friends | Page::Mail | Page::News)
    }

    fn view(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx) {
        match page {
            Page::Home => self.home(ui, cx),
            Page::Account => self.account.view(ui, cx),
            Page::Friends => {
                let Social { friends, duel, manners, line, .. } = self;
                self.page.view(ui, cx, friends::Of { friends, duel, manners, line });
            }
            Page::Mail | Page::News => {
                let known = self.home.data.known(cx);
                self.mail.view(ui, cx, &known);
            }
            _ => {}
        }
    }

    fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        self.turned_down(kind, message, cx);
        let _ = self.line.heard(kind, message, cx.now)
            || self.friends.heard(kind, message, cx)
            || self.duel.heard(kind, message, cx)
            || self.mail.heard(kind, message, cx)
            || self.manners.heard(kind, message, cx);
    }

    fn over(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx) {
        calls::now_line(ui, page, self.line.now());
        calls::view(ui, cx, page, &mut self.duel);
        self.manners.view(ui, cx);
        self.feedback.view(ui, cx);
        parts::forget_secrets(ui);
    }

    fn step(&mut self, _dt: f32, cx: &mut Cx) {
        if std::mem::replace(&mut self.turn, cx.desk.turn()) != cx.desk.turn() {
            // Nothing of the last account is left for the next one.
            (self.friends, self.duel, self.page, self.feedback) = Default::default();
            self.mail.forget();
            self.line.ranked = None;
        }
        self.line.step(cx.now);
        self.friends.step(cx);
        self.duel.step(cx);
        self.mail.step(cx);
        self.home.step(cx);
    }

    fn feedback(&mut self) {
        self.feedback.open();
    }

    fn level(&mut self, cx: &mut Cx) -> Option<u32> {
        home::data::level(cx)
    }

    fn opened(&mut self, page: Page, cx: &mut Cx) {
        let then = self.then.take();
        match page {
            Page::Home => {
                self.home.opened(cx);
                // In a match nobody tells us who came and went.
                self.friends.again(cx);
            }
            Page::Account => self.account.opened(cx, then),
            Page::Friends => self.page = friends::Page::default(),
            Page::Mail | Page::News => {
                let waiting = self.home.data.known(cx).mail.waiting;
                self.mail.opened(cx, page, waiting);
            }
            _ => {}
        }
        if page != Page::Account {
            self.account.closed();
        }
    }
}

/// We may not play on the server for now.
fn suspension(cx: &Cx) -> Option<Stop> {
    let said = cx.desk.me().standing.get("standing")?.get("suspended")?;
    let stop = Stop::deserialize(said).ok()?;
    stop.holds(cx.clock).then_some(stop)
}

impl Social {
    /// No match takes us: that may have been decided since we came.
    fn turned_down(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        if kind != "join-failed" {
            return;
        }
        if message.get("reason").and_then(Value::as_str) == Some("deleted") {
            // This account just was, here or somewhere else.
            return cx.desk.forget_us();
        }
        if let Some(stop) = Stop::said(message) {
            self.manners.tell(What::Suspended, stop);
            // Home says it as well.
            cx.desk.who();
        }
    }

    fn first(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let (offer, looks) = (self.home.data.offer(cx), self.home.data.known(cx).looks);
        let Some(end) = self.first.view(ui, cx, offer, &looks) else { return };
        self.first.leave(cx);
        // To them all of it is new.
        self.mail.news.seen(cx);
        match end {
            // Becoming somebody takes a new line to the server, which may just be on its way.
            End::Play if cx.online || cx.lobby.trouble.is_none() => cx.ask(Ask::Online(None)),
            End::Play => cx.ask(Ask::Bots(Mode::Ffa)),
            End::WarmUp => {
                // The first minute of it, and not the whole range.
                cx.keep.write("training-way", &"first");
                cx.open(Page::Training);
            }
            End::Skip => {}
        }
        ui.again();
    }

    fn home(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.first.due(cx) {
            return self.first(ui, cx);
        }
        let stop = suspension(cx);
        let list = self.friends.known(cx);
        let news = self.mail.news.due(cx);
        let around = Around { line: &self.line, friends: list.as_deref(), news, suspended: stop.is_some() };
        match self.home.view(ui, cx, &around) {
            Some(Door::Page(page)) => cx.open(page),
            // A case is opened as somebody, if only as a guest.
            Some(Door::Cases) if cx.desk.me().user.is_none() && !cx.desk.me().guest => {
                self.then = Some(Page::Cases);
                cx.open(Page::Account);
            }
            Some(Door::Cases) => cx.open(Page::Cases),
            Some(Door::Suspended) => self.manners.tell(What::Suspended, stop.unwrap_or_default()),
            None => {}
        }
    }
}
