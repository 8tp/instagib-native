//! What the shop's pages know before the server says anything: the part `shop` of `content.json`,
//! and how large each thing stands on its tile (`tools/sizes.mjs`).

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::Color;
use ig_items::{Loadout, Slot, Tier};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Known {
    /// Under a tile, in the colour of its rarity. None: the tile's own.
    lips: HashMap<Tier, Option<String>>,
    words: HashMap<Tier, String>,
    /// The ten colours a robot has by its name.
    skins: Vec<String>,
    prices: HashMap<String, u32>,
    ways: HashMap<String, String>,
    pub parts: Vec<Part>,
    pub bodies: Vec<Body>,
    pub grown: HashMap<String, Vec<Step>>,
    pub crates: HashMap<String, Crate>,
    pub pace: HashMap<Tier, Pace>,
    /// What only the Vault has, and hardly ever.
    pub unobtainables: Vec<String>,
    /// Of ranked matches: the highest first.
    pub ranked: Vec<Rank>,
    /// So many matches until one has a rank.
    pub placements: u32,
    #[serde(skip)]
    pub trade: TradeRules,
}

/// The part `trade`: `TRADE` of `src/game/items/types.ts`.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeRules {
    pub max_items_per_side: usize,
    pub max_note: usize,
    pub max_credits_per_day: u64,
}

#[derive(Deserialize)]
pub struct Rank {
    pub name: String,
    pub min: f64,
}

/// What there is for one place on a card, or for a name.
#[derive(Deserialize)]
pub struct Part {
    pub slot: Slot,
    pub label: String,
    pub all: Vec<Piece>,
}

#[derive(Deserialize)]
pub struct Piece {
    pub id: String,
    /// To those who do not have it, too.
    pub shown: bool,
    /// Needs the casino, which is not open to everybody.
    pub hall: bool,
    pub how: String,
    pub price: Option<u32>,
}

#[derive(Deserialize)]
pub struct Body {
    pub id: String,
    pub free: bool,
    pub how: String,
}

/// One rank of a look that grows.
#[derive(Deserialize)]
pub struct Step {
    pub name: String,
    pub color: String,
    pub how: String,
}

#[derive(Deserialize)]
pub struct Crate {
    pub body: String,
    pub trim: String,
}

#[derive(Clone, Copy, Deserialize)]
pub struct Pace {
    /// Seconds with the item before it goes on.
    pub hold: f32,
}

pub fn known() -> &'static Known {
    static ALL: OnceLock<Known> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| {
        let mut known: Known = ig_items::all().part("shop").expect("content.json has the shop");
        known.trade = ig_items::all().part("trade").expect("content.json has the rules of trading");
        known
    })
}

pub fn color(hex: &str) -> Color {
    Color::parse(hex).unwrap_or(Color::WHITE)
}

impl Known {
    pub fn lip(&self, tier: Tier) -> Option<Color> {
        self.lips.get(&tier)?.as_deref().map(color)
    }

    pub fn word(&self, tier: Tier) -> &str {
        self.words.get(&tier).map_or("", String::as_str)
    }

    /// What it costs to have it at once. None: it is not sold.
    pub fn price(&self, id: &str) -> Option<u32> {
        self.prices.get(id).copied()
    }

    /// How to get what cannot be bought. None: nobody can.
    pub fn way(&self, id: &str) -> Option<&str> {
        self.ways.get(id).map(String::as_str)
    }

    pub fn part(&self, slot: Slot) -> Option<&Part> {
        self.parts.iter().find(|p| p.slot == slot)
    }

    /// Which of the ten colours a robot of this name has: `skinColorFor` in `character/skin.ts`.
    pub fn skin(&self, name: &str) -> usize {
        let hash = name.encode_utf16().fold(2_166_136_261_u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
        hash as usize % self.skins.len().max(1)
    }

    pub fn skin_hex(&self, skin: usize) -> &str {
        self.skins.get(skin).map_or("#ffffff", String::as_str)
    }

    /// Which of the ten is nearest to what somebody wears: there are pictures of these.
    pub fn plain_hex(&self, worn: &Loadout, name: &str) -> &str {
        let dye = worn.get(Slot::Dye).and_then(|d| ig_items::item(&d.id)?.look.get("hex")?.as_str());
        let one = dye.and_then(|hex| self.skins.iter().find(|s| *s == hex));
        one.map_or_else(|| self.skin_hex(self.skin(name)), String::as_str)
    }
}

/// How much of the studio's frame a thing fills, and the width of its picture for a height of 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Size(pub f32, pub f32, pub f32);

pub fn size_of(id: &str) -> Option<Size> {
    static ALL: OnceLock<HashMap<String, Size>> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("sizes.json")).expect("a test reads it")).get(id).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_exported_can_be_read() {
        let k = known();
        assert_eq!(k.lip(Tier::Common), None);
        assert_eq!(k.lip(Tier::Rare), Some(Color::hex(0x3F7FD0)));
        assert_eq!(k.word(Tier::Relic), "Relic");
        assert_eq!(k.price("hat.tophat"), Some(300));
        assert_eq!(k.way("hat.beehive"), Some("On the Top Shelf"));
        assert_eq!(k.part(Slot::CardFx).unwrap().label, "Effect");
        assert_eq!(k.grown["mark.coil"][1].how, "100 kills");
        assert_eq!(k.crates.len(), 5);
        assert!(k.trade.max_items_per_side > 0 && k.trade.max_note > 0 && k.trade.max_credits_per_day > 0);
        assert!(k.pace[&Tier::Relic].hold > k.pace[&Tier::Common].hold);
    }

    #[test]
    fn a_cap_is_smaller_than_a_top_hat() {
        let (cap, top) = (size_of("hat.cap").unwrap(), size_of("hat.tophat").unwrap());
        assert!(cap.1 < top.1, "{cap:?} {top:?}");
        // Everything that has a picture of its own and stands on a tile.
        let all = ig_items::all().items().iter();
        let things = all.filter(|i| matches!(i.slot, Slot::Hat | Slot::Face | Slot::Back | Slot::Finish | Slot::Car));
        for item in things.filter(|i| !i.id.ends_with(".none")) {
            assert!(size_of(&item.id).is_some(), "{}", item.id);
        }
    }

    #[test]
    fn a_name_has_the_colour_it_has_in_the_web_game() {
        // What `skinColorFor` answers.
        let hex = |name| known().skin_hex(known().skin(name));
        assert_eq!([hex("tester"), hex("pal"), hex("rookie"), hex("Kettle")], HEXES);
    }
    const HEXES: [&str; 4] = ["#27b8ff", "#c976ff", "#e7cb34", "#c976ff"];
}
