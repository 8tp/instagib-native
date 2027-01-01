//! What there is to own, earn and pay. The numbers and names are the web game's: `tools/export`
//! (content) writes them into `assets/content.json`, and nothing here repeats one.
//!
//! [`all`] is the whole of it. What only one page needs (achievements, the road, the shelf) is read
//! with [`Catalog::part`] into types of that page's own.

mod names;
mod wire;

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub use names::{Tag, coins, count};
pub use wire::{Attrs, Instance, Loadout, Look, Quality, Slot, Tier};

#[derive(Clone, Debug, Deserialize)]
pub struct TierInfo {
    pub id: Tier,
    pub label: String,
    /// As "#b0b7c3".
    pub color: String,
    pub salvage: u32,
    /// What one costs outright. None: it can't be bought.
    pub buy: Option<u32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SlotInfo {
    pub id: Slot,
    pub label: String,
    pub short: String,
    /// Filled by what an account has reached, never by an item.
    pub entitled: bool,
    /// What is in it when nothing is.
    pub bare: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub slot: Slot,
    pub name: String,
    pub blurb: String,
    pub tier: Tier,
    /// Everybody has it.
    #[serde(default, rename = "default")]
    pub free: bool,
    pub tradable: bool,
    pub in_cases: bool,
    pub season: u32,
    /// What a drawing of it needs: `cosmetics.ts`, `dyes.ts` and their like, as they are there.
    pub look: Value,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Effect {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub color: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct QualityInfo {
    pub id: Quality,
    pub label: String,
    pub tone: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Rank {
    pub kills: u32,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketRules {
    pub listing_fee_pct: f64,
    pub sale_tax_pct: f64,
    pub floor_mult: f64,
    pub min_price: u32,
    pub max_price: u32,
    pub max_listings: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Levels {
    max: u32,
    /// The XP somebody has at the beginning of each level.
    total: Vec<u64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Known {
    tiers: Vec<TierInfo>,
    slots: Vec<SlotInfo>,
    items: Vec<Item>,
    qualities: Vec<QualityInfo>,
    effects: Vec<Effect>,
    sheens: Vec<Effect>,
    streak_effects: Vec<Effect>,
    ranks: Vec<Rank>,
    origins: HashMap<String, String>,
    market: MarketRules,
    levels: Levels,
}

#[derive(Debug)]
pub struct Catalog {
    known: Known,
    by_id: HashMap<String, usize>,
    raw: Value,
}

/// Where somebody stands on the way to the next level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub level: u32,
    /// Into this level, and how much the whole of it is: 0 at the last one.
    pub into: u64,
    pub of: u64,
}

static TEXT: &str = include_str!("../../../assets/content.json");

pub fn all() -> &'static Catalog {
    static ALL: OnceLock<Catalog> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| Catalog::read(TEXT).expect("content.json is what the exporter writes"))
}

/// An item by its id.
pub fn item(id: &str) -> Option<&'static Item> {
    all().item(id)
}

impl Catalog {
    fn read(text: &str) -> Result<Catalog, serde_json::Error> {
        let raw: Value = serde_json::from_str(text)?;
        let known = Known::deserialize(&raw)?;
        let by_id = known.items.iter().enumerate().map(|(i, item)| (item.id.clone(), i)).collect();
        Ok(Catalog { known, by_id, raw })
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.by_id.get(id).map(|i| &self.known.items[*i])
    }

    pub fn items(&self) -> &[Item] {
        &self.known.items
    }

    pub fn in_slot(&self, slot: Slot) -> impl Iterator<Item = &Item> {
        self.known.items.iter().filter(move |i| i.slot == slot)
    }

    pub fn tiers(&self) -> &[TierInfo] {
        &self.known.tiers
    }

    pub fn tier(&self, tier: Tier) -> &TierInfo {
        &self.known.tiers[tier as usize]
    }

    pub fn slot(&self, slot: Slot) -> &SlotInfo {
        &self.known.slots[slot as usize]
    }

    pub fn quality(&self, quality: Quality) -> Option<&QualityInfo> {
        self.known.qualities.iter().find(|q| q.id == quality)
    }

    pub fn effect(&self, id: &str) -> Option<&Effect> {
        self.known.effects.iter().find(|e| e.id == id)
    }

    pub fn sheen(&self, id: &str) -> Option<&Effect> {
        self.known.sheens.iter().find(|e| e.id == id)
    }

    pub fn streak_effect(&self, id: &str) -> Option<&Effect> {
        self.known.streak_effects.iter().find(|e| e.id == id)
    }

    /// What a Tracked item with so many kills is called.
    pub fn rank(&self, kills: u32) -> &str {
        self.known.ranks.iter().rev().find(|r| kills >= r.kills).map_or("", |r| &r.name)
    }

    /// Where something came from, in words.
    pub fn origin(&self, origin: &str) -> &str {
        self.known.origins.get(origin).map_or("", String::as_str)
    }

    pub fn market(&self) -> &MarketRules {
        &self.known.market
    }

    pub fn level(&self, xp: u64) -> Level {
        let Levels { max, total } = &self.known.levels;
        let level = (1..=*max).rev().find(|n| xp >= total[*n as usize]).unwrap_or(1);
        let from = total[level as usize];
        let of = if level == *max { 0 } else { total[level as usize + 1] - from };
        Level { level, into: xp - from, of }
    }

    /// A part of the export by its name in `tools/export/content.ts`, as the type a page needs.
    /// For whoever keeps what it gives: it is read anew each time.
    pub fn part<T: DeserializeOwned>(&self, name: &str) -> Result<T, String> {
        let part = self.raw.get(name).ok_or_else(|| format!("content.json has no {name}"))?;
        T::deserialize(part).map_err(|e| format!("{name}: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_there_and_in_its_order() {
        let all = all();
        for (i, tier) in all.tiers().iter().enumerate() {
            assert_eq!(tier.id as usize, i);
        }
        for (i, slot) in all.known.slots.iter().enumerate() {
            assert_eq!(slot.id as usize, i);
            let bare = all.item(&slot.bare).unwrap();
            assert!(bare.free && bare.slot == slot.id, "{}", slot.bare);
        }
        assert_eq!(all.by_id.len(), all.items().len());
        assert_eq!(item("hat.tophat").unwrap().tier, Tier::Rare);
        assert!(all.part::<Vec<Value>>("road").unwrap().len() > 50);
        assert!(all.part::<Value>("nothing").is_err());
    }

    #[test]
    fn levels_are_those_of_the_web_game() {
        // What `levelProgress` of progression.ts answers.
        for (xp, level, into, of) in [
            (0, 1, 0, 245),
            (244, 1, 244, 245),
            (245, 2, 0, 290),
            (5000, 11, 525, 695),
            (1_000_000_000, 100, 999_757_450, 0),
        ] {
            assert_eq!(all().level(xp), Level { level, into, of });
        }
    }
}
