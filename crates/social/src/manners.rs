//! "Report Kettle": four reasons, one press, thanks. And what somebody who may not write or play is
//! told: until when, why, and whom to write to. `src/screens/live/Manners.tsx`.

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket, Trouble};
use ig_shell::kit::{self, CONTROL, MID, Symbol, Tone, slab, symbols};
use ig_shell::{Ask, Cx};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::parts::{self, link};
use ig_shell::when;

const SUPPORT: &str = "support@instagib.win";
const REASONS: [(&str, &str, Symbol); 4] = [
    ("cheating", "Cheating", symbols::TARGET),
    ("name", "Name", symbols::NAME),
    ("chat", "Chat", symbols::CHAT),
    ("leaving", "Leaving or stalling", symbols::LEAVE),
];
/// How long the thanks stand there.
const THANKS: f64 = 1.0;

/// What somebody may not do for now.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Stop {
    /// By the server's clock; 0 is for good.
    #[serde(default)]
    pub until: f64,
    pub reason: String,
}

impl Stop {
    /// As it stands in a message: there its reason is called `why`.
    pub fn said(message: &Value) -> Option<Stop> {
        let until = message.get("until").and_then(Value::as_f64).unwrap_or(0.0);
        Some(Stop { until, reason: message.get("why")?.as_str()?.into() })
    }

    pub fn holds(&self, clock: f64) -> bool {
        self.until == 0.0 || self.until > clock
    }

    fn about(&self) -> &'static str {
        match self.reason.as_str() {
            "cheating" => "cheating",
            "name" => "your name",
            "chat" => "what you wrote in chat",
            "leaving" => "leaving or stalling matches",
            "matches" => "arranged matches",
            _ => "breaking the rules",
        }
    }

    fn words(&self, clock: f64) -> String {
        let until = match self.until {
            0.0 => "For good".to_owned(),
            at => format!("Until {}", when::until(at, clock)),
        };
        format!("{until}, because of {}.", self.about())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Muted,
    Suspended,
}

enum Question {
    Report { name: String, reason: Option<&'static str>, asked: Option<Ticket>, thanks: Option<f64> },
    Stopped(What, Stop),
}

/// At most one of them at a time, over whatever page there is.
#[derive(Default)]
pub struct Manners(Option<Question>);

fn why_not(why: &Trouble) -> &'static str {
    match why.error.as_str() {
        _ if why.no_line() => "No connection",
        "limit" => "Enough reports for today",
        "gone" => "They are gone",
        _ => "Not sent",
    }
}

impl Manners {
    pub fn report(&mut self, name: &str) {
        self.0 = Some(Question::Report { name: name.into(), reason: None, asked: None, thanks: None });
    }

    pub fn tell(&mut self, what: What, stop: Stop) {
        self.0 = Some(Question::Stopped(what, stop));
    }

    /// What the server answers to a line of chat it does not take.
    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) -> bool {
        if kind != "chat-rejected" {
            return false;
        }
        match Stop::said(message) {
            Some(stop) => self.tell(What::Muted, stop),
            None => {
                let words = match message.get("reason").and_then(Value::as_str) {
                    Some("rate") => "Slow down",
                    Some("account") => "Sign in to chat",
                    _ => "Not sent",
                };
                cx.sound("uiError");
                cx.ask(Ask::Tell(words.into()));
            }
        }
        true
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let over = match &mut self.0 {
            None => false,
            Some(Question::Stopped(what, stop)) => stopped(ui, cx, *what, stop),
            Some(Question::Report { name, reason, asked, thanks }) => report(ui, cx, name, reason, asked, thanks),
        };
        if over {
            self.0 = None;
            ui.again();
        }
    }
}

