//! Signing in and up, and what belongs to an account.

pub mod address;
mod delete;
mod forgot;
pub mod form;
mod mail;
pub mod says;

use aim_ui::prelude::*;
use ig_shell::kit::{self, GROUP, slab, symbols};
use ig_shell::{Ask, Cx, Page};

use crate::parts;
use delete::Delete;
use forgot::Forgot;
use form::{Came, Form};

#[derive(Default)]
pub struct Account {
    /// What we came for, and go on to once we are somebody.
    pub then: Option<Page>,
    form: Form,
    forgot: Option<Forgot>,
    change: Option<mail::Change>,
    delete: Option<Delete>,
    /// We are in, and the page closes.
    done: bool,
}

impl Account {
    /// Anew, each time it opens: nothing that was typed is kept.
    pub fn opened(&mut self, cx: &Cx, then: Option<Page>) {
        let me = cx.desk.me();
        // A guest keeps what they have by registering.
        let guest = if me.user.is_none() { me.guest_name.clone() } else { None };
        *self = Account::default();
        self.then = then;
        self.form.making = me.guest && me.user.is_none();
        self.form.was_guest = me.guest;
        self.form.name = guest.unwrap_or_default();
    }

    pub fn closed(&mut self) {
        *self = Account::default();
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) {
        kit::wear(&kit::MENU);
        parts::behind(ui);
        match cx.desk.me().user.as_ref().map(|u| (u.username.clone(), u.has_password)) {
            Some((name, secret)) if !self.done && !self.form.busy() => self.ours(ui, cx, &name, secret),
            _ => self.sign(ui, cx),
        }
    }

    fn sign(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let (mut over, mut came) = (false, None);
        // Who only wants to open a case needs no account for it.
        let guest = self.then == Some(Page::Cases) && !cx.desk.me().guest;
        let closed = parts::cover(ui, "sign-in", |ui| {
            let title = self.forgot.as_ref().map_or(self.form.title(), |f| f.title());
            parts::title(ui, title, 76.0);
            match &mut self.forgot {
                Some(forgot) => over = forgot.view(ui, cx),
                None => came = self.form.view(ui, cx, guest),
            }
        });
        if over {
            self.forgot = None;
            ui.again();
        }
        match came {
            Some(Came::In) => {
                self.done = true;
                match self.then.take() {
                    Some(page) => cx.open(page),
                    None => cx.ask(Ask::Back),
                }
            }
            Some(Came::Forgot) => {
                self.forgot = Some(Forgot::of(&self.form.name));
                ui.again();
            }
            None if closed && !self.done => cx.ask(Ask::Back),
            None => {}
        }
    }

    /// `src/screens/settings-rows.tsx`, the group "You".
    fn ours(&mut self, ui: &mut Ui, cx: &mut Cx, name: &str, secret: bool) {
        let at = kit::room(ui);
        if kit::top_bar(ui, "Account") {
            ui.cue(Cue::Back);
            cx.ask(Ask::Back);
        }
        let small = |word: &'static str| slab(word).key(word).small().min_height(38.0);
        col().at(at.edge, 118.0).width(500.0).show(ui, |ui| {
            kit::on_picture("You", GROUP).show(ui);
            let (words, face) = (name, TextStyle { size: 40.0, ..GROUP });
            kit::on_picture(words, face).margin_top(10.0).show(ui);
            row().gap(14.0).pads(0.0, 16.0, 0.0, 10.0).show(ui, |ui| {
                if small("Log out").sym(symbols::LEAVE).show(ui).clicked {
                    cx.desk.sign_out();
                    cx.open(Page::Home);
                }
                if small("Mail").sym(symbols::MAIL).show(ui).clicked {
                    cx.open(Page::Mail);
                }
            });
            if let Some(change) = mail::line(ui, cx) {
                self.change = Some(change);
            }
            row().gap(14.0).pads(0.0, 10.0, 0.0, 6.0).show(ui, |ui| {
                for (word, page) in [("Privacy", "privacy"), ("Terms", "terms")] {
                    if small(word).show(ui).clicked {
                        let page = format!("{}/{page}", cx.desk.site());
                        cx.ask(Ask::Browse(page));
                    }
                }
            });
            // Without a password there is nothing to prove that it is us.
            if secret {
                row().pads(0.0, 10.0, 0.0, 6.0).show(ui, |ui| {
                    if small("Delete account").show(ui).clicked {
                        self.delete = Some(Delete::default());
                    }
                });
            }
        });
        if self.change.as_mut().is_some_and(|c| c.view(ui, cx)) {
            self.change = None;
        }
        match self.delete.as_mut().and_then(|d| d.view(ui, cx, name)) {
            Some(delete::Came::Gone) => {
                self.closed();
                self.done = true;
                // Whoever we were is gone with everything that was known of them.
                cx.desk.forget("");
                cx.desk.who();
                cx.open(Page::Home);
            }
            Some(delete::Came::Kept) => self.delete = None,
            None => {}
        }
    }
}
