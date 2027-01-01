//! A case battle: its terms, and the show.

use ig_items::{Instance, Look, Quality, Tier};
use serde::Deserialize;

use super::{By, Side, Who, With};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Stopped {
    pub why: String,
    pub whose: Side,
    #[serde(default)]
    pub need: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Terms {
    pub id: i64,
    /// Of these terms. Agree has to name it.
    pub no: i64,
    pub with: With,
    pub case_id: String,
    pub rounds: u32,
    /// What each of the two pays, all rounds together.
    pub cost: i64,
    /// Who changed them last.
    pub by: Option<Side>,
    pub agree_from: f64,
    pub you: bool,
    pub they: bool,
    pub purse: i64,
    /// Battles the two can have today.
    pub left: i64,
    /// With these terms it can't begin.
    #[serde(default)]
    pub stopped: Option<Stopped>,
    /// We asked: ours is the first case of each round, and our number stands first in the draw.
    pub first: bool,
    /// SHA-256 of the server's number, fixed before either of us sends theirs.
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BattleNo {
    pub id: i64,
    pub what: String,
    pub why: String,
    #[serde(default)]
    pub whose: Option<Side>,
    #[serde(default)]
    pub need: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BattleEnd {
    pub id: i64,
    pub why: String,
    pub by: By,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Drop {
    pub item: Instance,
    pub tier: Tier,
    /// What Salvage pays for it.
    pub value: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Round {
    pub you: Drop,
    pub they: Drop,
}

impl Round {
    pub fn of(&self, side: Side) -> &Drop {
        match side {
            Side::You => &self.you,
            Side::They => &self.they,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Sum {
    pub you: i64,
    pub they: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Fair {
    pub hash: String,
    pub secret: String,
    pub yours: String,
    pub n: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Won {
    You,
    They,
    /// The same value: everybody keeps their own.
    Both,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BattleShow {
    pub id: i64,
    /// Its number in the log.
    pub battle: i64,
    pub case_id: String,
    pub rounds: Vec<Round>,
    pub sum: Sum,
    pub won: Won,
    /// By the server's clock.
    pub start_at: f64,
    pub end_at: f64,
    pub coins: i64,
    pub fair: Fair,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SeenDrop {
    pub look: Look,
    #[serde(default)]
    pub quality: Vec<Quality>,
    pub tier: Tier,
    pub value: i64,
}

/// One of the two of a battle, as everybody sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    A,
    B,
}

impl End {
    pub const BOTH: [End; 2] = [End::A, End::B];

    pub fn other(self) -> End {
        match self {
            End::A => End::B,
            End::B => End::A,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeenWon {
    A,
    B,
    Both,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SeenRound {
    pub a: SeenDrop,
    pub b: SeenDrop,
}

impl SeenRound {
    pub fn of(&self, end: End) -> &SeenDrop {
        match end {
            End::A => &self.a,
            End::B => &self.b,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Named {
    pub id: Who,
    pub name: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl std::convert::From<Point> for [f64; 3] {
    fn from(p: Point) -> [f64; 3] {
        [p.x, p.y, p.z]
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub id: i64,
    pub a: Named,
    pub b: Named,
    /// The middle between the two on the floor, and which way `a` looks at `b`.
    pub at: Point,
    pub yaw: f64,
    pub case_id: String,
    pub rounds: u32,
    pub start_at: f64,
    /// The rounds whose reels have begun to turn so far, never more.
    pub drops: Vec<SeenRound>,
    /// When the last one is known.
    #[serde(default)]
    pub won: Option<SeenWon>,
}

impl Seen {
    pub fn of(&self, end: End) -> &Named {
        match end {
            End::A => &self.a,
            End::B => &self.b,
        }
    }
}
