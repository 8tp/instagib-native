//! Where we stand with ranked, whatever is on the screen: looking, an opponent found, Ready pressed,
//! once more against the same. `src/game/ranked-line.ts`. All times are the server's.

use ig_items::Loadout;
use ig_shell::{Ask, Cx};
use serde::Deserialize;
use serde_json::{Value, json};

/// Both are ready: this long it can be seen where it will be.
const GOING: f64 = 800.0;
/// "Nobody else" isn't the first thing to hear.
const SAY_AFTER: f64 = 4000.0;
/// The server waits a moment longer for a Ready than it says. After this nothing comes any more.
const LATE: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    You,
    They,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Opponent {
    pub name: String,
    #[serde(default)]
    pub looks: Loadout,
    /// None: still placing.
    pub rating: Option<f64>,
    /// "pad": they aim with one.
    pub aim: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Placing {
    pub n: u32,
    pub of: u32,
}

/// A question to both of us: ready, and where not.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Found {
    pub id: String,
    pub opponent: Opponent,
    pub maps: Vec<String>,
    /// How much it counts: the same two again count less and less.
    pub counts: f64,
    /// It is one of our first matches.
    pub placement: Option<Placing>,
    pub until: f64,
    #[serde(rename = "rematch", default)]
    pub again: bool,
    /// Pressed Ready.
    #[serde(skip)]
    pub you: bool,
    #[serde(skip)]
    pub they: bool,
    /// The map we do not want.
    #[serde(skip)]
    pub strike: Option<String>,
    /// How long there was to answer when it came, in milliseconds.
    #[serde(skip)]
    pub whole: f64,
    /// It came while the mouse was caught: it stays a small one.
    #[serde(skip)]
    pub small: bool,
}

impl Found {
    pub fn seconds(&self, clock: f64) -> u32 {
        ((self.until - clock) / 1000.0).ceil().max(0.0) as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    pub since: f64,
    alone: bool,
}

impl Search {
    /// Nobody else has been looking for some minutes.
    pub fn alone(&self, clock: f64) -> bool {
        self.alone && clock - self.since > SAY_AFTER
    }
}

/// Into this match, a moment from now.
#[derive(Clone, Debug, PartialEq)]
pub struct Going {
    room: String,
    pub map: String,
    at: f64,
}

#[derive(Default)]
pub struct RankedLine {
    /// Still set while an opponent is found.
    pub searching: Option<Search>,
    pub found: Option<Found>,
    /// On the page after a ranked match: the same two again. With a side it isn't happening, and that is
    /// who did not want it.
    pub rematch: Option<(Found, Option<Side>)>,
    pub going: Option<Going>,
    /// Not ready twice in a row: from when on we can look again.
    pub again: Option<f64>,
    wants: bool,
    /// Cancelled while there was no line: said on the next.
    unsaid: bool,
    up: bool,
    /// The page itself has a button that says how long we have been looking.
    pub said: bool,
    /// A match is on the screen, and it has the mouse.
    pub caught: bool,
}

impl RankedLine {
    pub fn join(&mut self, cx: &mut Cx) {
        // The match is made already: looking for another one would be leaving it.
        if self.going.is_some() || self.again.is_some_and(|a| a > cx.clock) {
            return;
        }
        (self.wants, self.unsaid) = (true, false);
        (self.rematch, self.again) = (None, None);
        // Otherwise it is said as soon as there is a line.
        if self.up {
            say_queue(cx);
        }
    }

    pub fn cancel(&mut self, cx: &mut Cx) {
        if self.going.is_some() {
            return; // too late, the other is on the way
        }
        (self.wants, self.unsaid) = (false, !self.up);
        if self.up {
            cx.ask(Ask::Say(json!({ "type": "ranked-cancel" })));
        }
        (self.searching, self.found, self.rematch) = (None, None, None);
    }