fn report(
    ui: &mut Ui,
    cx: &mut Cx,
    name: &str,
    reason: &mut Option<&'static str>,
    asked: &mut Option<Ticket>,
    thanks: &mut Option<f64>,
) -> bool {
    if let Some(said) = asked.and_then(|t| cx.desk.answer::<Value>(t)) {
        *asked = None;
        match said {
            Ok(_) => {
                cx.sound("equip");
                *thanks = Some(cx.now + THANKS);
            }
            Err(why) => {
                cx.sound("uiError");
                cx.ask(Ask::Tell(why_not(&why).into()));
                return true;
            }
        }
    }
    if let Some(until) = *thanks {
        if cx.now >= until {
            return true;
        }
        ui.wake_at(ui.now() + until - cx.now);
    }
    let mut over = false;
    let closed = parts::sheet(ui, "report", 620.0, 26.0, |ui| {
        // It stays where it is when the reasons go.
        col().min_height(370.0).gap(26.0).show(ui, |ui| {
            if thanks.is_some() {
                parts::title(ui, "Thanks", 52.0);
                row().gap(16.0).show(ui, |ui| {
                    let way = Transition { scale: 2.2, ..Transition::fade(220.0) };
                    row().enter(way).show(ui, |ui| icon(symbols::CHECK.0[0], 52.0).color(kit::YELLOW).show(ui));
                    kit::on_picture("We'll look at it.", MID).show(ui);
                });
                return;
            }
            parts::title(ui, &format!("Report {name}"), 52.0);
            for pair in REASONS.chunks(2) {
                row().key(pair[0].0).gap(14.0).margin_bottom(-6.0).show(ui, |ui| {
                    for (id, word, symbol) in pair {
                        let chosen = *reason == Some(id);
                        let tone = if chosen { Tone::Yellow } else { Tone::Plum };
                        let one = slab(word).key(id).sym(*symbol).tone(tone).min_height(76.0).width(303.0);
                        if one.off(reason.is_some() && !chosen).show(ui).clicked && reason.is_none() {
                            *reason = Some(id);
                            let body = json!({ "name": name, "reason": id });
                            *asked = Some(cx.desk.send::<Value>(Method::Post, "/report", &body));
                        }
                    }
                });
            }
            row().margin_top(6.0).show(ui, |ui| over = slab("Cancel").show(ui).clicked);
        });
    });
    over || closed
}

fn stopped(ui: &mut Ui, cx: &mut Cx, what: What, stop: &Stop) -> bool {
    let mut ok = false;
    let (title, still) = match what {
        What::Suspended => ("Suspended", "Practice and bots still work."),
        What::Muted => ("Muted", "You can play, but not write in chat."),
    };
    let closed = parts::sheet(ui, "stopped", 620.0, 26.0, |ui| {
        parts::title(ui, title, 52.0);
        kit::on_picture(&stop.words(cx.clock), MID).max_lines(4).show(ui);
        kit::on_picture(still, CONTROL).max_lines(3).show(ui);
        row().gap(6.0).show(ui, |ui| {
            kit::on_picture("Did we get it wrong?", CONTROL).show(ui);
            if link(ui, SUPPORT, CONTROL) {
                cx.ask(Ask::Copy(SUPPORT.into()));
                cx.ask(Ask::Tell("Copied".into()));
            }
        });
        row().show(ui, |ui| ok = slab("OK").tone(Tone::Paper).show(ui).clicked);
    });
    ok || closed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_says_why_and_holds_for_as_long_as_it_says() {
        let muted = json!({ "type": "chat-rejected", "reason": "muted", "until": 0, "why": "chat" });
        let muted = Stop::said(&muted).expect("with a reason of staff");
        assert_eq!(muted.words(5.0), "For good, because of what you wrote in chat.");
        assert!(muted.holds(1e15));
        assert_eq!(Stop::said(&json!({ "type": "chat-rejected", "reason": "rate" })), None, "only too fast");
        let standing: Stop = serde_json::from_value(json!({ "until": 1000.0, "reason": "leaving" })).unwrap();
        assert!(standing.holds(999.0) && !standing.holds(1000.0));
    }
}
