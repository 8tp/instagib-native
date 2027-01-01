//! How robots fall apart for every finisher, and the colours of what flies: `tools/export`
//! (moments) writes them.

use std::collections::HashMap;
use std::sync::OnceLock;

use ig_pack::{Pack, Part};
use serde::Deserialize;

use super::clips::HeldTables;
use crate::math::V3;

/// `Motion` in `character/gibs.ts`: metres, seconds and radians. What ends in `_r` is a chance on top.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
    pub speed: f32,
    pub speed_r: f32,
    pub up: f32,
    pub up_r: f32,
    /// How much of the way out may go up or down.
    pub vert: f32,
    pub spin: f32,
    pub spin_r: f32,
    pub gravity: f32,
    pub drag: f32,
    pub shrink_at: f32,
    pub shrink_at_r: f32,
    pub shrink_dur: f32,
    pub bounce: f32,
    /// It stays in one piece until then.
    pub hold: f32,
    pub duration: f32,
}

/// How the parts of a torn body leave it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tear {
    pub along: f32,
    pub along_near: f32,
    pub out: f32,
    pub out_near: f32,
    pub up: f32,
    pub up_near: f32,
    pub reach: f32,
    pub head_up: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timing {
    pub singularity_pop: f32,
    pub overload_blast: f32,
}

#[derive(Debug, Deserialize)]
struct Head {
    motions: HashMap<String, Motion>,
    tear: Tear,
    timing: Timing,
    sets: HashMap<String, Vec<V3>>,
    confetti: Vec<V3>,
    flames: Vec<V3>,
    ashes: [V3; 2],
    card: Vec<V3>,
    cuts: Vec<String>,
    held: HeldTables,
    ranks: Vec<u32>,
    samples: Part,
}

/// What a spot on a robot is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    Armor,
    Suit,
    Glow,
}

/// A spot on a robot at rest.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub at: V3,
    pub bone: usize,
    pub made: Made,
}

pub struct Tables {
    head: Head,
    spots: Vec<Spot>,
}

/// Spots on each body.
pub const SPOTS: usize = 256;

static FILE: &[u8] = include_bytes!("../../../../assets/moments/moments.pack");

pub fn tables() -> &'static Tables {
    static ALL: OnceLock<Tables> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| Tables::read().expect("the tables are what the exporter writes"))
}

impl Tables {
    fn read() -> Result<Tables, ig_pack::PackError> {
        let pack = Pack::<Head>::read(FILE)?;
        let spot = |s: &[f32; 4]| {
            let bits = s[3] as usize;
            let made = [Made::Armor, Made::Suit, Made::Glow][(bits / 64).min(2)];
            Spot { at: [s[0], s[1], s[2]], bone: bits % 64, made }
        };
        let spots = pack.floats(pack.head.samples).as_chunks::<4>().0.iter().map(spot).collect();
        Ok(Tables { head: pack.head, spots })
    }

    /// Of a finisher by its id; of the one everybody has if there is none of that name.
    pub fn motion(&self, id: &str) -> Motion {
        self.head.motions.get(id).copied().unwrap_or_else(|| self.head.motions["pulse"])
    }

    /// How a rail is cut, by its number; "" for everybody's.
    pub fn cut(&self, number: u8) -> &str {
        let which = usize::from(number).checked_sub(1);
        which.and_then(|i| self.head.cuts.get(i)).map_or("", String::as_str)
    }

    /// The kills at which a gun that counts them comes to another rank.
    pub fn ranks(&self) -> &[u32] {
        &self.head.ranks
    }

    /// How our own gun moves, and the hands on it.
    pub fn held(&self) -> &HeldTables {
        &self.head.held
    }

    pub fn has(&self, id: &str) -> bool {
        self.head.motions.contains_key(id)
    }

    pub fn tear(&self) -> Tear {
        self.head.tear
    }

    pub fn timing(&self) -> Timing {
        self.head.timing
    }

    /// The colours of a finisher, as `fx/finishers.ts` calls them, in small letters.
    pub fn set(&self, name: &str) -> &[V3] {
        self.head.sets.get(name).map_or(&[], Vec::as_slice)
    }

    pub fn confetti(&self) -> &[V3] {
        &self.head.confetti
    }

    pub fn flames(&self) -> &[V3] {
        &self.head.flames
    }

    /// Black, and pale.
    pub fn ashes(&self) -> [V3; 2] {
        self.head.ashes
    }

    pub fn card(&self) -> &[V3] {
        &self.head.card
    }

    /// Spread evenly over the surface of a body, in no order.
    pub fn spots(&self, body: u8) -> &[Spot] {
        let from = usize::from(body) * SPOTS;
        self.spots.get(from..from + SPOTS).unwrap_or(&self.spots[..SPOTS])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finisher_has_its_way_and_every_body_its_spots() {
        let all = tables();
        for item in ig_items_ids() {
            assert!(all.has(&item), "{item}");
        }
        assert!(all.motion("derez").hold > 1e6 && all.motion("no such").duration > 2.0);
        assert_eq!(all.spots.len(), 4 * SPOTS);
        assert!(all.spots.iter().all(|s| s.bone < crate::BONES && s.at[1] > -0.1 && s.at[1] < 2.2));
        for set in ["fire", "soot", "ash", "ice", "deep", "candy", "volt", "hues"] {
            assert!(!all.set(set).is_empty(), "{set}");
        }
    }

    /// As the catalogue has them.
    fn ig_items_ids() -> Vec<String> {
        let text = include_str!("../../../../assets/content.json");
        let all: serde_json::Value = serde_json::from_str(text).unwrap();
        let items = all["items"].as_array().unwrap().iter();
        items.filter(|i| i["slot"] == "finisher").map(|i| i["id"].as_str().unwrap().to_string()).collect()
    }
}
