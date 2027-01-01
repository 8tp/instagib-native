//! Sign in and register: one sheet, two sets of fields. `src/screens/SignIn.tsx`.

use aim_ui::prelude::*;
use ig_desk::{Sign, Ticket};
use ig_shell::kit::{self, LABEL_L, TEXT, Tone, slab, symbols};
use ig_shell::{Ask, Cx};
use serde_json::Value;

use super::address;
use super::says::{self, At, Says};
use crate::first::bring_along;
use crate::parts::{entry, link};

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// We are somebody now.
    In,
    Forgot,
}

/// What was sent: the fields may say something else by the time it is answered.
struct Asked {
    ticket: Ticket,
    making: bool,
    email: Option<String>,
}

/// As the server counts them.
fn password_fits(password: &str) -> bool {
    (6..=200).contains(&password.encode_utf16().count())
}

#[derive(Default)]
pub struct Form {
    /// Registering, not signing in.
    pub making: bool,
    pub name: String,
    password: String,
    again: String,
    email: String,
    /// What the address was probably meant to be.
    meant: Option<String>,
    wrong: Option<Says>,
    asked: Option<Asked>,
    guest: Option<Ticket>,
    /// The server knew us when it opened.
    pub was_guest: bool,
    /// The cursor has been put somewhere.
    begun: bool,
}

fn place(at: At) -> Option<Id> {
    let key = match at {
        At::Name => "sign-name",
        At::Password => "sign-password",
        At::Again => "sign-again",
        At::Email => "sign-email",
        At::All => return None,
    };
    Some(entry(key, "").id())
}

impl Form {
    /// The server has been asked to let us in.
    pub fn busy(&self) -> bool {
        self.asked.is_some() || self.guest.is_some()
    }

