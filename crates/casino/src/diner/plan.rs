//! From what the table says to what is done on the counter, one thing after the other. After each
//! move the whole table comes; what is new of it is dealt card by card, and the cook's cards come
//! when the round is over.

use super::{COOK, Diner, HandNo, WON};
use crate::rules::blackjack::total;
use crate::rules::win_step;
use crate::scene::Scene;
use crate::wire::{Card, End, Hand, Round};

const FIRST: f32 = 0.2;
/// From one card to the next, and until one lies there.
const CARD: f32 = 0.28;
const LIES: f32 = 0.34;
/// Until the cook turns the second card.
const HOUSE: f32 = 0.42;
const END: f32 = 0.15;

/// How many cards of a round lie there already.
#[derive(Debug, Default)]
pub struct Had {
    round: Option<i64>,
    /// On your two hands.
    cards: [usize; 2],
}

/// An ace that can still be one or eleven counts both ways.
fn counts(cards: &[Card], still: bool) -> String {
    match total(cards) {
        (n, true) if still && n < 21 => format!("{}/{n}", n - 10),
        (n, _) => n.to_string(),
    }
}

/// Puts one thing after the other.
struct Then<'a> {
    on: &'a mut Diner,
    at: f32,
}

impl Then<'_> {
    fn then(&mut self, gap: f32, what: impl FnOnce(&mut Diner) + 'static) {
        self.on.base().later(self.at, what);
        self.at += gap;
    }
}

pub fn play(on: &mut Diner, had: &mut Had, r: &Round, got: i64) {
    let (Some(house), Some(hands)) = (&r.view.house, &r.view.hands) else { return };
    let (Some(&up), Some(first)) = (house.first(), hands.first()) else { return };
    let mut t = Then { on, at: 0.0 };
    let whose = r.view.at.unwrap_or(-1);
    if had.round != Some(r.n) {
        *had = Had { round: Some(r.n), cards: [first.cards.len(), 0] };
        t.on.clear(r.bet);
        t.at = FIRST;
        let mut mine = first.cards.iter().copied();
        if let Some(c) = mine.next() {
            t.then(CARD, move |d| d.deal(1, c, false));
        }
        t.then(CARD, move |d| d.deal(COOK, up, false));
        for c in mine {
            t.then(CARD, move |d| d.deal(1, c, false));
        }
        t.then(LIES, move |d| d.deal(COOK, up, true));
        let (mine, cook) = (counts(&first.cards, !r.done), counts(&[up], false));
        t.then(0.0, move |d| {
            d.say(1, mine);
            d.say(COOK, cook);
        });
    } else {
        if hands.len() > 1 && had.cards[1] == 0 {
            had.cards = [1, 1];
            t.then(0.3, Diner::parts);
        }
        for ((i, h), lie) in hands.iter().enumerate().zip(&mut had.cards) {
            let (no, bet): (HandNo, i64) = (i + 1, h.bet);
            if bet > r.bet {
                t.then(0.0, move |d| d.lies(no, bet));
            }
            for &c in h.cards.iter().skip(*lie) {
                t.then(LIES, move |d| d.deal(no, c, false));
            }
            *lie = h.cards.len();
            let words = counts(&h.cards, !r.done && whose == i as i64);
            t.then(0.0, move |d| d.say(no, words));
        }
    }
    if !r.done {
        return t.then(0.0, move |d| {
            d.turn = (whose + 1).max(0) as HandNo;
            d.ready = true;
        });
    }
    t.at += 0.1;
    if let Some(&second) = house.get(1) {
        let words = counts(&house[..2], false);
        t.then(HOUSE, move |d| {
            d.turn = 0;
            d.show(second);
            d.say(COOK, words);
        });
    }
    for (i, &c) in house.iter().enumerate().skip(2) {
        let words = counts(&house[..=i], false);
        t.then(LIES, move |d| d.deal(COOK, c, false));
        t.then(HOUSE - LIES, move |d| d.say(COOK, words));
    }
    t.at += END;
    let (hands, step) = (hands.clone(), win_step(r.won, r.staked * 100) as u8);
    t.then(0.0, move |d| ends(d, &hands, step, got));
}

/// `step`: how big it is, 0 for nothing won.
fn ends(d: &mut Diner, hands: &[Hand], step: u8, got: i64) {
    for (i, h) in hands.iter().enumerate() {
        let word = match h.end {
            Some(End::Even) => "EVEN",
            Some(End::Won | End::Blackjack) => WON,
            _ if total(&h.cards).0 > 21 => "BUST",
            _ => "LOST",
        };
        if hands.len() > 1 || word != WON {
            d.stamp(i + 1, word);
        }
    }
    let natural = hands[0].end == Some(End::Blackjack);
    match step {
        0 if got > 0 => d.even(got),
        0 => d.lose(),
        _ => d.win(got, if natural { "BLACKJACK" } else { "YOU WIN" }, f32::from(step)),
    }
    d.base().later(if step == 0 { 0.35 } else { 0.65 }, |d| d.base().done = true);
}

/// A round that was open already: there it lies.
pub fn lay(d: &mut Diner, had: &mut Had, r: &Round) {
    let (Some(house), Some(hands)) = (&r.view.house, &r.view.hands) else { return };
    let Some(&up) = house.first() else { return };
    let lie = |i: usize| hands.get(i).map_or(0, |h| h.cards.len());
    *had = Had { round: Some(r.n), cards: [lie(0), lie(1)] };
    let whose = r.view.at.unwrap_or(-1);
    d.clear(r.bet);
    d.lay(COOK, up, false);
    d.lay(COOK, up, true);
    d.say(COOK, counts(house, false));
    for (i, h) in hands.iter().enumerate() {
        for &c in &h.cards {
            d.lay(i + 1, c, false);
        }
        d.lies(i + 1, h.bet);
        d.say(i + 1, counts(&h.cards, whose == i as i64));
    }
    d.turn = (whose + 1).max(0) as HandNo;
}
