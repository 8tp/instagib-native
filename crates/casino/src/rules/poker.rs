//! Video poker: what five cards are, and which of them make it.

use crate::book::tables;
use crate::wire::{Card, rank, suit};

const JACK: usize = 9;

/// By the name it has in the tables.
pub fn read(cards: &[Card]) -> &'static str {
    let mut of = [0u8; 13];
    let mut ranks = 0u32;
    for c in cards {
        of[rank(*c) as usize] += 1;
        ranks |= 1 << rank(*c);
    }
    let pairs = of.iter().filter(|n| **n == 2).count();
    match of.iter().max() {
        Some(4) => return "four",
        Some(3) => return if pairs > 0 { "full-house" } else { "three" },
        Some(2) if pairs == 2 => return "two-pair",
        Some(2) => return if of.iter().position(|n| *n == 2) >= Some(JACK) { "jacks" } else { "nothing" },
        _ => {}
    }
    let flush = cards.iter().all(|c| suit(*c) == suit(cards[0]));
    let low = ranks.isolate_lowest_one();
    // The ace also stands before the two.
    let straight = ranks == low * 0b11111 || ranks == 1 << 12 | 0b1111;
    match (flush, straight) {
        (true, true) if ranks == 0b11111 << 8 => "royal",
        (true, true) => "straight-flush",
        (true, false) => "flush",
        (false, true) => "straight",
        _ => "nothing",
    }
}

pub fn pays(hand: &str) -> i64 {
    tables().hands.iter().find(|h| h.id == hand).map_or(0, |h| h.pays)
}

/// The cards that make the hand, for lighting them up.
pub fn made(cards: &[Card], hand: &str) -> Vec<usize> {
    let some = matches!(hand, "four" | "three" | "two-pair" | "jacks");
    let same = |c: Card| cards.iter().filter(|d| rank(**d) == rank(c)).count();
    let lit = |c: Card| hand != "nothing" && !(some && same(c) < 2);
    cards.iter().enumerate().filter(|(_, c)| lit(**c)).map(|(i, _)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "TH" is the ten of hearts.
    fn cards(text: &str) -> Vec<Card> {
        let find = |all: &str, c: char| all.find(c).unwrap() as u8;
        let one =
            |w: &str| find("23456789TJQKA", w.chars().next().unwrap()) + 13 * find("CDHS", w.chars().nth(1).unwrap());
        text.split(' ').map(one).collect()
    }

    #[test]
    fn hands_are_read_as_the_server_does() {
        for (hand, text) in [
            ("royal", "TH JH QH KH AH"),
            ("straight-flush", "AS 2S 3S 4S 5S"),
            ("four", "9C 9D 9H 9S 2C"),
            ("full-house", "9C 9D 9H 2S 2C"),
            ("flush", "2H 5H 9H KH AH"),
            ("straight", "5C 6D 7H 8S 9C"),
            ("three", "9C 9D 9H 3S 2C"),
            ("two-pair", "9C 9D 3H 3S 2C"),
            ("jacks", "JC JD 3H 4S 2C"),
            ("nothing", "TC TD 3H 4S 2C"),
            ("nothing", "QC KD AH 2S 3C"),
        ] {
            assert_eq!(read(&cards(text)), hand, "{text}");
        }
        assert_eq!(made(&cards("9C 9D 3H 3S 2C"), "two-pair"), [0, 1, 2, 3]);
        assert_eq!(made(&cards("2H 5H 9H KH AH"), "flush").len(), 5);
        assert!(made(&cards("TC TD 3H 4S 2C"), "nothing").is_empty());
        assert_eq!((pays("royal"), pays("nothing")), (20000, 0));
    }
}
