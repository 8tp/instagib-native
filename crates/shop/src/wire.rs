//! What the server answers to the shop's pages: `src/economy/api.ts`.

use std::collections::HashMap;

use ig_items::{Instance, Loadout, Tier};
use serde::{Deserialize, Serialize};

/// Where the inventory is asked for. The desk keeps one type for each address, and other pages may
/// ask for the same with theirs, so this one is ours; the server does not look at the end of it.
pub const INVENTORY: &str = "/inventory?for=shop";
pub const CASES: &str = "/cases";
pub const SHELF: &str = "/shelf";
pub const MINE: &str = "/market/mine";
pub const TRADES: &str = "/trades";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Inventory {
    /// What one has, and what of it is for sale.
    pub items: Vec<Instance>,
    /// By slot: a copy's uid, or "def:" and an id.
    pub equipped: HashMap<String, String>,
    pub looks: Loadout,
    pub credits: u64,
    pub free_rolls: u32,
    pub entitlements: Vec<String>,
    /// How far a look that grows has come.
    pub ranks: HashMap<String, u32>,
    /// What one has earned on the Top Shelf and not looked at. None: nothing earned yet.
    pub shelf: Option<u32>,
    pub hall_shut: bool,
}

impl Inventory {
    pub fn item(&self, uid: &str) -> Option<&Instance> {
        self.items.iter().find(|i| i.uid == uid)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    pub id: u64,
    pub price: u32,
    #[serde(default)]
    pub seller: String,
    pub item: Instance,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Found {
    pub listings: Vec<Listing>,
    pub total: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub listings: Vec<Listing>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sale {
    pub price: u32,
    pub quality: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sales {
    /// The newest first.
    pub sales: Vec<Sale>,
    pub suggested: Option<f64>,
}

impl Sales {
    /// The last one like it: a plain hat says nothing about one with an effect.
    pub fn last_like(&self, item: &Instance) -> Option<u32> {
        let same = |s: &&Sale| {
            let kind = |q| serde_json::from_value(serde_json::Value::from(q)).is_ok_and(|q| item.quality.contains(&q));
            s.quality.len() == item.quality.len() && s.quality.iter().all(|q| kind(q.as_str()))
        };
        self.sales.iter().find(same).map(|s| s.price)
    }

    pub fn usual(&self) -> Option<u32> {
        self.suggested.map(|v| v.round() as u32)
    }
}

/// One thing on the Top Shelf.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct OnShelf {
    pub id: String,
    pub have: f64,
    pub own: bool,
    pub fresh: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TopShelf {
    pub list: Vec<OnShelf>,
}

/// What comes back when something was done: each answer has some of it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Receipt {
    pub credits: Option<u64>,
    pub item: Option<Instance>,
    pub listing: Option<Listing>,
    /// Turned into coins.
    pub removed: Vec<String>,
    pub gained: u64,
    pub free_rolls: Option<u32>,
    pub tier: Option<Tier>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Worn {
    pub equipped: HashMap<String, String>,
    pub looks: Loadout,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Pending,
    Accepted,
    Declined,
    Cancelled,
    Expired,
}

/// What one of the two gives.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Side {
    pub items: Vec<Instance>,
    pub credits: u64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub id: u64,
    pub from: String,
    pub to: String,
    /// From whoever made the offer, and what they ask for.
    pub give: Side,
    pub get: Side,
    #[serde(default)]
    pub note: String,
    pub state: State,
    #[serde(default)]
    pub expires_at: f64,
}

/// Whether we may trade.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Gate {
    pub ok: bool,
    pub reason: String,
    pub need: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Trades {
    pub incoming: Vec<Trade>,
    pub outgoing: Vec<Trade>,
    pub history: Vec<Trade>,
    pub gate: Gate,
}

/// An offer of our own, as it is sent.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub to: String,
    pub give_items: Vec<String>,
    pub give_credits: u64,
    pub get_items: Vec<String>,
    pub get_credits: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl Offer {
    /// This trade is what became of it.
    pub fn is(&self, t: &Trade) -> bool {
        let same = |side: &Side, uids: &[String], credits| {
            side.credits == credits
                && side.items.len() == uids.len()
                && side.items.iter().all(|i| uids.contains(&i.uid))
        };
        same(&t.give, &self.give_items, self.give_credits) && same(&t.get, &self.get_items, self.get_credits)
    }
}

/// What somebody else has to trade.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Theirs {
    pub name: String,
    pub items: Vec<Instance>,
    pub can_trade: bool,
}
