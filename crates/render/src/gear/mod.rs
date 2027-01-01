//! What is worn on head, face and back: what there is, and how it moves with whoever wears it
//! (`wearables/index.ts`). Drawn by `wear.rs`.

mod cape;
mod moves;

use std::sync::OnceLock;

use ig_pack::{Pack, Part, Rgb};
use serde::Deserialize;

pub use moves::{Air, Worn, pace};

use crate::math::V3;
use crate::robot::BODIES;
use cape::Cut;

/// The one that moves with the head or the chest, and what moves on it.
pub const PARTS: usize = 4;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Hat,
    Face,
    Back,
}

/// How a loose part moves.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Move {
    Spin {
        axis: V3,
        rate: f32,
        /// Faster, the faster its wearer goes.
        #[serde(default, rename = "move")]
        faster: f32,
        /// It hovers, as wide as this, and lets the back of the hat pass.
        #[serde(default)]
        clear: f32,
    },
    Swing {
        dir: V3,
        len: f32,
        stiff: f32,
        damp: f32,
        grav: f32,
    },
    Bob {
        amp: f32,
        freq: f32,
        #[serde(default)]
        spin: f32,
    },
}

/// What only hats have.
#[derive(Debug, Deserialize)]
struct Hat {
    /// Presses what is under it flat: above which height, how that falls to the front and the back,
    /// and how wide it is there.
    press: [Option<[f32; 4]>; BODIES],
    /// How high it goes over the middle of the head, for what floats above it.
    crown: [f32; BODIES],
    /// Classic's fin still shows.
    crest: bool,
    /// How far it tips, in degrees, when it meets what is on the back; and about which line.
    nape: f32,
    edge: [[f32; 2]; BODIES],
    behind: [Part; BODIES],
    /// Which of the edges that masks are made for is its own, from afar and up close.
    rims: [[usize; BODIES]; 2],
}

#[derive(Debug, Deserialize)]
struct Written {
    id: String,
    slot: Place,
    tucks: bool,
    moves: Vec<Move>,
    pivots: [Vec<V3>; BODIES],
    cape: Option<Vec<cape::Written>>,
    #[serde(flatten)]
    hat: Option<Hat>,
}

#[derive(Debug, Deserialize)]
struct Three<T> {
    hat: T,
    face: T,
    back: T,
}

impl<T> Three<T> {
    fn of(&self, place: Place) -> &T {
        match place {
            Place::Hat => &self.hat,
            Place::Face => &self.face,
            Place::Back => &self.back,
        }
    }
}

#[derive(Debug, Deserialize)]
struct Head {
    origins: Three<V3>,
    bones: Three<usize>,
    lower: [[f32; 2]; BODIES],
    items: Vec<Written>,
}

#[derive(Debug)]
pub struct Item {
    pub id: String,
    pub place: Place,
    /// A mask that goes on under a hat.
    tucks: bool,
    moves: Vec<Move>,
    pivots: [Vec<V3>; BODIES],
    /// As it hangs on each robot: finely, and less so.
    cape: Option<[Cut; 2]>,
    hat: Option<Hat>,
    /// The corners behind the head, from where it is worn.
    behind: [Vec<V3>; BODIES],
}

pub struct Wardrobe {
    pub items: Vec<Item>,
    origins: Three<V3>,
    bones: Three<usize>,
    /// How far back the waist and the seat of each robot stand.
    lower: [[f32; 2]; BODIES],
}

/// Something worn, by its number, and what its owner did to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gear {
    pub item: u16,
    pub tint: Option<Rgb>,
    /// With little lights.
    pub festive: bool,
}

static ALL: OnceLock<Wardrobe> = OnceLock::new();
static LIST: &[u8] = include_bytes!("../../../../assets/looks/wear.pack");
/// Steps of a metre in `behind`.
const GRID: f32 = 8192.0;

pub fn wardrobe() -> &'static Wardrobe {
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| Wardrobe::read().expect("the list is what the exporter writes"))
}

impl Wardrobe {
    fn read() -> Result<Wardrobe, String> {
        let mut pack = Pack::<Head>::read(LIST).map_err(|e| e.to_string())?;
        let written = std::mem::take(&mut pack.head.items);
        let items = written.into_iter().map(|w| {
            let corners = |part: Part| -> Vec<V3> {
                pack.shorts(part).as_chunks::<3>().0.iter().map(|p| p.map(|v| f32::from(v) / GRID)).collect()
            };
            let cuts = w.cape.map(|c| c.iter().map(|c| Cut::new(&pack, c)).collect::<Vec<_>>());
            Item {
                id: w.id,
                place: w.slot,
                tucks: w.tucks,
                moves: w.moves,
                pivots: w.pivots,
                cape: cuts.and_then(|c| c.try_into().ok()),
                behind: w.hat.as_ref().map_or_else(Default::default, |h| h.behind.map(corners)),
                hat: w.hat,
            }
        });
        let items = items.collect();
        Ok(Wardrobe { items, origins: pack.head.origins, bones: pack.head.bones, lower: pack.head.lower })
    }

    /// "hat.crown" …, if this program knows it.
    pub fn find(&self, id: &str) -> Option<u16> {
        self.items.iter().position(|i| i.id == id).map(|i| i as u16)
    }

    /// On the resting body.
    pub fn hat_origin(&self) -> V3 {
        self.origins.hat
    }

    pub fn item(&self, which: u16) -> Option<&Item> {
        self.items.get(usize::from(which))
    }
}

impl Item {
    /// Which of its shapes, when there is one for every edge of a hat above it: 0 without.
    pub fn rim(&self, hat: Option<&Item>, body: u8, close: bool) -> usize {
        let hat = hat.filter(|_| self.tucks).and_then(|h| h.hat.as_ref());
        hat.map_or(0, |h| h.rims[usize::from(close)][usize::from(body)])
    }

    pub fn press(&self, body: u8) -> Option<[f32; 4]> {
        self.hat.as_ref()?.press[usize::from(body)]
    }

    /// Whether the fin on the head goes away under it. Of the other robots the whole top is one.
    pub fn hides_crest(&self, body: u8) -> bool {
        self.hat.as_ref().is_some_and(|h| !h.crest || body != 0)
    }

    /// Where something that floats above a head has its middle: over the hat, and never lower than
    /// over a bare head. From where hats are worn.
    pub fn above(&self, body: u8) -> f32 {
        let origin = wardrobe().origins.hat[1];
        self.hat.as_ref().map_or(BARE, |h| (h.crown[usize::from(body)] - origin + 0.015).max(BARE))
    }

    /// The whole and its loose parts.
    pub fn parts(&self) -> usize {
        1 + self.moves.len()
    }

    pub fn is_cape(&self) -> bool {
        self.cape.is_some()
    }
}

pub const BARE: f32 = 0.09;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_worn_is_told_for_every_robot() {
        let all = wardrobe();
        assert!(all.items.len() > 60);
        for i in &all.items {
            assert!(i.moves.len() < PARTS, "{}", i.id);
            assert!(i.pivots.iter().all(|p| p.len() == i.moves.len()), "{}", i.id);
            assert_eq!(i.hat.is_some(), i.place == Place::Hat, "{}", i.id);
        }
        assert_eq!(all.items.iter().filter(|i| i.is_cape()).count(), 3);
    }
}
