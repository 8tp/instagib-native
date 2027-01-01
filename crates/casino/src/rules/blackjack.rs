//! Blackjack: what a hand counts, and a round played again.

use super::Played;
use crate::book::tables;
use crate::fair::Draw;
use crate::wire::{Card, End, Hand, View, rank};

const ACE: u8 = 12;

/// The total, and whether an ace still counts eleven in it.
pub fn total(cards: &[Card]) -> (u32, bool) {
    let value = |c: &Card| if rank(*c) == ACE { 11 } else { 10.min(u32::from(rank(*c)) + 2) };
    let mut sum: u32 = cards.iter().map(value).sum();
    let mut aces = cards.iter().filter(|c| rank(**c) == ACE).count();
    while sum > 21 && aces > 0 {
        sum -= 10;
        aces -= 1;
    }
    (sum, aces > 0)
}

pub fn natural(cards: &[Card]) -> bool {
    cards.len() == 2 && total(cards).0 == 21
}

struct Table {
    house: Vec<Card>,
    hands: Vec<(Hand, bool)>,
    at: Option<usize>,
}

fn next(draw: &mut Draw) -> Card {
    draw.draw(52) as Card
}

impl Table {
    fn deal(draw: &mut Draw, bet: i64) -> Table {
        let [mine, up, second, hidden] = [next(draw), next(draw), next(draw), next(draw)];
        let hand = Hand { cards: vec![mine, second], bet, end: None };
        let over = natural(&[up, hidden]) || natural(&hand.cards);
        Table { house: vec![up, hidden], hands: vec![(hand, over)], at: (!over).then_some(0) }
    }

    fn step(&mut self, draw: &mut Draw, what: &str) -> Option<()> {
        let many = self.hands.len();
        let (hand, done) = &mut self.hands[self.at?];
        let two = hand.cards.len() == 2;
        match what {
            "stand" => *done = true,
            "hit" => {
                hand.cards.push(next(draw));
                *done = total(&hand.cards).0 >= 21;
            }
            "double" if two => {
                hand.cards.push(next(draw));
                (hand.bet, *done) = (hand.bet * 2, true);
            }
            "split" if two && many == 1 && rank(hand.cards[0]) == rank(hand.cards[1]) => {
                let (pair, bet) = (hand.cards.clone(), hand.bet);
                self.hands =
                    pair.iter().map(|c| (Hand { cards: vec![*c, next(draw)], bet, end: None }, false)).collect();
                // Two aces get one card each, and that is it.
                for (hand, done) in &mut self.hands {
                    *done = rank(pair[0]) == ACE || total(&hand.cards).0 >= 21;
                }
            }
            _ => return None,
        }
        self.at = self.hands.iter().position(|(_, done)| !done);
        // The house draws only against a hand that is still in it.
        if self.at.is_none() && self.hands.iter().any(|(h, _)| total(&h.cards).0 <= 21) {
            while total(&self.house).0 < 17 {
                self.house.push(next(draw));
            }
        }
        Some(())
    }

    fn end(&self, hand: &Hand) -> End {
        let own = self.hands.len() == 1 && natural(&hand.cards);
        if natural(&self.house) {
            return if own { End::Even } else { End::Lost };
        }
        let (mine, house) = (total(&hand.cards).0, total(&self.house).0);
        match () {
            () if own => End::Blackjack,
            () if mine > 21 => End::Lost,
            () if house > 21 || mine > house => End::Won,
            () if mine == house => End::Even,
            () => End::Lost,
        }
    }
}

/// In hundredths of what lies on the hand.
pub fn pays(end: End) -> i64 {
    let name = match end {
        End::Blackjack => "blackjack",
        End::Won => "won",
        End::Even => "even",
        End::Lost => "lost",
    };
    tables().ends.get(name).copied().unwrap_or(0)
}

pub fn play(draw: &mut Draw, bet: i64, moves: &[String]) -> Option<Played> {
    let mut t = Table::deal(draw, bet);
    for one in moves {
        t.step(draw, one)?;
    }
    let done = t.at.is_none();
    let hands: Vec<Hand> = t.hands.iter().map(|(h, _)| Hand { end: done.then(|| t.end(h)), ..h.clone() }).collect();
    let house = if done { t.house.clone() } else { t.house[..1].to_vec() };
    let won = hands.iter().filter_map(|h| Some(h.bet * pays(h.end?))).sum();
    let staked = hands.iter().map(|h| h.bet).sum();
    let at = t.at.map_or(-1, |i| i as i64);
    let view = View { house: Some(house), hands: Some(hands), at: Some(at), ..View::default() };
    Some(Played { view, staked, done, won, jackpot: false })
}
