//! The machine we sit at, as its window needs it: our coins, the open round, bets and moves, and the
//! answers. `src/game/casino/table.ts`. The server decides everything: nothing in here knows how a
//! round ends before it says so.

use serde::Deserialize;
use serde_json::Value;

use crate::book::tables;
use crate::wire::{Asked, Choice, Game, No, Purse, Round, Say, State, Why};

/// A bet that came too fast goes again by itself, so often in all.
const TRIES: u32 = 3;

/// How many may go out, as the server counts them, so that it never has to say "too fast".
#[derive(Debug)]
struct Pace {
    left: f64,
    at: f64,
    a_second: f64,
    most: f64,
}

impl Pace {
    /// A little less than it takes.
    fn new(a_second: f64, at_once: f64) -> Pace {
        Pace { left: at_once - 1.0, at: 0.0, a_second: a_second * 0.95, most: at_once - 1.0 }
    }

    fn take(&mut self, now: f64) -> bool {
        self.left = self.most.min(self.left + (now - self.at).max(0.0) * self.a_second);
        self.at = now;
        if self.left < 1.0 {
            return false;
        }
        self.left -= 1.0;
        true
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A bet or a move was played.
    Round(Box<Round>),
    /// It was not, and nothing was taken.
    No(Box<No>),
}

#[derive(Debug)]
pub struct Table {
    /// None: we sit at none.
    pub game: Option<Game>,
    /// The corner's switch.
    pub open: bool,
    /// None: not known yet. After a round it counts what came back.
    pub purse: Option<Purse>,
    /// The one that is open here.
    pub round: Option<Round>,
    /// The number of the next bet, once it is known.
    next: Option<i64>,
    /// Sent, and not answered yet; how often each.
    asked: Vec<(Say, u32)>,
    /// One was refused with others behind it: first all their answers.
    held: bool,
    /// To be sent once more, and when.
    again: Option<(f64, Say, u32)>,
    /// An answer never came, and what is to be seen may not be what there is.
    pub lost: bool,
    /// The end of a day we have asked about.
    day: f64,
    bets: Pace,
    moves: Pace,
    /// What is to go over the line.
    pub out: Vec<Say>,
    pub events: Vec<Event>,
}

impl Default for Table {
    fn default() -> Table {
        let p = &tables().pace;
        Table {
            game: None,
            open: true,
            purse: None,
            round: None,
            next: None,
            asked: Vec::new(),
            held: false,
            again: None,
            lost: false,
            day: 0.0,
            bets: Pace::new(p.bets, p.bets_at_once),
            moves: Pace::new(p.moves, p.moves_at_once),
            out: Vec::new(),
            events: Vec::new(),
        }
    }
}

impl Table {
    /// Sits down at a game, or asks anew where we are: after a lost line.
    pub fn sit(&mut self, game: Option<Game>) {
        self.forget();
        (self.game, self.open, self.purse, self.round) = (game, true, None, None);
        if game.is_some() {
            self.out.push(Say::Where);
        }
    }

    /// The coins of the bets that are not answered yet: the purse still has them.
    pub fn staked(&self) -> i64 {
        let again = self.again.iter().map(|a| &a.1);
        let all = self.asked.iter().map(|a| &a.0).chain(again);
        all.map(|say| if let Say::Bet { bet, .. } = say { *bet } else { 0 }).sum()
    }

    /// Bets and moves without an answer.
    pub fn waits(&self) -> usize {
        self.asked.len() + usize::from(self.again.is_some())
    }

    /// Drop takes the next one while the ones before still fall; at every other machine a round ends
    /// first. False: not now, and nothing was sent.
    pub fn bet(&mut self, bet: i64, how: Choice, now: f64) -> bool {
        let Some((game, n)) = self.game.zip(self.next) else { return false };
        let busy = self.round.is_some() || self.again.is_some() || self.held;
        if !self.open || busy || (self.waits() > 0 && game != Game::Drop) || !self.bets.take(now) {
            return false;
        }
        self.next = Some(n + 1);
        self.say(Say::Bet { n, game, bet, how }, 1);
        true
    }

