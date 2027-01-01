//! From the server's answer to what is seen: the roll that was bet on, and the whole of a show.

use crate::book::tables;
use crate::roll::{self, Cell, Stop, Tier};
use crate::rules::slots::ROWS;
use crate::wire::{Film, Game, Round, Spin};

#[derive(Clone, Debug, Default)]
pub struct Roll {
    pub stop: Stop,
    /// Film reels in sight.
    pub film: Vec<Cell>,
    /// A reel that runs longer: two film reels really stand on those before it.
    pub waits: [bool; 5],
    /// Whole coins it brought, `times` counted.
    pub coins: i64,
    pub times: i64,
    /// The Wilds that stand, with the ones just landed.
    pub stay: Vec<Cell>,
    /// Rolls it adds.
    pub more: u32,
}

/// The roll somebody bet on.
#[derive(Clone, Debug, Default)]
pub struct First {
    pub roll: Roll,
    pub tier: Tier,
    /// Whole coins, without the jackpot and the show.
    pub won: i64,
    pub jackpot: Option<i64>,
    /// A show of so many rolls opens.
    pub opens: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Totals {
    pub film: Film,
    pub rolls: u32,
    /// What the roll brought that opened it.
    pub first: i64,
    /// All of it, without the jackpot.
    pub won: i64,
    pub bet: i64,
    pub sold_out: bool,
    pub jackpot: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub list: Vec<Roll>,
    pub is: Totals,
}

fn roll(film: Option<Film>, spin: &Spin, coins: i64) -> Roll {
    let Some(m) = tables().machine(Game::Double) else { return Roll::default() };
    let stop = roll::stop(m, film, spin);
    let reel = m.show.as_ref().map(|s| s.is);
    let all = stop.grid.iter().enumerate();
    let film: Vec<Cell> = all
        .flat_map(|(i, col)| (0..ROWS).filter(move |row| Some(col[*row]) == reel).map(move |row| (i, row)))
        .collect();
    Roll {
        waits: std::array::from_fn(|i| film.iter().filter(|c| c.0 < i).count() == 2),
        coins,
        times: spin.times.unwrap_or(1),
        stay: spin.stay.iter().flatten().map(|p| (p / ROWS, p % ROWS)).collect(),
        more: spin.more.unwrap_or(0),
        film,
        stop,
    }
}

/// What stands there when somebody sits down.
pub fn rest() -> Roll {
    roll(None, &Spin { stops: vec![4, 9, 13, 20, 2], ..Spin::default() }, 0)
}

/// The first roll of a round, or the only one. `got`: the whole coins the round brought, once it is
/// over: halves wait in the purse for the next ones, so what is counted is what the purse goes up by.
pub fn first(round: &Round, got: i64) -> First {
    let none = Spin::default();
    let spin = round.view.spins.as_ref().and_then(|s| s.first()).unwrap_or(&none);
    let brought = spin.pays * round.bet;
    let show = round.view.show.as_ref();
    let won = if round.done && show.is_none() { got - round.view.jackpot.unwrap_or(0) } else { brought / 100 };
    First {
        roll: roll(None, spin, brought / 100),
        tier: roll::tier(brought, round.staked * 100, won),
        won,
        jackpot: round.view.jackpot,
        opens: show.map(|s| s.rolls),
    }
}

/// None while nobody has picked a film.
pub fn show(round: &Round, got: i64) -> Option<Plan> {
    let (show, bet) = (round.view.show.as_ref()?, round.bet);
    let film = show.film?;
    let (one, rest) = round.view.spins.as_ref()?.split_first()?;
    // The whole coins of all rolls add up to the total.
    let mut sum = one.pays * bet;
    let list = rest.iter().map(|spin| {
        let before = sum / 100;
        sum += spin.pays * bet;
        roll(Some(film), spin, sum / 100 - before)
    });
    let list = list.collect();
    let is = Totals {
        film,
        rolls: show.rolls,
        first: one.pays * bet / 100,
        won: got - round.view.jackpot.unwrap_or(0),
        bet,
        sold_out: show.sold_out,
        jackpot: round.view.jackpot,
    };
    Some(Plan { list, is })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::till::brought;

    /// What the server's own rules dealt: the counted coins of all rolls are the coins of the round.
    #[test]
    fn a_show_adds_up_to_what_it_brought() {
        let all: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../../examples/show/rounds.json")).unwrap();
        let mut shows = 0;
        for one in all.iter().filter(|r| r["game"] == "double") {
            for answer in one["answers"].as_array().unwrap() {
                let mut a = answer.clone();
                let more = serde_json::json!({ "n": 1, "step": 0, "game": "double", "bet": 50, "coins": 0, "left": 0, "day": 0, "next": 2 });
                a.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
                a["change"] = (a["won"].as_i64().unwrap() % 100).into();
                let round: Round = serde_json::from_value(a).unwrap();
                let got = brought(&round);
                let first = first(&round, got);
                assert_eq!(first.opens.is_some(), first.roll.film.len() >= 3, "{}", one["name"]);
                let Some(plan) = show(&round, got) else { continue };
                shows += 1;
                let counted: i64 = plan.is.first + plan.list.iter().map(|r| r.coins).sum::<i64>();
                assert_eq!(counted, plan.is.won, "{}", one["name"]);
                let more: u32 = plan.list.iter().map(|r| r.more).sum();
                assert!(plan.is.sold_out || plan.list.len() as u32 == plan.is.rolls + more);
            }
        }
        assert!(shows >= 4);
    }
}
