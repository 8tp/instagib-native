//! What flies out next to the item one got: `src/screens/case/deck.ts`.
//!
//! Every one of them is a fair draw from the case's published odds: no high tier is put beside the
//! winner and nothing is held back. Drawn before the case is opened, so it cannot depend on the
//! result. The same thing never comes twice in a row: then the second one is drawn again among the
//! things of its own tier. What tier stands where stays as it was drawn.

use std::collections::HashMap;

use ig_items::{Item, Slot, Tier, all};
use serde::Deserialize;

use super::spring::Dice;
use crate::known::known;

pub const TIERS: [Tier; 7] =
    [Tier::Common, Tier::Uncommon, Tier::Rare, Tier::Epic, Tier::Legendary, Tier::Relic, Tier::Unobtainable];

/// So many cards are drawn for a ring.
pub const DECK: usize = 22;

/// A kind of case, as the server tells it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kind {
    pub id: String,
    pub name: String,
    pub cost: u32,
    #[serde(default)]
    pub premium: bool,
    pub slots: Vec<Slot>,
    pub odds: HashMap<Tier, f64>,
    #[serde(default)]
    pub quality_odds: HashMap<String, f64>,
}

pub type Card = &'static Item;

/// What this case can give: of this season, and what may be traded.
fn pool(slots: &[Slot]) -> Vec<Card> {
    let season = all().part::<u32>("season").unwrap_or(0);
    let here = |i: &&Item| i.in_cases && i.tradable && i.season == season && slots.contains(&i.slot);
    all().items().iter().filter(here).collect()
}

pub fn draw(kind: &Kind, n: usize, dice: &mut Dice) -> Vec<Card> {
    let pool = pool(&kind.slots);
    if pool.is_empty() {
        return Vec::new();
    }
    let mut by: [Vec<Card>; 7] = TIERS.map(|t| pool.iter().copied().filter(|i| i.tier == t).collect());
    let only_vault = known().unobtainables.iter().filter_map(|id| ig_items::item(id));
    by[6] = only_vault.filter(|i| kind.slots.contains(&i.slot)).collect();
    // The server moves the chance of a tier this case has nothing in down to the next one that
    // has; the deck does the same.
    let mut odds = TIERS.map(|t| kind.odds.get(&t).copied().unwrap_or(0.0));
    for i in (1..7).rev() {
        if by[i].is_empty() {
            odds[i - 1] += odds[i];
            odds[i] = 0.0;
        }
    }
    let sum: f64 = odds.iter().sum();
    let mut out: Vec<Card> = Vec::with_capacity(n);
    while out.len() < n {
        let mut r = dice.roll() * if sum > 0.0 { sum } else { 1.0 };
        let mut i = 0;
        while i < 6 {
            r -= odds[i];
            if r < 0.0 {
                break;
            }
            i += 1;
        }
        while i > 0 && by[i].is_empty() {
            i -= 1;
        }
        let of = if by[i].is_empty() { &pool } else { &by[i] };
        // (It goes round: the last one stands beside the first.)
        let first = (out.len() + 1 == n).then(|| out.first()).flatten();
        let near = |c: &Card| out.last().into_iter().chain(first).any(|o| o.id == c.id);
        let others: Vec<Card> = of.iter().copied().filter(|c| !near(c)).collect();
        out.push(dice.pick(if others.is_empty() { of } else { &others }));
    }
    out
}

/// What was won may stand beside its like. Then that one gives way to another of the same tier, so
/// that what tiers stand beside yours is still what was drawn. `at`: the place in the deck of the
/// one beside it, `next`: of the one after that. Returns the place to show.
pub fn give_way(deck: &[Card], won: &str, at: usize, next: usize) -> usize {
    if deck[at].id != won {
        return at;
    }
    let other = |i: &usize| {
        let c = deck[*i];
        c.tier == deck[at].tier && c.id != won && c.id != deck[next].id
    };
    let others: Vec<usize> = (0..deck.len()).filter(other).collect();
    if others.is_empty() { at } else { others[at % others.len()] }
}

