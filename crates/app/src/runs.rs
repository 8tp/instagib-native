//! What came of a match against bots, for the server: it gives a little for that, within its own limits,
//! and nothing of it counts for any list. `saveRun` and `submitMatchStats` of `InstagibClient.tsx`. Matches
//! on a server are never told of from here.

use ig_desk::{Desk, Method, Ticket};
use serde_json::{Value, json};

use crate::play::{Game, Who};

struct Sent {
    ticket: Ticket,
    /// It is not the match that is on the screen, or was not played to its end.
    old: bool,
}

#[derive(Default)]
pub struct Runs {
    /// This one was handed in.
    given: bool,
    sent: Vec<Sent>,
}

/// None: nothing has happened that anybody would write down. One that was played to its end counts, whoever
/// did the work.
fn said(game: &Game) -> Option<Value> {
    if game.line.is_some() || game.solo.is_none() || game.practising() {
        return None;
    }
    let run = game.run;
    let done = game.vote.as_ref();
    (done.is_some() || run.kills > 0 || game.deaths > 0 || game.shots > 0).then(|| {
        json!({
            "offline": true, "finished": done.is_some(), "won": done.is_some_and(|v| v.won),
            "mode": game.mode().name(), "name": game.name(Who::Me),
            "kills": run.kills, "deaths": game.deaths, "headshots": run.headshots, "bestStreak": game.medals.best,
            "shotsFired": game.shots, "shotsHit": game.hits, "boosts": run.boosts,
            "durationMs": game.match_ms().round(),
        })
    })
}

impl Runs {
    /// Another match, or none.
    pub fn begin(&mut self) {
        self.given = false;
        self.sent.iter_mut().for_each(|s| s.old = true);
    }

    /// At its end, or when somebody leaves it before. Once each.
    pub fn hand_in(&mut self, game: &Game, desk: &mut Desk) {
        if self.given {
            return;
        }
        let Some(said) = said(game) else { return };
        self.given = true;
        let ticket = desk.send::<Value>(Method::Post, "/stats", &said);
        self.sent.push(Sent { ticket, old: game.vote.is_none() });
    }

    /// What it was worth, as the server would have said it over the line. Without an answer it was worth
    /// nothing, and nobody is told.
    pub fn hear(&mut self, desk: &mut Desk) -> Option<Value> {
        let (i, answer) = self.sent.iter().enumerate().find_map(|(i, s)| Some((i, desk.answer::<Value>(s.ticket)?)))?;
        let old = self.sent.remove(i).old;
        let mut message = Value::clone(&*answer.ok()?);
        let all = message.as_object_mut()?;
        all.insert("type".into(), json!("progression"));
        if old {
            all.insert("partial".into(), json!(true));
        }
        Some(message)
    }
}

#[cfg(test)]
mod tests {
    use ig_net::message::Mode;

    use super::*;
    use crate::bots::Against;

    #[test]
    fn a_match_is_handed_in_once_and_only_if_something_happened() {
        let answer = json!({ "xpGained": 12, "saved": true, "progression": { "totalXp": 90 } });
        let mut desk = Desk::pretend([("/stats".to_owned(), answer)].into());
        let mut game = Game::offline("causeway", Against { mode: Mode::Ffa, bots: 3, skill: 0 }, 3).unwrap();
        let mut runs = Runs::default();
        runs.hand_in(&game, &mut desk);
        assert!(runs.sent.is_empty(), "in and out again");

        (game.shots, game.hits, game.deaths, game.run.kills) = (9, 4, 1, 4);
        let whole = said(&game).unwrap();
        assert_eq!((&whole["finished"], &whole["won"], &whole["kills"]), (&json!(false), &json!(false), &json!(4)));
        game.over(Who::Me);
        for _ in 0..2 {
            runs.hand_in(&game, &mut desk);
        }
        assert_eq!(runs.sent.len(), 1);
        desk.step();
        let told = runs.hear(&mut desk).unwrap();
        assert_eq!((&told["type"], told.get("partial")), (&json!("progression"), None));
        assert!(runs.hear(&mut desk).is_none());

        let mut idle = Game::offline("causeway", Against { mode: Mode::Tdm, bots: 3, skill: 0 }, 3).unwrap();
        assert!(said(&idle).is_none());
        idle.over(Who::Bot(0));
        assert_eq!(said(&idle).unwrap()["finished"], json!(true), "our team did it without us");

        // An answer that comes when the next one runs is not about that one.
        runs.begin();
        runs.hand_in(&game, &mut desk);
        runs.begin();
        desk.step();
        assert_eq!(runs.hear(&mut desk).unwrap()["partial"], json!(true));
    }

    #[test]
    fn a_match_on_a_server_is_the_servers_business() {
        let mut game = Game::offline("causeway", Against { mode: Mode::Ffa, bots: 3, skill: 0 }, 3).unwrap();
        game.shots = 5;
        game.solo.as_mut().unwrap().practice = true;
        assert!(said(&game).is_none(), "bots that only keep us company");
        game.solo = None;
        assert!(said(&game).is_none());
    }
}