    pub fn make(&mut self, what: String, now: f64) -> bool {
        let Some((n, step)) = self.round.as_ref().map(|r| (r.n, r.step)) else { return false };
        if self.waits() > 0 || !self.moves.take(now) {
            return false;
        }
        self.say(Say::Move { n, step, what }, 1);
        true
    }

    fn say(&mut self, what: Say, tries: u32) {
        self.asked.push((what.clone(), tries));
        self.out.push(what);
    }

    /// Once a frame: what came too fast goes again. The same number, so it can't count twice. `clock`:
    /// the server's, in milliseconds.
    pub fn step(&mut self, now: f64, clock: f64) {
        // What may be lost in a day is a new day's: that is asked for, once.
        if let Some(purse) = self.purse.filter(|p| p.day > self.day && p.day <= clock)
            && self.game.is_some()
            && self.waits() == 0
        {
            self.day = purse.day;
            self.out.push(Say::Where);
            // Nothing is bet before that is answered.
            self.next = None;
        }
        if let Some((_, what, tries)) = self.again.take_if(|a| a.0 <= now) {
            self.say(what, tries + 1);
        }
    }

    /// True when it was about this.
    pub fn hear(&mut self, kind: &str, message: &Value, now: f64) -> bool {
        match kind {
            "casino" => State::deserialize(message).map(|m| self.state(m)),
            "casino-round" => Round::deserialize(message).map(|m| self.played(m)),
            "casino-no" => No::deserialize(message).map(|m| self.refused(m, now)),
            _ => return false,
        }
        .inspect_err(|e| eprintln!("{kind}: {e}"))
        .is_ok()
    }

    fn state(&mut self, m: State) {
        if self.game.is_none() {
            return;
        }
        // The server says it also without having been asked, as when the corner closes. A bet with a number
        // that is still to come has not got there yet, and is as good as before. Of one with an older number
        // the answer never came: how it went only a machine that is set up anew can show.
        let old = |say: &Say| say.number().is_some_and(|n| n < m.next) && matches!(say, Say::Bet { .. });
        self.lost |= self.asked.iter().any(|a| old(&a.0)) || self.again.as_ref().is_some_and(|a| old(&a.1));
        self.asked.retain(|a| !old(&a.0));
        self.again.take_if(|a| old(&a.1));
        self.held &= !self.asked.is_empty();
        let last = self.asked.iter().filter_map(|a| a.0.number()).max();
        self.next = Some(last.map_or(m.next, |n| m.next.max(n + 1)));
        (self.open, self.round, self.purse) = (m.open, m.round, Some(m.purse));
    }

    fn played(&mut self, m: Round) {
        // We have got up since.
        if Some(m.game) != self.game {
            return;
        }
        self.answered(m.n);
        self.held &= !self.asked.is_empty();
        // Behind it more bets may be under way: they have their numbers already.
        self.next = Some(self.next.map_or(m.next, |n| n.max(m.next)));
        self.round = (!m.done).then(|| m.clone());
        self.purse = Some(m.purse);
        self.events.push(Event::Round(Box::new(m)));
    }

    fn refused(&mut self, m: No, now: f64) {
        if self.game.is_none() {
            return;
        }
        let was = self.answered(m.n);
        if m.why == Why::Fast
            && self.asked.is_empty()
            && let Some((what, tries)) = was.clone().filter(|w| w.1 < TRIES)
        {
            self.again = Some((now + m.ms.unwrap_or(300.0) / 1000.0, what, tries));
            return;
        }
        let bet = m.what == Asked::Bet;
        // It was not played, so its number is still the next one, and those sent after it come back
        // as "old".
        if bet {
            self.held = !self.asked.is_empty();
        }
        if m.next.is_some() {
            self.next = m.next;
        } else if bet && was.is_some() && m.why != Why::Old {
            self.next = Some(self.next.map_or(m.n, |n| n.min(m.n)));
        }
        if let Some(coins) = m.coins {
            let old = self.purse.unwrap_or_default();
            self.purse = Some(Purse {
                coins,
                change: m.change.unwrap_or(old.change),
                left: m.left.unwrap_or(old.left),
                day: m.day.unwrap_or(old.day),
            });
        }
        if let Some(round) = &m.round {
            self.round = round.clone();
        }
        if m.why == Why::Closed {
            self.open = false;
        }
        if m.why == Why::Old && m.next.is_none() {
            self.out.push(Say::Where);
        }
        self.events.push(Event::No(Box::new(m)));
    }

