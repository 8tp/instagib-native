//! How the reels of a battle turn and what is on their cards: worked out from the number of the battle,
//! so that everybody who watches sees the same, and from nothing else. It knows nothing of what is in the
//! cases, and it says nothing of it.

use std::collections::HashMap;

use ig_items::{Item, Tier};

use super::beats::SPINS;
use super::spin::Spin;
use crate::tables::{CaseKind, tables};
use crate::wire::End;

/// On its card before the thing comes out, in milliseconds.
pub const RESTS: f64 = 120.0;
/// Cards, for both and for all rounds. Each round goes on from another one.
pub const DECK: usize = 14;

/// Random numbers from a seed, the same in both games: `Dice` of `training/seed.ts`.
#[derive(Clone, Copy, Debug)]
pub struct Dice(pub u32);

impl Dice {
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[derive(Debug)]
pub struct Reel {
    pub spin: Spin,
    /// The deck's place of the first card.
    pub from: usize,
    /// When its thing is out, in milliseconds: the moment the round is known, or a little before.
    pub out: f64,
}

/// Of `a` and `b`.
pub type Reels = [Reel; 2];

pub fn reels_of(battle: i64, round: u32) -> Reels {
    let seed = (battle as u32).wrapping_mul(0x9e37_79b1).wrapping_add(round.wrapping_mul(0x85eb_ca6b));
    let mut dice = Dice(seed);
    let [a, b] = Spin::pair((SPINS - RESTS) / 1000.0, &mut || dice.roll());
    let from = (dice.roll() * DECK as f64) as usize;
    let one = |spin: Spin, from: usize| {
        let out = ((spin.stop * 1000.0).round() - SPINS + RESTS).min(0.0);
        Reel { spin, from, out }
    };
    [one(a, from), one(b, from + DECK / 2)]
}

/// Those that were asked for.
#[derive(Debug, Default)]
pub struct Known(HashMap<(i64, u32), Reels>);

impl Known {
    pub fn of(&mut self, battle: i64, round: u32, end: End) -> &Reel {
        if self.0.len() > 40 && !self.0.contains_key(&(battle, round)) {
            self.0.clear();
        }
        &self.0.entry((battle, round)).or_insert_with(|| reels_of(battle, round))[end as usize]
    }
}

pub type Card = &'static Item;

/// A fair draw from the odds that are published, as beside a case opened alone.
pub fn deck_of(battle: i64, case: &str) -> Vec<Card> {
    let mut dice = Dice((battle as u32).wrapping_mul(0x9e37_79b1) ^ 0x2545_f491);
    let cases = &tables().cases;
    let Some(case) = cases.iter().find(|c| c.id == case).or(cases.first()) else { return Vec::new() };
    draw(case, DECK, &mut dice)
}

fn draw(case: &CaseKind, n: usize, dice: &mut Dice) -> Vec<Card> {
    const LAST: usize = Tier::Unobtainable as usize;
    if case.pool.is_empty() {
        return Vec::new();
    }
    // The server moves the chance of a tier this case has nothing in down to the next one that has; the
    // deck does the same.
    let mut odds = case.odds;
    for i in (1..=LAST).rev() {
        if case.by_tier[i].is_empty() {
            odds[i - 1] += std::mem::take(&mut odds[i]);
        }
    }
    let sum: f64 = odds.iter().sum();
    let mut out: Vec<Card> = Vec::with_capacity(n);
    while out.len() < n {
        let mut r = dice.roll() * if sum > 0.0 { sum } else { 1.0 };
        let mut i = 0;
        while i < LAST {
            r -= odds[i];
            if r < 0.0 {
                break;
            }
            i += 1;
        }
        while i > 0 && case.by_tier[i].is_empty() {
            i -= 1;
        }
        let of = if case.by_tier[i].is_empty() { &case.pool } else { &case.by_tier[i] };
        // (It goes round: the last one stands beside the first.)
        let first = (out.len() + 1 == n).then(|| out.first()).flatten();
        let near = |c: &Card| out.last().into_iter().chain(first).any(|o| o.id == c.id);
        let others: Vec<Card> = of.iter().copied().filter(|c| !near(c)).collect();
        let list = if others.is_empty() { of } else { &others };
        out.push(list[(dice.roll() * list.len() as f64) as usize]);
    }
    out
}
