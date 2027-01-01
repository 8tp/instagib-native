//! A bug or an idea, to the people who make the game. `src/screens/live/Feedback.tsx`.

use aim_ui::prelude::*;
use ig_desk::{Method, Ticket, Trouble};
use ig_shell::Cx;
use ig_shell::kit::{self, LABEL, Tone, slab};
use serde_json::{Value, json};

use crate::parts::{self, entry};

/// What it is: the server's word and ours.
const KINDS: [(&str, &str); 3] = [("bug", "Bug"), ("feature", "Idea"), ("general", "Other")];
/// The server's own rules (`server/feedback.ts`): the least and the most of a title and of the words.
const TITLE: [usize; 2] = [3, 120];
const WORDS: [usize; 2] = [10, 4000];

/// It keeps what was written until it is sent, for a press beside the sheet closes it, or until somebody
/// else is here.
#[derive(Default)]
pub struct Feedback {
    open: bool,
    /// Begun anew: the cursor goes to the first field.
    new: bool,
    kind: usize,
    title: String,
    words: String,
    wrong: Option<&'static str>,
    /// Send was pressed, so what is missing is said.
    tried: bool,
    asked: Option<Ticket>,
    sent: bool,
}

fn why_not(why: &Trouble) -> &'static str {
    match why.error.as_str() {
        _ if why.no_line() => "No connection. Try again.",
        "rate_limited" => "Too many at once. Try again later.",
        _ => "That didn’t work. Try again.",
    }
}

/// As long as the server counts it: without the spaces around it, in JavaScript's letters.
fn long(s: &str) -> usize {
    s.trim().encode_utf16().count()
}

/// What is missing before it can go: in the title, and in the words.
fn missing(title: &str, words: &str) -> [Option<&'static str>; 2] {
    let is = |s: &str, [least, most]: [usize; 2], says| match long(s) {
        n if n < least => Some(says),
        n if n > most => Some("A little less"),
        _ => None,
    };
    [is(title, TITLE, "A few words"), is(words, WORDS, "A little more")]
}

impl Feedback {
    pub fn open(&mut self) {
        (self.open, self.new) = (true, true);
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if let Some(said) = self.asked.and_then(|t| cx.desk.answer::<Value>(t)) {
            self.asked = None;
            match said {
                Ok(_) => *self = Feedback { open: self.open, sent: self.open, ..Feedback::default() },
                Err(why) => {
                    cx.sound("uiError");
                    self.wrong = Some(why_not(&why));
                }
            }
        }
        if !self.open {
            return;
        }
        let over = if self.sent { self.thanks(ui) } else { self.write(ui, cx) };
        if over {
            (self.open, self.sent, self.tried, self.wrong) = Default::default();
            ui.again();
        }
    }

    fn thanks(&mut self, ui: &mut Ui) -> bool {
        let mut done = false;
        let closed = parts::sheet(ui, "feedback-thanks", 620.0, 26.0, |ui| {
            parts::title(ui, "Thanks!", 52.0);
            row().show(ui, |ui| done = slab("Done").tone(Tone::Yellow).show(ui).clicked);
        });
        done || closed
    }

    /// True: it is closed.
    fn write(&mut self, ui: &mut Ui, cx: &mut Cx) -> bool {
        let busy = self.asked.is_some();
        let missing = missing(&self.title, &self.words);
        let says = missing.map(|m| m.filter(|_| self.tried));
        let (mut send, mut no) = (false, false);
        let title = entry("feedback-title", "Title").most(TITLE[1]).wrong(says[0]).beside();
        if std::mem::take(&mut self.new) {
            ui.focus(title.id());
        }
        let closed = parts::sheet(ui, "feedback", 720.0, 22.0, |ui| {
            parts::title(ui, "Feedback", 52.0);
            kit::pick(ui, &mut self.kind, &[0, 1, 2].map(|i| (i, None, KINDS[i].1)));
            send |= title.show(ui, &mut self.title).sent;
            let asks = if self.kind == 0 { "What happened?" } else { "Tell us" };
            let words = entry("feedback-words", asks).most(WORDS[1]).lines(6).wrong(says[1]).beside();
            send |= words.show(ui, &mut self.words).sent;
            if let Some(wrong) = self.wrong {
                kit::on_picture(wrong, LABEL).color(parts::WRONG).show(ui);
            }
            row().gap(14.0).show(ui, |ui| {
                send |= slab("Send").tone(Tone::Yellow).busy(busy).show(ui).clicked;
                no = slab("Cancel").show(ui).clicked;
            });
        });
        if send && !busy {
            self.tried = true;
            self.wrong = None;
            if missing == [None; 2] {
                let body = json!({
                    "type": KINDS[self.kind].0, "title": self.title.trim(), "body": self.words.trim(), "name": cx.name,
                });
                self.asked = Some(cx.desk.send::<Value>(Method::Post, "/feedback", &body));
            }
            ui.again();
        }
        no || closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_server_would_turn_down_is_said_before_it_goes() {
        assert_eq!(missing("  ab ", "  too few "), [Some("A few words"), Some("A little more")]);
        assert_eq!(missing("The hill", "It stood still for a whole minute."), [None; 2]);
        assert_eq!(missing(&"🎯".repeat(61), &"x".repeat(4001)), [Some("A little less"); 2]);
    }
}
