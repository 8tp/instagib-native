//! A lost password: a name or an address, then a mail with a link. Whoever has no address on the
//! account, and a server that cannot send mail, get somebody to write to. `ForgotPassword.tsx`.

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket};
use ig_shell::kit::{self, LABEL_L, TEXT, Tone, slab};
use ig_shell::{Ask, Cx};
use serde::Deserialize;
use serde_json::{Value, json};

use super::says;
use crate::parts::{entry, link};

const PATH: &str = "/auth/forgot";
/// Until the server has said.
const SUPPORT: &str = "support@instagib.win";

#[derive(Deserialize)]
struct Ready {
    mail: bool,
    support: String,
}

#[derive(Default)]
pub struct Forgot {
    who: String,
    asked: Option<Ticket>,
    wrong: Option<&'static str>,
    sent: bool,
    no_mail: bool,
    begun: bool,
}

impl Forgot {
    pub fn of(name: &str) -> Forgot {
        Forgot { who: name.into(), ..Forgot::default() }
    }

    pub fn title(&self) -> &'static str {
        if self.sent { "Check your email" } else { "Forgot password?" }
    }

    fn send(&mut self, cx: &mut Cx) {
        let who = self.who.trim();
        if who.is_empty() {
            self.wrong = Some("Name or email");
        } else if self.asked.is_none() {
            self.asked = Some(cx.desk.send::<Value>(Method::Post, PATH, &json!({ "who": who })));
        }
    }

    /// True: back to signing in.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) -> bool {
        let ready = cx.desk.get::<Ready>(PATH).now;
        let mail = ready.as_ref().is_none_or(|r| r.mail) && !self.no_mail;
        let support = ready.as_ref().map_or(SUPPORT, |r| r.support.as_str());
        if let Some(said) = self.asked.and_then(|t| cx.desk.answer::<Value>(t)) {
            self.asked = None;
            match said {
                Ok(_) => self.sent = true,
                Err(why) => {
                    self.wrong = says::forgot(&why);
                    self.no_mail = self.wrong.is_none();
                }
            }
        }
        let big = |word: &'static str| slab(word).style(LABEL_L).center().min_height(62.0).expand(1.0);
        let mut back = false;
        if self.sent || !mail {
            if self.sent {
                kit::on_picture("The link in it opens on the website.", TEXT).show(ui);
            }
            row().gap(6.0).show(ui, |ui| {
                kit::on_picture(if self.sent { "Nothing there?" } else { "Write to" }, TEXT).show(ui);
                if link(ui, support, TEXT) {
                    cx.ask(Ask::Copy(support.into()));
                    cx.ask(Ask::Tell("Copied".into()));
                }
            });
            let one = big("Back").key("back").tone(Tone::Yellow);
            row().margin_top(6.0).show(ui, |ui| back = one.show(ui).clicked);
            return back;
        }
        let who = entry("forgot", "Name or email").beside().height(54.0).most(254).wrong(self.wrong);
        if !self.begun {
            self.begun = true;
            ui.focus(who.id());
        }
        let typed = who.show(ui, &mut self.who);
        if typed.changed {
            self.wrong = None;
        }
        row().gap(14.0).margin_top(6.0).show(ui, |ui| {
            let go = big("Send link").key("send").tone(Tone::Yellow).busy(self.asked.is_some());
            if go.show(ui).clicked || typed.sent {
                self.send(cx);
            }
            back = slab("Back").key("back").center().min_height(62.0).show(ui).clicked;
        });
        back
    }
}
