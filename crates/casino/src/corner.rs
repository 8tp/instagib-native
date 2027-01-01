//! The corner with the machines, as far as we need it: whether it is open, who sits where, and the
//! jackpots. `src/game/hub/corner.ts` and the messages in `docs/hub.md`, "The corner".

use std::collections::HashMap;

use serde::Deserialize;
use serde_json::Value;

use crate::book::tables;
use crate::wire::Game;
use crate::words::Gate;

#[derive(Debug, Deserialize)]
struct Seat {
    seat: usize,
    who: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Person {
    id: String,
    name: String,
    #[serde(default)]
    guest: bool,
}

/// On arriving all of it; after that only what is new.
#[derive(Debug, Deserialize)]
struct News {
    open: Option<bool>,
    seats: Option<Vec<Seat>>,
    pots: Option<HashMap<String, i64>>,
}

#[derive(Debug, Default)]
pub struct Corner {
    open: bool,
    /// Who sits there, by the seat's number in `casino.seats` of content.json.
    seats: HashMap<usize, String>,
    pub pots: HashMap<Game, i64>,
    /// Our own connection.
    me: String,
    pub gate: Option<Gate>,
}

impl Corner {
    /// `name`: of our account. True: it was about this.
    pub fn hear(&mut self, kind: &str, m: &Value, name: Option<&str>) -> bool {
        match kind {
            // The line has come up, as the one it was or as somebody new.
            "welcome" => {
                let me = m.get("clientId").and_then(Value::as_str).unwrap_or_default();
                *self = Corner { me: me.to_owned(), ..Corner::default() };
            }
            // Into the Drive-in, or away from it into a match.
            "joined" => {
                let gate = m.pointer("/hub/gate").and_then(|g| Gate::deserialize(g).ok());
                *self = Corner { me: std::mem::take(&mut self.me), gate, ..Corner::default() };
            }
            "hub-out" => *self = Corner { me: std::mem::take(&mut self.me), ..Corner::default() },
            "hub-corner" => match News::deserialize(m) {
                Ok(news) => self.news(news),
                Err(e) => eprintln!("{kind}: {e}"),
            },
            // Only who has an account sits down, and no two have the same name. So we find ourselves
            // even if nobody tells us which connection is ours.
            "hub-meta" => {
                let people = m.get("players").and_then(Value::as_array).into_iter().flatten();
                let people = people.filter_map(|p| Person::deserialize(p).ok());
                let me = people.filter(|p| !p.guest).find(|p| name == Some(&p.name));
                let Some(me) = me else { return false };
                self.me = me.id;
            }
            _ => return false,
        }
        true
    }

    fn news(&mut self, news: News) {
        // With `open` it is all there is.
        if news.open.is_some() {
            self.seats.clear();
            self.pots.clear();
        } else if !self.open {
            // It is shut here: nothing gets out, whatever is on elsewhere.
            return;
        }
        self.open = news.open.unwrap_or(self.open);
        for Seat { seat, who } in news.seats.into_iter().flatten() {
            match who {
                Some(who) => self.seats.insert(seat, who),
                None => self.seats.remove(&seat),
            };
        }
        for (game, coins) in news.pots.into_iter().flatten() {
            if let Ok(game) = Game::deserialize(Value::String(game)) {
                self.pots.insert(game, coins);
            }
        }
    }

    /// The seat we are on.
    pub fn mine(&self) -> Option<usize> {
        self.seats.iter().find(|(_, who)| !self.me.is_empty() && **who == self.me).map(|(seat, _)| *seat)
    }

    pub fn game(&self) -> Option<Game> {
        tables().seats.get(self.mine()?).map(|s| s.game)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn hear(c: &mut Corner, kind: &str, m: Value) {
        c.hear(kind, &m, Some("Ann"));
    }

    #[test]
    fn what_the_corner_says_is_who_sits_where() {
        let mut c = Corner::default();
        let gate = json!({ "ok": false, "reason": "level", "need": 5 });
        hear(&mut c, "joined", json!({ "mode": "hub", "hub": { "gate": gate } }));
        let (guest, ann) = (json!({ "id": "no", "name": "Ann", "guest": true }), json!({ "id": "me", "name": "Ann" }));
        hear(&mut c, "hub-meta", json!({ "players": [guest, ann] }));
        hear(&mut c, "hub-meta", json!({ "players": [{ "id": "x", "name": "Ben" }] }));
        assert_eq!(c.gate.as_ref().unwrap().need, Some(5));
        hear(&mut c, "hub-corner", json!({ "seats": [{ "seat": 1, "who": "me" }] }));
        assert_eq!(c.mine(), None, "it has not opened yet");
        let seats = json!([{ "seat": 2, "who": "x", "on": true }]);
        hear(&mut c, "hub-corner", json!({ "open": true, "seats": seats, "pots": { "double": 900 }, "last": [] }));
        assert_eq!((c.mine(), c.pots[&Game::Double]), (None, 900));
        hear(&mut c, "hub-corner", json!({ "seats": [{ "seat": 0, "who": "me" }, { "seat": 2, "who": null }] }));
        assert_eq!(c.game(), Some(tables().seats[0].game));
        hear(&mut c, "hub-corner", json!({ "open": false }));
        assert_eq!((c.mine(), c.game()), (None, None));
    }
}