/// From the third case in a row it goes fast, unless it is something big.
pub fn big(tier: Tier) -> bool {
    tier >= Tier::Legendary
}

/// Seconds with the item before it goes on. Longer for what is rarer, so it is felt.
pub fn hold(tier: Tier, fast: bool) -> f32 {
    if fast && !big(tier) { 0.12 } else { known().pace.get(&tier).map_or(0.5, |p| p.hold) }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// As `GET /api/cases` tells them.
    pub fn kind(id: &str) -> Kind {
        let hat = r#"{"id":"hat","name":"Hat Case","blurb":"Hats, sometimes an Anomalous one.","cost":100,"premium":false,
            "slots":["hat"],"odds":{"common":0.5,"uncommon":0.27,"rare":0.125,"epic":0.065,"legendary":0.03,"relic":0.01,"unobtainable":0},
            "pool":{"common":4,"uncommon":6,"rare":5,"epic":5,"legendary":3,"relic":2,"unobtainable":0},
            "qualityOdds":{"unusualHat":0.05,"unusualHatLegendaryPlus":0.12}}"#;
        let vault = r#"{"id":"vault","name":"Vault Case","blurb":"Everything, weighted up.","cost":400,"premium":true,
            "slots":["hat","face","back","dye","finish","beam","finisher","spawn","emote","intro","parting"],
            "odds":{"common":0.2,"uncommon":0.3,"rare":0.27,"epic":0.15,"legendary":0.06,"relic":0.02,"unobtainable":0},
            "qualityOdds":{"unusualHat":0.05,"unusualHatLegendaryPlus":0.12,"unusualEmote":0.05,"strange":0.2,"killstreak":0.12,"professional":0.04}}"#;
        serde_json::from_str(if id == "hat" { hat } else { vault }).unwrap()
    }

    #[test]
    fn there_is_as_much_in_a_case_as_the_server_says() {
        // `pool` of the server's own answer.
        let n = |id: &str, t| pool(&kind(id).slots).iter().filter(|i| i.tier == t).count();
        assert_eq!([n("hat", Tier::Common), n("hat", Tier::Uncommon), n("hat", Tier::Relic)], [4, 6, 2]);
        assert_eq!([n("vault", Tier::Common), n("vault", Tier::Rare), n("vault", Tier::Legendary)], [26, 37, 19]);
    }

    #[test]
    fn the_ring_shows_the_published_odds_and_nothing_twice_in_a_row() {
        let mut dice = Dice::from(3);
        let (mut common, mut big) = (0, 0);
        for _ in 0..500 {
            let deck = draw(&kind("hat"), DECK, &mut dice);
            assert_eq!(deck.len(), DECK);
            for i in 0..DECK {
                assert_ne!(deck[i].id, deck[(i + 1) % DECK].id);
            }
            common += deck.iter().filter(|c| c.tier == Tier::Common).count();
            big += deck.iter().filter(|c| c.tier >= Tier::Legendary).count();
        }
        let of = |n: usize| n as f64 / (500 * DECK) as f64;
        assert!((of(common) - 0.5).abs() < 0.02 && (of(big) - 0.04).abs() < 0.01, "{} {}", of(common), of(big));
    }

    #[test]
    fn its_like_gives_way_to_one_of_the_same_tier() {
        let mut dice = Dice::from(5);
        for _ in 0..200 {
            let deck = draw(&kind("hat"), DECK, &mut dice);
            let other = give_way(&deck, &deck[4].id, 4, 5);
            assert_eq!(deck[other].tier, deck[4].tier);
            // There are at least two of every tier among hats, but not in every deck.
            let has = deck.iter().any(|c| c.tier == deck[4].tier && c.id != deck[4].id && c.id != deck[5].id);
            assert_eq!(deck[other].id != deck[4].id, has);
            assert_eq!(give_way(&deck, "hat.void", 4, 5), 4);
        }
    }
}
