//! Asking somebody, and a trade.

use ig_items::{Instance, Quality};
use serde::Deserialize;
use serde_json::Value;

use super::{By, Kind, Side, Who};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Asker {
    pub id: Who,
    pub name: String,
    #[serde(default)]
    pub friend: bool,
    #[serde(default)]
    pub card: Option<Value>,
}

/// Somebody asks us.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Asks {
    pub id: i64,
    #[serde(default = "Kind::trade")]
    pub kind: Kind,
    #[serde(default)]
    pub place: Option<usize>,
    pub from: Asker,
    pub until: f64,
}

/// We have asked somebody.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Asked {
    pub id: i64,
    #[serde(default = "Kind::trade")]
    pub kind: Kind,
    pub to: Who,
    pub name: String,
    pub until: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AskNo {
    #[serde(default = "Kind::trade")]
    pub kind: Kind,
    pub to: Who,
    pub why: String,
    #[serde(default)]
    pub need: Option<f64>,
    #[serde(default)]
    pub until: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Half {
    pub items: Vec<Instance>,
    pub coins: i64,
    /// What came with the last change.
    pub fresh: Vec<String>,
    /// The last change was to the coins: what stood there.
    pub coins_were: Option<i64>,
    /// More has stood there in this trade: the most of it.
    pub coins_top: Option<i64>,
    /// Was offered in this trade and isn't any more.
    pub taken: Vec<Instance>,
    /// What the other one would like of theirs.
    pub wished: Vec<String>,
    pub ready: bool,
    pub confirmed: bool,
}

/// About what we give and get.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Warning {
    Nothing,
    MuchMore { give: f64, get: f64 },
    CoinsDown { was: i64, now: i64 },
    Swapped { uid: String, was: String, quality: Vec<Quality>, was_quality: Vec<Quality> },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct With {
    pub id: Who,
    pub name: String,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub friend: bool,
    #[serde(default)]
    pub card: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub id: i64,
    /// Of the offer. Ready and Confirm have to name it.
    pub no: i64,
    pub with: With,
    pub you: Half,
    pub they: Half,
    /// By the server's clock: Ready counts from then on.
    pub ready_from: f64,
    /// Both are ready: the last page.
    pub locked: bool,
    pub confirm_from: f64,
    pub purse: i64,
    /// What both halves together may hold today.
    pub coins_max: i64,
    #[serde(default)]
    pub warn: Vec<Warning>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TradeNo {
    pub id: i64,
    pub what: String,
    pub why: String,
    #[serde(default)]
    pub whose: Option<Side>,
    #[serde(default)]
    pub uid: Option<String>,
    #[serde(default)]
    pub need: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Gone {
    pub items: Vec<Instance>,
    pub coins: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TradeEnd {
    pub id: i64,
    pub why: String,
    pub by: By,
    /// Its number on the Trades page.
    #[serde(default)]
    pub trade: Option<i64>,
    #[serde(default)]
    pub gave: Option<Gone>,
    #[serde(default)]
    pub got: Option<Gone>,
    #[serde(default)]
    pub coins: Option<i64>,
}