    pub fn title(&self) -> &'static str {
        if self.making { "Register" } else { "Sign in" }
    }

    /// What can be seen from here. None: it may be asked.
    fn check(&self) -> Option<Says> {
        match () {
            _ if !says::name_fits(&self.name) => Some(says::BAD_NAME),
            _ if !password_fits(&self.password) => Some(says::BAD_PASSWORD),
            _ if !self.making => None,
            _ if self.again != self.password => Some(says::DIFFER),
            _ if !self.email.trim().is_empty() && address::clean(&self.email).is_none() => Some(says::BAD_EMAIL),
            _ => None,
        }
    }

    fn send(&mut self, cx: &mut Cx) {
        // One at a time: the server would make two people of us.
        if self.busy() {
            return;
        }
        self.wrong = self.check();
        if self.wrong.is_some() {
            return;
        }
        let (email, making) = (self.email.trim(), self.making);
        let email = (making && !email.is_empty()).then(|| email.to_owned());
        let with = Sign { username: self.name.clone(), password: self.password.clone(), email: email.clone() };
        let ticket = if making { cx.desk.sign_up(&with) } else { cx.desk.sign_in(&with) };
        self.asked = Some(Asked { ticket, making, email });
    }

    /// True once the server let us in.
    fn heard(&mut self, cx: &mut Cx) -> bool {
        if let Some(said) = self.asked.as_ref().and_then(|a| cx.desk.answer::<Value>(a.ticket)) {
            let asked = self.asked.take();
            match said {
                Ok(_) => {
                    let Some(Asked { making, email, .. }) = asked else { return true };
                    if making && !self.was_guest {
                        bring_along(cx);
                    }
                    if let Some(email) = email {
                        // In full, this once: whoever mistyped it sees it now and not when they need it.
                        cx.ask(Ask::Tell(email));
                    }
                    return true;
                }
                Err(why) => self.say(says::sign_in(&why), cx),
            }
        }
        if let Some(said) = self.guest.and_then(|t| cx.desk.answer::<Value>(t)) {
            self.guest = None;
            match said {
                Ok(_) => {
                    bring_along(cx);
                    return true;
                }
                Err(why) => cx.ask(Ask::Tell(says::sign_in(&why).1.into())),
            }
        }
        false
    }

    fn say(&mut self, says: Says, cx: &mut Cx) {
        if says.0 == At::All {
            cx.ask(Ask::Tell(says.1.into()));
        } else {
            self.wrong = Some(says);
        }
    }

    /// `guest`: whoever came for a case may go on without an account.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, guest: bool) -> Option<Came> {
        if self.heard(cx) {
            return Some(Came::In);
        }
        let before = self.wrong;
        let mut came = None;
        let mut sent = false;
        let wrong = |at: At| before.filter(|w| w.0 == at).map(|w| w.1);
        let (mut changed, making) = (false, self.making);
        col().gap(20.0).show(ui, |ui| {
            let mut one = |ui: &mut Ui, key: &str, label: &str, at: At, value: &mut String| {
                let e = entry(key, label).beside().height(54.0).wrong(wrong(at));
                let e = match at {
                    At::Name => e.most(20),
                    At::Email => e.most(254).hint("For a lost password"),
                    At::Again => e.secret_as("sign-password"),
                    _ => e.secret(),
                };
                let typed = e.show(ui, value);
                changed |= typed.changed;
                sent |= typed.sent;
                typed.changed
            };
            one(ui, "sign-name", "Name", At::Name, &mut self.name);
            one(ui, "sign-password", "Password", At::Password, &mut self.password);
            if making {
                one(ui, "sign-again", "Password again", At::Again, &mut self.again);
                if one(ui, "sign-email", "Email, if you want", At::Email, &mut self.email) {
                    self.meant = address::meant(&self.email);
                }
                if hint(ui, &mut self.email, &mut self.meant) {
                    self.wrong = None;
                }
            } else {
                row().margin_top(-8.0).show(ui, |ui| {
                    if link(ui, "Forgot password?", TEXT) {
                        came = Some(Came::Forgot);
                    }
                });
            }
            row().gap(14.0).margin_top(6.0).show(ui, |ui| {
                let (main, other) = if making { ("Register", "Sign in") } else { ("Sign in", "Register") };
                let go = slab(main).key("main").tone(Tone::Yellow).style(LABEL_L).center().min_height(62.0);
                sent |= go.expand(1.0).busy(self.asked.is_some()).show(ui).clicked;
                let turn = slab(other).key("other").center().min_height(62.0).min_width(140.0);
                if turn.off(self.busy()).show(ui).clicked {
                    self.making = !making;
                    self.wrong = None;
                }
            });
        });
        if guest {
            col().gap(18.0).margin_top(8.0).align(Align::Start).show(ui, |ui| {
                let one = slab("Play as guest").sym(symbols::ROBOT).busy(self.guest.is_some());
                if one.off(self.asked.is_some()).show(ui).clicked && !self.busy() {
                    self.guest = Some(cx.desk.be_guest(""));
                }
                note(ui, cx, making);
            });
        }
        if changed {
            self.wrong = None;
        }
        if sent {
            self.send(cx);
        }
        if !self.begun {
            self.begun = true;
            ui.focus(place(At::Name).expect("the name has a field"));
        }
        // After an error the cursor goes where it is about.
        if self.wrong != before
            && let Some(id) = self.wrong.and_then(|w| place(w.0))
        {
            ui.focus(id);
        }
        came
    }
}

/// "Did you mean …?" True: that was it.
pub fn hint(ui: &mut Ui, email: &mut String, meant: &mut Option<String>) -> bool {
    let Some(better) = meant.as_deref() else { return false };
    let words = format!("Did you mean {better}?");
    let mut yes = false;
    let at = row().margin_top(-4.0);
    at.show(ui, |ui| yes = slab(&words).small().min_height(38.0).show(ui).clicked);
    if yes {
        *email = meant.take().unwrap_or_default();
        ui.again();
    }
    yes
}

/// What the server keeps of somebody new, and where that is written down.
pub fn note(ui: &mut Ui, cx: &mut Cx, whole: bool) {
    if whole {
        let all = "We store your name, IP address, items, stats, weekly runs and a cookie.";
        kit::on_picture(all, TEXT).max_lines(4).margin_bottom(4.0).show(ui);
    }
    if link(ui, "Privacy", TEXT) {
        let page = format!("{}/privacy", cx.desk.site());
        cx.ask(Ask::Browse(page));
    }
}
