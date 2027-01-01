//! Things as the server speaks of them: `src/game/items/types.ts`.

use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    #[default]
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Relic,
    Unobtainable,
}

/// In the order of `ITEM_SLOTS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Slot {
    Hat,
    Face,
    Back,
    Dye,
    Finish,
    Beam,
    Finisher,
    Spawn,
    Emote,
    Card,
    NameColor,
    Title,
    CardBorder,
    CardFx,
    Emblem,
    NameFont,
    Body,
    Trail,
    Mark,
    Intro,
    Parting,
    Car,
}

impl Slot {
    /// As the server writes it.
    pub fn name(self) -> &'static str {
        use Slot::*;
        match self {
            Hat => "hat",
            Face => "face",
            Back => "back",
            Dye => "dye",
            Finish => "finish",
            Beam => "beam",
            Finisher => "finisher",
            Spawn => "spawn",
            Emote => "emote",
            Card => "card",
            NameColor => "nameColor",
            Title => "title",
            CardBorder => "cardBorder",
            CardFx => "cardFx",
            Emblem => "emblem",
            NameFont => "nameFont",
            Body => "body",
            Trail => "trail",
            Mark => "mark",
            Intro => "intro",
            Parting => "parting",
            Car => "car",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Unusual,
    Strange,
    Festive,
    Killstreak,
    Professional,
    Founder,
    Admin,
    /// Newer than this program.
    #[serde(other)]
    Unknown,
}

/// What was rolled for one copy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Attrs {
    pub effect: Option<String>,
    pub kills: Option<u32>,
    pub sheen: Option<String>,
    pub ks_effect: Option<String>,
    pub festive: bool,
    pub seed: Option<u32>,
    pub name_tag: Option<String>,
    pub custom_name: Option<String>,
    pub custom_desc: Option<String>,
    pub tint: Option<String>,
}

/// One copy of an item, somebody's own.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub uid: String,
    pub def: String,
    /// The how manyth of its kind.
    #[serde(default)]
    pub mint: u32,
    #[serde(default)]
    pub quality: Vec<Quality>,
    #[serde(default)]
    pub attrs: Attrs,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub tradable: bool,
    /// "owned", "listed" and so on.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub created_at: f64,
    /// Another one than its kind has.
    pub tier: Option<Tier>,
}

/// What others see of something worn.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Look {
    #[serde(rename = "d")]
    pub id: String,
    #[serde(rename = "e", skip_serializing_if = "Option::is_none")]
    pub effect: Option<String>,
    #[serde(rename = "s", skip_serializing_if = "Option::is_none")]
    pub sheen: Option<String>,
    #[serde(rename = "k", skip_serializing_if = "Option::is_none")]
    pub streak: Option<String>,
    #[serde(rename = "f", skip_serializing_if = "Option::is_none")]
    pub festive: Option<u8>,
    #[serde(rename = "p", skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    #[serde(rename = "t", skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    #[serde(rename = "r", skip_serializing_if = "Option::is_none")]
    pub rank: Option<u8>,
}

/// All of what somebody wears. Slots this program does not know are left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Loadout(HashMap<Slot, Look>);

impl Loadout {
    /// None: what everybody has there.
    pub fn get(&self, slot: Slot) -> Option<&Look> {
        self.0.get(&slot)
    }

    /// The id of what is in the slot, the bare one of it included.
    pub fn id(&self, slot: Slot) -> &str {
        self.0.get(&slot).map_or_else(|| crate::all().slot(slot).bare.as_str(), |l| l.id.as_str())
    }

    pub fn set(&mut self, slot: Slot, look: Option<Look>) {
        match look {
            Some(look) => _ = self.0.insert(slot, look),
            None => _ = self.0.remove(&slot),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (Slot, &Look)> {
        self.0.iter().map(|(s, l)| (*s, l))
    }
}

/// In the order of the slots, so that the same is always written alike.
impl Serialize for Loadout {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut all: Vec<_> = self.0.iter().collect();
        all.sort_unstable_by_key(|(slot, _)| **slot);
        to.collect_map(all)
    }
}

impl<'de> Deserialize<'de> for Loadout {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Loadout, D::Error> {
        let all = Option::<HashMap<String, serde_json::Value>>::deserialize(from)?.unwrap_or_default();
        let known = all.into_iter().filter_map(|(slot, look)| {
            let slot = serde_json::from_value(slot.into()).ok()?;
            Some((slot, serde_json::from_value(look).ok()?))
        });
        Ok(Loadout(known.collect()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_called_what_the_server_calls_them() {
        for slot in crate::all().known.slots.iter().map(|s| s.id) {
            assert_eq!(serde_json::to_value(slot).unwrap(), slot.name());
        }
    }

    #[test]
    fn what_is_newer_than_this_program_is_left_out() {
        let text = r#"{ "hat": { "d": "hat.cap", "e": "fx.halo" }, "aura": { "d": "aura.new" }, "dye": 3 }"#;
        let worn: Loadout = serde_json::from_str(text).unwrap();
        assert_eq!(worn.id(Slot::Hat), "hat.cap");
        assert_eq!(worn.get(Slot::Hat).unwrap().effect.as_deref(), Some("fx.halo"));
        assert_eq!(worn.id(Slot::Dye), "dye.none");
        assert_eq!(worn.iter().count(), 1);
        let one = r#"{ "uid": "a", "def": "hat.cap", "mint": 3, "quality": ["unusual", "sparkling"], "attrs": {} }"#;
        let one: Instance = serde_json::from_str(one).unwrap();
        assert_eq!(one.quality, [Quality::Unusual, Quality::Unknown]);
    }
}
