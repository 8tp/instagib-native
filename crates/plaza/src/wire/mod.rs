//! What goes over the line in the Drive-in, as the web game writes it: `src/game/hub/protocol.ts`.

mod battle;
mod trade;

use std::collections::HashMap;

use ig_items::{Instance, Loadout, Tier};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use battle::*;
pub use trade::*;

/// The id of a connection, as everywhere in a match.
pub type Who = String;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    #[default]
    Everyone,
    Friends,
    Nobody,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Trade,
    Battle,
}

impl Kind {
    fn trade() -> Kind {
        Kind::Trade
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    You,
    They,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    You,
    They,
    Server,
}

// --- to the server

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum Say {
    #[serde(rename = "hub-enter")]
    Enter {
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// A friend's name, to land where they are.
        #[serde(skip_serializing_if = "Option::is_none")]
        with: Option<String>,
    },
    #[serde(rename = "hub-requests")]
    Requests { from: From },
    /// Something was touched while standing still or sitting.
    #[serde(rename = "hub-awake")]
    Awake,
    #[serde(rename = "hub-sit")]
    Sit { seat: usize },
    #[serde(rename = "hub-stand")]
    Stand,
    #[serde(rename = "hub-park")]
    Park { place: usize, show: Vec<String> },
    #[serde(rename = "hub-unpark")]
    Unpark,
    #[serde(rename = "hub-show")]
    Show { show: Vec<String> },
    /// The window at somebody's car. None: closed.
    #[serde(rename = "hub-car-look")]
    CarLook { place: Option<usize> },
    #[serde(rename = "hub-ask")]
    Ask {
        to: Who,
        #[serde(skip_serializing_if = "Option::is_none")]
        kind: Option<Kind>,
        /// A trade, asked at their car.
        #[serde(skip_serializing_if = "Option::is_none")]
        place: Option<usize>,
    },
    #[serde(rename = "hub-ask-back")]
    AskBack { id: i64 },
    #[serde(rename = "hub-answer")]
    Answer { id: i64, yes: bool },
    /// The whole of our half, every time.
    #[serde(rename = "hub-offer")]
    Offer { id: i64, items: Vec<String>, coins: i64 },
    #[serde(rename = "hub-ready")]
    Ready { id: i64, no: i64, on: bool },
    #[serde(rename = "hub-confirm")]
    Confirm { id: i64, no: i64 },
    #[serde(rename = "hub-wish")]
    Wish { id: i64, uid: String, on: bool },
    #[serde(rename = "hub-say")]
    Phrase { id: i64, phrase: String },
    #[serde(rename = "hub-close")]
    Close { id: i64 },
    #[serde(rename = "hub-battle-terms")]
    BattleTerms { id: i64, case_id: String, rounds: u32 },
    #[serde(rename = "hub-battle-agree")]
    BattleAgree { id: i64, no: i64, mine: String },
    #[serde(rename = "hub-battle-back")]
    BattleBack { id: i64 },
    #[serde(rename = "hub-battle-close")]
    BattleClose { id: i64 },
    #[serde(rename = "hub-battle-skip")]
    BattleSkip { id: i64 },
}

// --- from the server

/// May we trade, and if not, why.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Gate {
    pub ok: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub need: Option<f64>,
}