    fn answered(&mut self, n: i64) -> Option<(Say, u32)> {
        let i = self.asked.iter().position(|(a, _)| a.number() == Some(n))?;
        Some(self.asked.remove(i))
    }

    /// Of another seat or line: nothing that waits is sent any more, and no answer is for us.
    fn forget(&mut self) {
        (self.again, self.next, self.held, self.lost) = (None, None, false, false);
        self.asked.clear();
        self.out.clear();
        self.events.clear();
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state(next: i64) -> Value {
        json!({ "type": "casino", "open": true, "coins": 1000, "change": 50, "left": 2000, "day": 1, "next": next, "round": null })
    }

    fn sat(game: Game) -> Table {
        let mut t = Table::default();
        t.sit(Some(game));
        assert_eq!(std::mem::take(&mut t.out), [Say::Where]);
        assert!(!t.bet(5, Choice::default(), 0.0), "the number is not known yet");
        assert!(t.hear("casino", &state(7), 0.0));
        t
    }

    fn dropped(n: i64) -> Value {
        json!({ "type": "casino-round", "n": n, "step": 0, "game": "drop", "bet": 5, "risk": "low", "rows": 8, "staked": 5,
            "done": true, "can": [], "view": { "path": "llllrrrr", "pocket": 4 }, "won": 200, "next": n + 1,
            "coins": 997, "change": 0, "left": 1997, "day": 1 })
    }

    #[test]
    fn a_press_bets_once() {
        let mut t = sat(Game::Popcorn);
        assert!(t.bet(25, Choice::default(), 0.0));
        assert!(!t.bet(25, Choice::default(), 0.0), "the first is not answered");
        let said: Vec<Value> = t.out.drain(..).map(|s| serde_json::to_value(s).unwrap()).collect();
        assert_eq!(said, [json!({ "type": "casino-bet", "n": 7, "game": "popcorn", "bet": 25 })]);
    }

    #[test]
    fn a_bet_that_was_not_sent_yet_stays_at_the_seat() {
        let mut t = sat(Game::Popcorn);
        assert!(t.bet(25, Choice::default(), 0.0));
        assert_eq!(t.staked(), 25);
        t.sit(None);
        assert!(t.out.is_empty());
        t.sit(Some(Game::Popcorn));
        assert_eq!((std::mem::take(&mut t.out), t.staked()), (vec![Say::Where], 0));
    }

    #[test]
    fn what_the_server_says_unasked_costs_no_bet() {
        let mut t = sat(Game::Popcorn);
        assert!(t.bet(25, Choice::default(), 0.0));
        // The corner's switch, before the bet has even left.
        t.hear("casino", &state(7), 0.0);
        assert_eq!((t.out.len(), t.waits(), t.next, t.lost), (1, 1, Some(8), false));
        // And it was played, but what came of it got lost.
        t.hear("casino", &state(8), 0.0);
        assert_eq!((t.waits(), t.next, t.lost), (0, Some(8), true));
    }

    #[test]
    fn a_new_day_is_asked_about_once() {
        let mut t = sat(Game::Popcorn);
        t.purse = t.purse.map(|p| Purse { left: 0, day: 5000.0, ..p });
        t.step(1.0, 4999.0);
        assert!(t.out.is_empty());
        for _ in 0..3 {
            t.step(2.0, 5001.0);
        }
        assert_eq!(std::mem::take(&mut t.out), [Say::Where]);
        assert!(!t.bet(5, Choice::default(), 2.0), "not before it is answered");
        // The next one is a day later.
        t.hear("casino", &state(7), 0.0);
        t.purse = t.purse.map(|p| Purse { day: 90_000.0, ..p });
        t.step(3.0, 5002.0);
        assert!(t.out.is_empty());
        t.step(4.0, 90_000.0);
        assert_eq!(t.out, [Say::Where]);
    }

    #[test]
    fn drop_takes_many_and_one_refusal_waits_for_all_answers() {
        let mut t = sat(Game::Drop);
        let how = Choice { risk: Some(crate::wire::Risk::Low), rows: Some(8), mines: None };
        assert!((0..3).all(|_| t.bet(5, how, 0.0)));
        assert_eq!(t.staked(), 15);
        t.hear("casino-round", &dropped(7), 0.0);
        assert_eq!((t.waits(), t.next), (2, Some(10)), "the others have their numbers");
        t.hear("casino-no", &json!({ "what": "bet", "n": 8, "why": "coins", "coins": 1 }), 0.0);
        assert_eq!(t.staked(), 5, "only the coins of the one that was refused are back");
        assert!(!t.bet(5, how, 1.0), "9 is still on its way");
        t.hear("casino-no", &json!({ "what": "bet", "n": 9, "why": "old", "next": 8 }), 0.0);
        assert_eq!(t.purse.unwrap(), Purse { coins: 1, change: 0, left: 1997, day: 1.0 });
        t.out.clear();
        assert!(t.bet(5, how, 1.0));
        assert_eq!(t.out[0].number(), Some(8));
    }

    #[test]
    fn too_fast_goes_again_with_the_same_number() {
        let mut t = sat(Game::Mines);
        t.bet(5, Choice { mines: Some(3), ..Choice::default() }, 10.0);
        t.hear("casino-no", &json!({ "what": "bet", "n": 7, "why": "fast", "ms": 400 }), 10.0);
        assert!(t.events.is_empty() && t.waits() == 1);
        t.out.clear();
        t.step(10.3, 0.0);
        assert!(t.out.is_empty());
        t.step(10.41, 0.0);
        assert_eq!((t.out[0].number(), t.waits()), (Some(7), 1));
    }

    #[test]
    fn at_eight_at_once_it_waits_for_the_server_to_breathe() {
        let mut t = sat(Game::Drop);
        let how = Choice { risk: Some(crate::wire::Risk::Low), rows: Some(8), mines: None };
        assert_eq!((0..20).filter(|_| t.bet(5, how, 5.0)).count(), 7);
        assert!(!t.bet(5, how, 5.2) && t.bet(5, how, 5.3));
    }

    #[test]
    fn a_lost_line_comes_back_to_the_open_round() {
        let mut t = sat(Game::Poker);
        t.bet(5, Choice::default(), 0.0);
        t.sit(Some(Game::Poker));
        assert_eq!((t.waits(), t.out.last()), (0, Some(&Say::Where)));
        let mut m = state(8);
        m["round"] = json!({ "type": "casino-round", "n": 7, "step": 1, "game": "poker", "bet": 5, "staked": 5, "done": false,
            "can": ["draw"], "view": { "cards": [1, 2, 3, 4, 5], "hand": "straight-flush" }, "won": 0, "next": 8,
            "coins": 995, "change": 0, "left": 1995, "day": 1 });
        t.hear("casino", &m, 0.0);
        assert!(t.round.as_ref().unwrap().may("draw"));
        t.out.clear();
        assert!(!t.bet(5, Choice::default(), 1.0), "first this one");
        assert!(t.make("draw:01".into(), 1.0));
        assert_eq!(
            serde_json::to_value(&t.out[0]).unwrap(),
            json!({ "type": "casino-move", "n": 7, "step": 1, "move": "draw:01" })
        );
    }

    #[test]
    fn what_has_no_number_asks_where_we_are() {
        let mut t = sat(Game::Popcorn);
        t.bet(5, Choice::default(), 0.0);
        t.out.clear();
        t.hear("casino-no", &json!({ "what": "bet", "n": 7, "why": "old", "round": null }), 0.0);
        assert_eq!(t.out, [Say::Where]);
        t.hear("casino-no", &json!({ "what": "bet", "n": 7, "why": "closed" }), 0.0);
        assert!(!t.open);
    }
}