    /// From the first press until we are in, or nobody waits for us.
    pub fn is_promised(&self) -> bool {
        let again = self.rematch.as_ref().is_some_and(|(_, off)| off.is_none());
        self.wants || again || self.searching.is_some() || self.found.is_some() || self.going.is_some()
    }

    /// The question that is up.
    fn asked(&mut self) -> Option<&mut Found> {
        if let Some(found) = &mut self.found {
            return Some(found);
        }
        self.rematch.as_mut().filter(|(_, off)| off.is_none()).map(|(f, _)| f)
    }

    /// The map we do not want, and the same again takes it back. After Ready, too.
    pub fn strike(&mut self, cx: &mut Cx, nth: usize) {
        if self.going.is_some() {
            return;
        }
        let Some(f) = self.asked() else { return };
        let Some(map) = f.maps.get(nth) else { return };
        f.strike = if f.strike.as_ref() == Some(map) { None } else { Some(map.clone()) };
        if f.you {
            self.ready(cx);
        }
    }

    pub fn ready(&mut self, cx: &mut Cx) {
        if self.going.is_some() {
            return;
        }
        let Some(f) = self.asked() else { return };
        f.you = true;
        let mut ask = json!({ "type": "ranked-ready", "id": f.id });
        if let Some(map) = &f.strike {
            ask["strike"] = json!(map);
        }
        cx.ask(Ask::Say(ask));
    }

    /// Off the page after the match, or cut off: that room is over.
    pub fn parted(&mut self) {
        if self.going.is_none() {
            self.rematch = None;
        }
    }

    pub fn step(&mut self, cx: &mut Cx) {
        if self.up != cx.online {
            self.up = cx.online;
            if !self.up {
                self.parted();
            } else if self.wants {
                say_queue(cx);
            } else if std::mem::take(&mut self.unsaid) {
                cx.ask(Ask::Say(json!({ "type": "ranked-cancel" })));
            }
        }
        if let Some(to) = self.going.take_if(|g| cx.clock >= g.at) {
            self.go(cx, to.room);
        }
        // Without a line nobody says that it is over.
        let gone = |f: &Found| cx.clock > f.until + LATE;
        if self.going.is_none() {
            self.found.take_if(|f| gone(f));
            self.rematch.take_if(|(f, off)| off.is_none() && gone(f));
        }
    }

    fn go(&mut self, cx: &mut Cx, room: String) {
        (self.searching, self.found, self.rematch, self.again) = (None, None, None, None);
        self.going = None;
        // Out of whatever we are in, unless it is this very one.
        cx.ask(Ask::Duel(room));
    }

    /// True: it was one of ours.
    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) -> bool {
        let text = |key: &str| message.get(key).and_then(Value::as_str).unwrap_or_default();
        let number = |key: &str| message.get(key).and_then(Value::as_f64);
        let yes = |key: &str| message.get(key).and_then(Value::as_bool).unwrap_or(false);
        match kind {
            "ranked-status" => {
                self.wants = text("state") == "searching";
                if self.wants {
                    self.searching = Some(Search { since: number("since").unwrap_or(cx.clock), alone: yes("alone") });
                    self.again = None;
                    return true;
                }
                (self.searching, self.found, self.again) = (None, None, number("again"));
                let why = match text("reason") {
                    "account" => "Sign in to play ranked",
                    "in-match" => "You are already in a match",
                    "not-ready" => "You weren’t ready",
                    _ => return true,
                };
                cx.ask(Ask::Tell(why.into()));
            }
            "ranked-found" => self.question(message, cx),
            "ranked-ready" => {
                if let Some(f) = self.asked().filter(|f| f.id == text("id")) {
                    (f.you, f.they) = (yes("you"), yes("they"));
                }
            }
            "ranked-off" => {
                let id = text("id");
                let who = if text("reason") == "they" { Side::They } else { Side::You };
                if let Some((_, off)) = self.rematch.as_mut().filter(|(f, _)| f.id == id) {
                    *off = Some(who);
                } else if let Some(f) = self.found.take_if(|f| f.id == id)
                    && who == Side::They
                {
                    cx.ask(Ask::Tell(format!("{} wasn’t ready", f.opponent.name)));
                }
            }
            "matched" if yes("ranked") => self.matched(text("roomId"), text("mapId"), cx),
            _ => return false,
        }
        true
    }