/// `joined.hub`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Joined {
    /// Positions a second it wants, and frames a second it sends.
    pub up: f64,
    pub down: f64,
    /// How many fit.
    pub people: u32,
    pub requests: From,
    pub gate: Gate,
    pub stalls: u32,
    pub secrets: Vec<String>,
    /// Our best time on the course in milliseconds. 0: none.
    pub best: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Person {
    pub id: Who,
    pub seat: u32,
    pub name: String,
    pub looks: Option<Loadout>,
    pub admin: bool,
    pub verified: bool,
    pub aim: Option<Value>,
    pub guest: bool,
    /// Past the gate, and takes requests from somebody.
    pub trades: bool,
    /// There are none where they play.
    pub no_battles: bool,
    /// Has a trade or a battle open, or sits at a machine.
    pub busy: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Statue {
    pub who: String,
    pub name: String,
    #[serde(default)]
    pub looks: Loadout,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub verified: bool,
    pub value: f64,
    #[serde(default)]
    pub week: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ForSale {
    /// Of the listing.
    pub id: i64,
    pub item: Instance,
    pub tier: Tier,
    pub price: i64,
    /// What it goes for.
    pub usual: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Stall {
    #[serde(flatten)]
    pub thing: ForSale,
    pub place: usize,
    pub seller: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub mode: String,
    pub map_id: String,
    pub players: Vec<String>,
    pub more: u32,
    pub bots: u32,
    pub seats: u32,
    pub ranked: bool,
    pub join: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Board {
    pub online: u32,
    pub here: u32,
    pub searching: u32,
    pub rooms: Vec<Room>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Time {
    pub name: String,
    pub ms: f64,
}

/// The last word about the course over the roofs.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum Run {
    Start {
        /// By the server's clock.
        at: f64,
    },
    Gate {
        n: u32,
        of: u32,
        ms: f64,
    },
    Done {
        ms: f64,
        best: bool,
        medal: u32,
        place: u32,
    },
    Off,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Found {
    pub what: String,
    pub id: String,
    pub n: u32,
    pub of: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Car {
    pub place: usize,
    pub who: Who,
    pub car: String,
    /// In the owner's order.
    pub show: Vec<ForSale>,
    /// How many things they have on sale, these included.
    pub sale: u32,
    /// By the server's clock: when it was parked.
    pub at: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Sold {
    pub place: usize,
    pub thing: ForSale,
    #[serde(default)]
    pub to: Option<Who>,
    /// Only to whoever sold it: after the Market's fee.
    #[serde(default)]
    pub got: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SeatNow {
    pub seat: usize,
    pub who: Option<Who>,
    #[serde(default)]
    pub on: bool,
}

/// The steps of a win, each clearly more than the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shown {
    Win,
    Good,
    Big,
    Jackpot,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Win {
    pub seat: usize,
    pub who: Who,
    pub name: String,
    pub what: Shown,
    /// Only of a big one and a jackpot.
    #[serde(default)]
    pub coins: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Last {
    pub name: String,
    pub game: String,
    pub coins: i64,
    #[serde(default)]
    pub jackpot: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Corner {
    /// With it comes all of it.
    pub open: Option<bool>,
    pub seats: Option<Vec<SeatNow>>,
    pub wins: Option<Vec<Win>>,
    pub pots: Option<HashMap<String, f64>>,
    pub last: Option<Vec<Last>>,
}

/// Everything the server says about the Drive-in.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "type")]
pub enum Heard {
    #[serde(rename = "hub-meta")]
    Meta { players: Vec<Person> },
    /// The server's `peer-left`, as our own line passes it on.
    #[serde(rename = "hub-left")]
    Left { id: Who },
    #[serde(rename = "hub-requests")]
    Requests { from: From },
    #[serde(rename = "hub-out")]
    Out { why: String },
    #[serde(rename = "hub-statues")]
    Statues { statues: Vec<Statue> },
    #[serde(rename = "hub-stalls")]
    Stalls { stalls: Vec<Stall> },
    #[serde(rename = "hub-board")]
    Board(Board),
    #[serde(rename = "hub-times")]
    Times { times: Vec<Time> },
    #[serde(rename = "hub-run")]
    Run(Run),
    #[serde(rename = "hub-found")]
    Found(Found),
    #[serde(rename = "hub-cars")]
    Cars {
        cars: Vec<Car>,
        #[serde(default)]
        gone: Vec<usize>,
    },
    #[serde(rename = "hub-park-no")]
    ParkNo { place: usize, why: String },
    #[serde(rename = "hub-car-list")]
    CarList { place: usize, who: Who, things: Vec<ForSale> },
    #[serde(rename = "hub-sold")]
    Sold(Box<Sold>),
    #[serde(rename = "hub-corner")]
    Corner(Corner),
    #[serde(rename = "hub-sit-no")]
    SitNo { seat: usize, why: String },
    #[serde(rename = "hub-ask")]
    Ask(Asks),
    #[serde(rename = "hub-asked")]
    Asked(Asked),
    #[serde(rename = "hub-ask-end")]
    AskEnd { id: i64, why: String },
    #[serde(rename = "hub-ask-no")]
    AskNo(AskNo),
    #[serde(rename = "hub-trade")]
    Trade(Box<Trade>),
    #[serde(rename = "hub-trade-no")]
    TradeNo(TradeNo),
    #[serde(rename = "hub-trade-end")]
    TradeEnd(Box<TradeEnd>),
    #[serde(rename = "hub-trade-say")]
    Said { id: i64, from: Side, phrase: String },
    #[serde(rename = "hub-battle")]
    Battle(Box<Terms>),
    #[serde(rename = "hub-battle-no")]
    BattleNo(BattleNo),
    #[serde(rename = "hub-battle-end")]
    BattleEnd(BattleEnd),
    #[serde(rename = "hub-battle-show")]
    BattleShow(Box<BattleShow>),
    #[serde(rename = "hub-battle-done")]
    BattleDone {
        id: i64,
        #[serde(default)]
        got: Vec<String>,
    },
    #[serde(rename = "hub-battles")]
    Battles {
        battles: Vec<Seen>,
        #[serde(default)]
        gone: Vec<i64>,
    },
}

impl Heard {
    /// None: nothing of ours, or nothing this version can read.
    pub fn read(kind: &str, message: &Value) -> Option<Heard> {
        if !kind.starts_with("hub-") {
            return None;
        }
        Heard::deserialize(message).map_err(|e| eprintln!("{kind}: {e}")).ok()
    }
}
