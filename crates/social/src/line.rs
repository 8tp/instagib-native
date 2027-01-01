//! What the game's line says to everybody: who is here, the chat of the menu, and the one line for
//! right now. `use-lobby.ts`, `now-line.ts`.

use std::collections::VecDeque;

use serde::Deserialize;
use serde_json::Value;

/// Lines of chat that are kept.
const MOST: usize = 120;
/// Somebody going into a match drops one line before the other opens: a number that falls waits
/// this long, in seconds.
const DIP: f64 = 1.0;
/// After a new line the old words have to be said again within a second.
const AGAIN: f64 = 1.0;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Person {
    pub name: String,
    pub in_match: bool,
    pub admin: bool,
    pub verified: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Presence {
    pub online: u32,
    pub guests: u32,
    pub players: Vec<Person>,
    /// In the Drive-in. None: it is closed.
    pub hub: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Said {
    pub id: u64,
    pub name: String,
    pub text: String,
    pub guest: bool,
}

#[derive(Default)]
pub struct Line {
    pub presence: Option<Presence>,
    /// Fewer people, shown from then on.
    fewer: Option<(f64, Presence)>,
    pub chat: VecDeque<Said>,
    /// Goes up with every line of chat.
    pub said: u32,
    /// We look for a ranked match since then, by the server's clock.
    pub ranked: Option<f64>,
    /// From us to everybody who is here, and until when.
    now: Option<(String, f64)>,
}

fn read<T: for<'a> Deserialize<'a>>(from: &Value) -> Option<T> {
    T::deserialize(from).ok()
}

impl Line {
    /// True if the message was one of these. `now`: seconds.
    pub fn heard(&mut self, kind: &str, message: &Value, now: f64) -> bool {
        match kind {
            "presence" => {
                let Some(p) = read::<Presence>(message) else { return true };
                if self.presence.as_ref().is_none_or(|old| p.online >= old.online) {
                    (self.presence, self.fewer) = (Some(p), None);
                } else {
                    self.fewer = Some((now + DIP, p));
                }
            }
            "chat-history" => {
                let all = message.get("messages").and_then(read::<Vec<Said>>).unwrap_or_default();
                self.chat = all.into_iter().collect();
                self.trim();
            }
            "chat" => {
                self.chat.extend(read::<Said>(message));
                self.trim();
            }
            "ranked-status" => {
                let searching = message.get("state").and_then(Value::as_str) == Some("searching");
                self.ranked = message.get("since").and_then(Value::as_f64).filter(|_| searching);
            }
            "now" => {
                let left = message.get("left").and_then(Value::as_f64).unwrap_or(0.0);
                let text = message.get("text").and_then(Value::as_str).unwrap_or_default();
                self.now = (left > 0.0 && !text.is_empty()).then(|| (text.to_owned(), now + left / 1000.0));
            }
            // A new line says it again at once, unless it no longer holds.
            "welcome" => {
                if let Some((_, until)) = &mut self.now {
                    *until = until.min(now + AGAIN);
                }
                self.ranked = None;
                return false;
            }
            _ => return false,
        }
        true
    }

    fn trim(&mut self) {
        self.said += 1;
        let over = self.chat.len().saturating_sub(MOST);
        self.chat.drain(..over);
    }

    pub fn step(&mut self, now: f64) {
        if self.now.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.now = None;
        }
        if let Some((_, p)) = self.fewer.take_if(|(from, _)| *from <= now) {
            self.presence = Some(p);
        }
    }

    pub fn now(&self) -> Option<&str> {
        self.now.as_ref().map(|(text, _)| text.as_str())
    }

    /// Everybody here, if that is known.
    pub fn online(&self) -> Option<u32> {
        self.presence.as_ref().map(|p| p.online)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_number_that_falls_waits_a_moment() {
        let mut line = Line::default();
        let say = |line: &mut Line, n: u32, now| {
            line.heard("presence", &json!({ "type": "presence", "online": n, "guests": 1, "players": [] }), now);
            line.step(now);
            line.online()
        };
        assert_eq!(say(&mut line, 5, 0.0), Some(5));
        assert_eq!(say(&mut line, 4, 1.0), Some(5), "somebody may only be changing lines");
        assert_eq!(say(&mut line, 5, 1.5), Some(5));
        line.step(9.0);
        assert_eq!(line.online(), Some(5), "they came back");
        assert_eq!(say(&mut line, 3, 10.0), Some(5));
        line.step(11.0);
        assert_eq!(line.online(), Some(3));
    }

    #[test]
    fn the_line_for_right_now_goes_by_itself_or_when_it_no_longer_holds() {
        let mut line = Line::default();
        let message = json!({ "type": "now", "text": "Update in 5 minutes", "left": 60_000 });
        assert!(line.heard("now", &message, 0.0));
        line.step(59.0);
        assert_eq!(line.now(), Some("Update in 5 minutes"));
        line.heard("welcome", &json!({}), 59.0 - 30.0);
        line.step(31.0);
        assert_eq!(line.now(), None, "nobody said it again");
        line.heard("now", &message, 31.0);
        line.heard("now", &json!({ "text": "", "left": 0 }), 32.0);
        assert_eq!(line.now(), None);
    }

    #[test]
    fn the_chat_keeps_what_came_last() {
        let mut line = Line::default();
        let one = |id: u64| json!({ "type": "chat", "id": id, "name": "pal", "text": "hi", "ts": 1, "guest": false });
        line.heard("chat-history", &json!({ "messages": [one(1), one(2)] }), 0.0);
        for id in 3..200 {
            line.heard("chat", &one(id), 0.0);
        }
        assert_eq!((line.chat.len(), line.chat.back().map(|s| s.id)), (MOST, Some(199)));
    }
}
