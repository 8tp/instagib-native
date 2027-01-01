//! A round played again from its numbers, as the server played it: `src/game/casino/rules.ts`. Only
//! for checking past ones and for reading a window of reels; nothing here decides what comes next.
//!
//! Bets are whole coins, everything that comes back hundredths of one.

pub mod blackjack;
pub mod poker;
pub mod slots;

use crate::book::tables;
use crate::fair::Draw;
use crate::wire::{Card, Choice, Film, Game, View};

#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    pub view: View,
    pub staked: i64,
    pub done: bool,
    pub won: i64,
    /// The pot falls, whatever is in it.
    pub jackpot: bool,
}

/// None: there is no such round.
pub fn play(draw: &mut Draw, game: Game, bet: i64, how: Choice, moves: &[String]) -> Option<Played> {
    let over = |view: View, won: i64| Played { view, staked: bet, done: true, won, jackpot: false };
    let still = |view: View| Played { view, staked: bet, done: false, won: 0, jackpot: false };
    match game {
        Game::Popcorn | Game::Double | Game::Overcharge => {
            let film = match moves {
                [] => None,
                [one] => Some(*Film::ALL.iter().find(|f| one.strip_prefix("film:") == Some(f.name()))?),
                _ => return None,
            };
            let rolled = slots::play(draw, game, bet, film)?;
            let waits = rolled.show.as_ref().is_some_and(|s| s.film.is_none());
            if film.is_some() && rolled.show.is_none() {
                return None;
            }
            let view = View { spins: Some(rolled.spins), show: rolled.show, ..View::default() };
            // And not a word about a jackpot while it waits.
            Some(if waits { still(view) } else { Played { jackpot: rolled.jackpot, ..over(view, rolled.pays * bet) } })
        }
        Game::Drop => {
            let (risk, rows) = (how.risk?, how.rows?);
            let path: String = (0..rows).map(|_| if draw.draw(2) == 1 { 'r' } else { 'l' }).collect();
            let pocket = path.matches('r').count();
            let pays = *tables().pockets(risk, rows).get(pocket)?;
            let view = View { path: Some(path), pocket: Some(pocket), ..View::default() };
            moves.is_empty().then(|| over(view, pays * bet))
        }
        Game::Mines => mines(draw, bet, how.mines?, moves),
        Game::Poker => {
            let mut pack: Vec<Card> = (0..52).collect();
            let dealt = draw.take(&mut pack, 0, 5);
            let Some(one) = moves.first() else {
                let hand = Some(poker::read(&dealt).to_owned());
                return Some(still(View { cards: Some(dealt), hand, ..View::default() }));
            };
            let held: Vec<usize> =
                one.strip_prefix("draw:")?.chars().map(|c| Some(c.to_digit(5)? as usize)).collect::<Option<_>>()?;
            if moves.len() > 1 || !held.is_sorted_by(|a, b| a < b) {
                return None;
            }
            let mut more = draw.take(&mut pack, 5, 5 - held.len()).into_iter();
            let mut cards = dealt;
            for (i, card) in cards.iter_mut().enumerate().filter(|(i, _)| !held.contains(i)) {
                *card = more.next().unwrap_or(*card);
                debug_assert!(i < 5);
            }
            let hand = poker::read(&cards);
            let view = View { cards: Some(cards), hand: Some(hand.into()), held: Some(held), ..View::default() };
            Some(over(view, poker::pays(hand) * bet))
        }
        Game::Blackjack => blackjack::play(draw, bet, moves),
    }
}

fn mines(draw: &mut Draw, bet: i64, mines: u32, moves: &[String]) -> Option<Played> {
    let t = tables();
    let mut lawn: Vec<usize> = (0..t.tiles).collect();
    let mut laid = draw.take(&mut lawn, 0, mines as usize);
    laid.sort_unstable();
    // What the 1st, 2nd … open spot pays. The last one is the end of the round.
    let most = t.most_won() * 100;
    let ladder: Vec<i64> = (1..=t.tiles - mines as usize)
        .map(|open| t.mine_pays(mines, open))
        .take_while(|pays| pays * bet <= most)
        .collect();
    let mut open: Vec<usize> = Vec::new();
    let mut end = None;
    for one in moves {
        if end.is_some() {
            return None;
        }
        let now = open.len().checked_sub(1).map_or(0, |i| ladder[i]);
        match one.as_str() {
            "take" if !open.is_empty() => end = Some(now),
            "back" if open.is_empty() => end = Some(100),
            _ => {
                let tile = one.strip_prefix("open:")?.parse::<usize>().ok()?;
                if tile >= t.tiles || open.contains(&tile) {
                    return None;
                }
                open.push(tile);
                if laid.contains(&tile) {
                    end = Some(0);
                } else if open.len() == ladder.len() {
                    end = ladder.last().copied();
                }
            }
        }
    }
    let at = open.len();
    let seen = View { open: Some(open), ..View::default() };
    Some(match end {
        Some(now) => Played {
            view: View { now: Some(now), laid: Some(laid), ..seen },
            staked: bet,
            done: true,
            won: now * bet,
            jackpot: false,
        },
        None => {
            let now = at.checked_sub(1).map_or(0, |i| ladder[i]);
            let view = View { now: Some(now), next: ladder.get(at).copied(), ..seen };
            Played { view, staked: bet, done: false, won: 0, jackpot: false }
        }
    })
}

/// How big a result is: light and sound go up in these steps. Never a win when no more came back
/// than was bet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum WinStep {
    Over,
    Win,
    Good,
    Big,
}

/// Both in coins times a hundred.
pub fn win_step(won: i64, staked: i64) -> WinStep {
    if won <= staked {
        WinStep::Over
    } else if won < 5 * staked {
        WinStep::Win
    } else if won < 20 * staked {
        WinStep::Good
    } else {
        WinStep::Big
    }
}
