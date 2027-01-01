//! A duel with a friend, unrated: we ask, they have a minute, and a yes puts both into a private one.
//! `src/game/friend-duel.ts`.

use ig_shell::{Ask, Cx};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub id: String,
    pub name: String,
    /// By the server's clock.
    pub until: f64,
    /// How long that was when it came, in milliseconds.
    pub whole: f64,
}

impl Question {
    pub fn seconds(&self, clock: f64) -> u32 {
        ((self.until - clock) / 1000.0).ceil().max(0.0) as u32
    }
}

#[derive(Default)]
pub struct Duel {
    /// For this friend's answer we wait.
    pub waiting: Option<Question>,
    /// Friends who ask us, the oldest first.
    pub asked: Vec<Question>,
}

/// Nobody answers for the server if it does not: gone two seconds after its time.
const LATE: f64 = 2000.0;

impl Duel {
    pub fn ask(&mut self, cx: &mut Cx, name: &str) {
        cx.ask(Ask::Say(json!({ "type": "duel-ask", "name": name })));
    }

    pub fn cancel(&mut self, cx: &mut Cx) {
        cx.ask(Ask::Say(json!({ "type": "duel-cancel" })));
        self.waiting = None;
    }

    pub fn reply(&mut self, cx: &mut Cx, id: &str, yes: bool) {
        cx.ask(Ask::Say(json!({ "type": "duel-reply", "id": id, "yes": yes })));
        if !yes {
            self.asked.retain(|q| q.id != id);
        }
    }

    pub fn step(&mut self, cx: &mut Cx) {
        let here = |q: &Question| q.until + LATE > cx.clock;
        self.asked.retain(here);
        self.waiting.take_if(|q| !here(q));
    }

    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) -> bool {
        let text = |key: &str| message.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        let until = message.get("until").and_then(Value::as_f64).unwrap_or(0.0);
        let one = || Question { id: text("id"), name: text("name"), until, whole: (until - cx.clock).max(1.0) };
        match kind {
            "duel-waiting" => self.waiting = Some(one()),
            "duel-asked" => {
                let one = one();
                // The server says it again to whoever comes back to the menu.
                if self.asked.iter().all(|q| q.id != one.id) {
                    self.asked.push(one);
                    cx.sound("matchOn");
                }
            }
            "duel-answer" => {
                let (id, why, room) = (text("id"), text("why"), text("roomId"));
                self.asked.retain(|q| q.id != id);
                let ours = self.waiting.as_ref().is_some_and(|q| q.id == id);
                if ours || why == "often" {
                    // A question too many leaves the one before it as it is.
                    if why != "often" {
                        self.waiting = None;
                    }
                    let words = match why.as_str() {
                        "" => "",
                        "no" => "Not now",
                        "late" => "No answer",
                        "often" => "Slow down",
                        _ => "The duel is off",
                    };
                    if !words.is_empty() {
                        cx.ask(Ask::Tell(words.into()));
                    }
                }
                if !room.is_empty() {
                    cx.ask(Ask::Join(room));
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_desk::Desk;
    use ig_shell::{Keep, Lobby};

    /// What a message makes the game do.
    fn hear(duel: &mut Duel, clock: f64, message: Value) -> Vec<Ask> {
        let (mut asks, mut dolls) = (Vec::new(), Vec::new());
        let (mut desk, keep, lobby) = (Desk::pretend(Default::default()), Keep(None), Lobby::default());
        let (calm, fine, online, name) = (false, true, true, "pal");
        let (asks_, dolls) = (&mut asks, &mut dolls);
        let mut cx = Cx {
            desk: &mut desk,
            asks: asks_,
            dolls,
            keep: &keep,
            now: 0.0,
            clock,
            calm,
            fine,
            online,
            name,
            lobby: &lobby,
        };
        let kind = message["type"].as_str().unwrap().to_owned();
        assert!(duel.heard(&kind, &message, &mut cx));
        duel.step(&mut cx);
        asks
    }

    #[test]
    fn a_question_stands_until_it_is_answered_or_its_time_is_over() {
        let mut duel = Duel::default();
        let asked = |id: &str, until: f64| json!({ "type": "duel-asked", "id": id, "name": "tester", "until": until });
        hear(&mut duel, 1000.0, asked("a", 31_000.0));
        hear(&mut duel, 2000.0, asked("b", 32_000.0));
        assert_eq!((duel.asked[0].id.as_str(), duel.asked[0].seconds(1500.0)), ("a", 30));
        hear(&mut duel, 3000.0, json!({ "type": "duel-answer", "id": "a", "why": "gone" }));
        assert_eq!(duel.asked.len(), 1, "they took it back");
        hear(&mut duel, 34_500.0, json!({ "type": "duel-answer", "id": "x", "why": "late" }));
        assert!(duel.asked.is_empty(), "nobody heard the end of it");
    }

    #[test]
    fn a_yes_leads_both_into_their_match_and_a_no_says_so() {
        let mut duel = Duel::default();
        let waiting = json!({ "type": "duel-waiting", "id": "q", "name": "pal", "until": 31_000.0 });
        hear(&mut duel, 1000.0, waiting.clone());
        let often = hear(&mut duel, 1500.0, json!({ "type": "duel-answer", "id": "", "why": "often" }));
        assert_eq!(often, [Ask::Tell("Slow down".into())]);
        assert!(duel.waiting.is_some(), "the first question still stands");
        let yes = hear(&mut duel, 2000.0, json!({ "type": "duel-answer", "id": "q", "roomId": "AB12" }));
        assert_eq!((yes, duel.waiting.is_none()), (vec![Ask::Join("AB12".into())], true));
        hear(&mut duel, 3000.0, waiting);
        let no = hear(&mut duel, 4000.0, json!({ "type": "duel-answer", "id": "q", "why": "no" }));
        assert_eq!(no, [Ask::Tell("Not now".into())]);
    }
}
