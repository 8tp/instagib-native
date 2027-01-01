//! What the pages ask the server's `/api` for. The questions carry a word of their own, so that no
//! other page's answer to the same one comes in another shape.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use ig_desk::Desk;
use ig_items::{Instance, Loadout};
use serde::Deserialize;
use serde_json::Value;

use super::goods::{Pile, piles_of};

pub const INVENTORY: &str = "/inventory?for=plaza";
/// Somebody's card may change while they are here.
const CARD: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Inventory {
    pub items: Vec<Instance>,
    /// By slot: a copy's uid, or "def:" and an id.
    pub equipped: HashMap<String, String>,
    pub looks: Loadout,
    pub credits: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Theirs {
    pub items: Vec<Instance>,
}

/// How often a copy changed hands, and for what it was last sold.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Facts {
    pub trades: u32,
    pub last: Option<Price>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Price {
    pub price: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Carded {
    card: Card,
}

/// `CardPayload` of `src/game/types.ts`: what of somebody's card is shown here.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Card {
    pub level: u32,
    pub style: String,
    pub border: Option<String>,
    pub fx: Option<String>,
    pub emblem: Option<String>,
    pub name_color: Option<String>,
    pub font: Option<String>,
    pub title: Option<String>,
    pub pins: Vec<String>,
}

impl Card {
    /// As it comes with a request.
    pub fn of(v: Option<&Value>) -> Option<Card> {
        v.and_then(|v| Card::deserialize(v).ok())
    }
}

/// A name as a part of an address.
pub fn escaped(name: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b);
    name.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

fn inventory_of(name: &str) -> String {
    format!("/players/{}/inventory?for=plaza", escaped(name))
}

fn facts_of(uid: &str) -> String {
    format!("/hub/item/{}", escaped(uid))
}

pub fn card(desk: &mut Desk, name: &str) -> Option<Card> {
    let path = format!("/players/{}/card?for=plaza", escaped(name));
    desk.get_within::<Carded>(&path, CARD).now.map(|c| c.card.clone())
}

pub fn ours(desk: &mut Desk) -> Option<Arc<Inventory>> {
    desk.get::<Inventory>(INVENTORY).now
}

pub fn facts(desk: &mut Desk, uid: &str) -> Option<Arc<Facts>> {
    desk.get::<Facts>(&facts_of(uid)).now
}

/// Something has changed hands: what is known of it, and of what anybody has, is old.
pub fn moved<'a>(desk: &mut Desk, uids: impl Iterator<Item = &'a str>) {
    for uid in uids {
        desk.forget(&facts_of(uid));
    }
    desk.refresh("/inventory");
    desk.refresh("/market");
}

/// The same when coins were paid, or cases came.
pub fn spent(desk: &mut Desk) {
    desk.refresh("/inventory");
}

/// Somebody has not got something any more.
pub fn look_again(desk: &mut Desk, they: Option<&str>) {
    match they {
        Some(name) => desk.refresh(&inventory_of(name)),
        None => desk.refresh("/inventory"),
    }
}

/// The piles of one of the two. They are sorted only when the server has said something else.
#[derive(Debug, Default)]
pub struct Shelf {
    /// Kept: another answer never lies where this one was.
    from: Option<Arc<dyn Any + Send + Sync>>,
    pub piles: Option<Vec<Pile>>,
}

impl Shelf {
    fn take(&mut self, from: Arc<dyn Any + Send + Sync>, piles: impl FnOnce() -> Vec<Pile>) {
        if self.piles.is_none() || self.from.as_ref().is_none_or(|was| !Arc::ptr_eq(was, &from)) {
            (self.from, self.piles) = (Some(from), Some(piles()));
        }
    }

    pub fn ours(&mut self, desk: &mut Desk) {
        if let Some(i) = ours(desk) {
            self.take(i.clone(), || piles_of(&i.items, &i.equipped.values().cloned().collect()));
        }
    }

    pub fn theirs(&mut self, desk: &mut Desk, name: &str) {
        if let Some(i) = desk.get::<Theirs>(&inventory_of(name)).now {
            self.take(i.clone(), || piles_of(&i.items, &HashSet::new()));
        }
    }
}