    fn question(&mut self, message: &Value, cx: &mut Cx) {
        let Ok(mut new) = Found::deserialize(message) else { return };
        new.whole = (new.until - cx.clock).max(1.0);
        new.small = self.caught;
        // Told again, after the line was lost for a moment.
        if let Some(old) = self.asked().filter(|f| f.id == new.id) {
            (new.you, new.they, new.strike) = (old.you, old.they, old.strike.take());
            (new.whole, new.small) = (old.whole, old.small);
        } else if !new.again {
            cx.sound("matchOn");
        }
        (self.found, self.rematch) = if new.again { (None, Some((new, None))) } else { (Some(new), None) };
    }

    /// Into the match, out of whatever is being played. Without a question, as with our own match
    /// again after the line was lost, there is nothing to look at first.
    fn matched(&mut self, room: &str, map: &str, cx: &mut Cx) {
        self.wants = false;
        if room.is_empty() || self.going.as_ref().is_some_and(|g| g.room == room) {
            return;
        }
        let Some(f) = self.asked() else { return self.go(cx, room.into()) };
        (f.you, f.they) = (true, true);
        (self.searching, self.again) = (None, None);
        self.going = Some(Going { room: room.into(), map: map.into(), at: cx.clock + GOING });
    }
}

fn say_queue(cx: &mut Cx) {
    // `ready`: we show the question. Without it the server puts us straight into the match.
    cx.ask(Ask::Say(json!({ "type": "ranked-queue", "ready": true })));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tried::asks;

    fn hear(line: &mut RankedLine, clock: f64, message: Value) -> Vec<Ask> {
        asks(clock, |cx| {
            let kind = message["type"].as_str().unwrap().to_owned();
            assert!(line.heard(&kind, &message, cx), "{kind}");
            line.step(cx);
        })
    }

    fn found(again: bool) -> Value {
        json!({
            "type": "ranked-found", "id": "a", "rematch": again, "opponent": { "name": "pal", "rating": 1290 },
            "maps": ["derrick", "library", "causeway"], "counts": 1, "until": 12_000,
        })
    }

    fn says(asks: &[Ask]) -> Vec<&Value> {
        asks.iter().filter_map(|a| if let Ask::Say(v) = a { Some(v) } else { None }).collect()
    }

    #[test]
    fn from_looking_to_the_match() {
        let mut line = RankedLine::default();
        assert!(!line.is_promised());
        let first = asks(0.0, |cx| {
            line.join(cx);
            line.step(cx);
        });
        assert!(line.is_promised(), "before the server has said anything");
        assert_eq!(says(&first), [&json!({ "type": "ranked-queue", "ready": true })], "once, when there is a line");
        hear(&mut line, 0.0, json!({ "type": "ranked-status", "state": "searching", "since": 0, "alone": true }));
        let search = line.searching.unwrap();
        assert!(!search.alone(3000.0) && search.alone(5000.0));

        hear(&mut line, 2000.0, found(false));
        assert_eq!(line.found.as_ref().map(|f| (f.seconds(2500.0), f.whole)), Some((10, 10_000.0)));
        let ready = asks(3000.0, |cx| {
            line.strike(cx, 1);
            line.ready(cx);
            line.strike(cx, 1);
        });
        let with = json!({ "type": "ranked-ready", "id": "a", "strike": "library" });
        assert_eq!(says(&ready), [&with, &json!({ "type": "ranked-ready", "id": "a" })], "and taken back after Ready");

        // Seen for a moment, and then in, out of the match one is in.
        let on = json!({ "type": "matched", "ranked": true, "roomId": "r1", "mapId": "derrick" });
        assert!(hear(&mut line, 4000.0, on).is_empty());
        assert!(line.searching.is_none() && line.is_promised());
        let late = asks(4100.0, |cx| line.cancel(cx));
        assert!(late.is_empty() && line.going.is_some(), "the other is on the way");
        let go = asks(4900.0, |cx| line.step(cx));
        assert_eq!(go, [Ask::Duel("r1".into())]);
        assert!(line.found.is_none() && line.searching.is_none() && !line.is_promised());
    }

    #[test]
    fn once_it_is_made_nothing_gets_in_the_way_of_a_match() {
        let mut line = RankedLine { up: true, ..RankedLine::default() };
        hear(&mut line, 2000.0, found(true));
        let on = |room: &str| json!({ "type": "matched", "ranked": true, "roomId": room, "mapId": "derrick" });
        hear(&mut line, 3000.0, on("r1"));
        assert!(asks(3100.0, |cx| line.join(cx)).is_empty(), "we are on the way to one");
        // Said twice it is still one match, at the same moment.
        assert!(hear(&mut line, 3500.0, on("r1")).is_empty());
        assert_eq!(asks(3900.0, |cx| line.step(cx)), [Ask::Duel("r1".into())]);
        assert!(asks(9900.0, |cx| line.step(cx)).is_empty());
        // Without a question, as after a lost line, it is at once. And an old timer does not run on.
        hear(&mut line, 2000.0, found(true));
        hear(&mut line, 3000.0, on("r2"));
        line.rematch = None;
        assert_eq!(hear(&mut line, 3100.0, on("r3")), [Ask::Duel("r3".into())]);
        assert!(asks(9000.0, |cx| line.step(cx)).is_empty());
    }

    #[test]
    fn a_question_nobody_answers_goes_away() {
        for again in [false, true] {
            let mut line = RankedLine { up: true, ..RankedLine::default() };
            hear(&mut line, 2000.0, found(again));
            asks(3000.0, |cx| line.ready(cx));
            asks(12_900.0, |cx| line.step(cx));
            assert!(line.asked().is_some() && line.is_promised(), "the server may still say something");
            asks(13_100.0, |cx| line.step(cx));
            assert!(line.asked().is_none() && !line.is_promised());
        }
    }

    #[test]
    fn a_question_told_again_keeps_our_answer() {
        let mut line = RankedLine { caught: true, ..RankedLine::default() };
        hear(&mut line, 2000.0, found(false));
        hear(&mut line, 2500.0, json!({ "type": "ranked-ready", "id": "a", "you": true, "they": false }));
        line.caught = false;
        hear(&mut line, 6000.0, found(false));
        let f = line.found.as_ref().unwrap();
        assert!(f.you && !f.they && f.small && f.whole == 10_000.0);
        let off = hear(&mut line, 7000.0, json!({ "type": "ranked-off", "id": "a", "reason": "they" }));
        assert!(line.found.is_none() && off.contains(&Ask::Tell("pal wasn’t ready".into())));
    }

    #[test]
    fn who_was_not_ready_waits_and_a_rematch_says_who_did_not_want_it() {
        let mut line = RankedLine::default();
        let late = json!({ "type": "ranked-status", "state": "idle", "reason": "not-ready", "again": 30_000 });
        assert!(hear(&mut line, 0.0, late).contains(&Ask::Tell("You weren’t ready".into())));
        assert!(asks(29_000.0, |cx| line.join(cx)).is_empty());
        assert_eq!(asks(31_000.0, |cx| line.join(cx)).len(), 1);

        hear(&mut line, 2000.0, found(true));
        assert!(line.found.is_none() && line.rematch.is_some());
        hear(&mut line, 3000.0, json!({ "type": "ranked-off", "id": "a", "reason": "they" }));
        assert_eq!(line.rematch.as_ref().unwrap().1, Some(Side::They));
        assert!(asks(4000.0, |cx| line.ready(cx)).is_empty(), "nothing is asked any more");
        line.parted();
        assert!(line.rematch.is_none());
    }
}
