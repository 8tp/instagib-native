//! The coins as they are to be seen. The server's purse counts at once what a round brought; here
//! it shows only when the picture has got that far.

use ig_items::count;

use crate::table::Table;
use crate::wire::Round;

#[derive(Debug, Default)]
pub struct Till {
    /// Won, and not to be seen yet.
    held: i64,
    /// The open round we know of.
    open: Option<i64>,
}

/// The whole coins a round brought. Hundredths that made no whole coin yet go into the next ones.
pub fn brought(round: &Round) -> i64 {
    let (won, change) = (round.won, round.purse.change);
    let before = (change - won).rem_euclid(100);
    (before + won - change).div_euclid(100)
}

impl Till {
    /// In the purse, as far as the picture is.
    pub fn purse(&self, table: &Table) -> Option<i64> {
        table.purse.map(|p| (p.coins - self.held - table.staked()).max(0))
    }

    /// Why this bet is not possible now, in a few words.
    pub fn why(&self, table: &Table, bet: i64) -> Option<String> {
        let (purse, left) = (self.purse(table)?, table.purse?.left);
        if left < bet {
            return Some(left_today(left));
        }
        (purse < bet).then(|| "Not enough coins".into())
    }

    /// A bet or a move was played. Returns the whole coins it brought.
    pub fn played(&mut self, round: &Round) -> i64 {
        let got = brought(round);
        self.held += got;
        self.open = (!round.done).then_some(round.n);
        got
    }

    /// A round that is open already and not ours to begin: after a lost line, or from another window.
    pub fn back(&mut self, table: &Table) -> bool {
        let new = table.round.as_ref().map(|r| r.n).filter(|n| Some(*n) != self.open);
        self.open = new.or(self.open);
        new.is_some()
    }

    /// So much of what was won has been counted on the screen.
    pub fn pay(&mut self, n: i64) {
        self.held = (self.held - n).max(0);
    }

    pub fn settle(&mut self) {
        self.held = 0;
    }
}

pub fn left_today(left: i64) -> String {
    if left > 0 { format!("{} left today", count(left as u64)) } else { "Enough for today".into() }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::wire::Game;

    fn round(won: i64, coins: i64, change: i64, bet: i64) -> Round {
        serde_json::from_value(
            json!({ "n": 7, "step": 0, "game": "popcorn", "bet": bet, "staked": bet, "done": true, "can": [],
            "view": {}, "won": won, "next": 8, "coins": coins, "change": change, "left": 50, "day": 1 }),
        )
        .unwrap()
    }

    #[test]
    fn halves_go_into_the_next_round() {
        // 62.5 with nothing before, and the same with half a coin lying there.
        assert_eq!(brought(&round(6250, 0, 50, 25)), 62);
        assert_eq!(brought(&round(6250, 0, 0, 25)), 63);
        assert_eq!(brought(&round(0, 0, 50, 25)), 0);
    }

    #[test]
    fn what_was_won_shows_when_it_is_counted() {
        let (mut table, mut till) = (Table::default(), Till::default());
        assert_eq!(till.why(&table, 5), None, "nothing is known yet");
        table.sit(Some(Game::Popcorn));
        let state = json!({ "open": true, "coins": 100, "change": 0, "left": 50, "day": 1, "next": 7, "round": null });
        table.hear("casino", &state, 0.0);
        assert!(table.bet(25, Default::default(), 0.0));
        assert_eq!(till.purse(&table), Some(75));
        let r = round(10000, 175, 0, 25);
        let mut said = serde_json::to_value(&r.view).unwrap();
        said = json!({ "n": 7, "step": 0, "game": "popcorn", "bet": 25, "staked": 25, "done": true, "can": [],
            "view": said, "won": 10000, "next": 8, "coins": 175, "change": 0, "left": 50, "day": 1 });
        assert!(table.hear("casino-round", &said, 0.0));
        assert_eq!(till.played(&r), 100);
        assert_eq!(till.purse(&table), Some(75));
        till.pay(40);
        assert_eq!(till.purse(&table), Some(115));
        till.settle();
        assert_eq!(till.purse(&table), Some(175));
        assert_eq!(till.why(&table, 100).as_deref(), Some("50 left today"));
        table.purse = Some(crate::wire::Purse { coins: 4, left: 1000, ..r.purse });
        assert_eq!(till.why(&table, 5).as_deref(), Some("Not enough coins"));
    }
}
