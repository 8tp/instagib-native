//! What goes over the line at a machine, as the web game writes it: `src/game/casino/protocol.ts`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Popcorn,
    /// The Late Show.
    Double,
    Overcharge,
    Poker,
    Mines,
    Blackjack,
    Drop,
}

impl Game {
    pub const ALL: [Game; 7] =
        [Game::Popcorn, Game::Double, Game::Overcharge, Game::Poker, Game::Mines, Game::Blackjack, Game::Drop];

    pub fn name(self) -> &'static str {
        match self {
            Game::Popcorn => "popcorn",
            Game::Double => "double",
            Game::Overcharge => "overcharge",
            Game::Poker => "poker",
            Game::Mines => "mines",
            Game::Blackjack => "blackjack",
            Game::Drop => "drop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    Low,
    Middle,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Film {
    Western,
    Monster,
}

impl Film {
    pub const ALL: [Film; 2] = [Film::Western, Film::Monster];

    pub fn name(self) -> &'static str {
        match self {
            Film::Western => "western",
            Film::Monster => "monster",
        }
    }
}

/// What is chosen besides the bet: `risk` and `rows` for Drop, `mines` for the Minefield.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub risk: Option<Risk>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub rows: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub mines: Option<u32>,
}

// --- to the server

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum Say {
    /// Where are we? After sitting down and after a lost line.
    #[serde(rename = "casino")]
    Where,
    #[serde(rename = "casino-bet")]
    Bet {
        n: i64,
        game: Game,
        bet: i64,
        #[serde(flatten)]
        how: Choice,
    },
    #[serde(rename = "casino-move")]
    Move {
        n: i64,
        step: i64,
        #[serde(rename = "move")]
        what: String,
    },
}

impl Say {
    /// Of a bet or a move: the round it is about.
    pub fn number(&self) -> Option<i64> {
        match self {
            Say::Where => None,
            Say::Bet { n, .. } | Say::Move { n, .. } => Some(*n),
        }
    }
}

// --- from the server

/// One roll of the reels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Spin {
    pub stops: Vec<usize>,
    /// Hundredths of the bet, `times` counted.
    pub pays: i64,
    /// The places (reel · 3 + row) where a Wild stands, the ones just landed with them.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub stay: Option<Vec<usize>>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub times: Option<i64>,
    /// Rolls it added.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub more: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Show {
    /// It opened with so many.
    pub rolls: u32,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub film: Option<Film>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub pays: Option<i64>,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub sold_out: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    Blackjack,
    Won,
    Even,
    Lost,
}

/// A card: 13 ranks from two to ace, in clubs, diamonds, hearts and spades.
pub type Card = u8;

pub fn rank(card: Card) -> u8 {
    card % 13
}

pub fn suit(card: Card) -> u8 {
    card / 13
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub bet: i64,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub end: Option<End>,
}

/// What a round shows. What is still hidden is not in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spins: Option<Vec<Spin>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub show: Option<Show>,
    /// Coins, and only when it fell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jackpot: Option<i64>,
    /// 'l' or 'r' for each row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pocket: Option<usize>,
    /// Spots of the lawn, in the order they were dug.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<Vec<usize>>,
    /// What it pays now and after the next one, in hundredths of the bet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub now: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<i64>,
    /// Where the mines were, once it is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub laid: Option<Vec<usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<Card>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hand: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held: Option<Vec<usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub house: Option<Vec<Card>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hands: Option<Vec<Hand>>,
    /// The hand that is played.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
}

/// What somebody has, and may still lose today.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub struct Purse {
    pub coins: i64,
    /// Hundredths of a coin that make no whole one yet.
    pub change: i64,
    pub left: i64,
    /// When that starts again.
    #[serde(default)]
    pub day: f64,
}

/// Why a round ended that nobody ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum By {
    Time,
    Closed,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Round {
    pub n: i64,
    pub step: i64,
    pub game: Game,
    pub bet: i64,
    #[serde(flatten)]
    pub how: Choice,
    /// Coins, with what a double or a split added.
    pub staked: i64,
    pub done: bool,
    /// The moves there are, without their spot, cards or film.
    pub can: Vec<String>,
    pub view: View,
    /// Hundredths of a coin, the jackpot with them. 0 until it is done.
    pub won: i64,
    #[serde(flatten)]
    pub purse: Purse,
    /// The number of the next bet.
    pub next: i64,
    #[serde(default)]
    pub by: Option<By>,
}

impl Round {
    pub fn may(&self, what: &str) -> bool {
        !self.done && self.can.iter().any(|c| c == what)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct State {
    /// The corner's switch.
    pub open: bool,
    #[serde(flatten)]
    pub purse: Purse,
    pub next: i64,
    /// The open one of the game we sit at.
    pub round: Option<Round>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    Closed,
    Seat,
    Gate,
    Bet,
    Coins,
    Limit,
    Open,
    Old,
    Move,
    Fast,
    Error,
    /// A newer server's.
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asked {
    Bet,
    Move,
}

/// It was not played, and nothing was taken.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct No {
    pub what: Asked,
    pub n: i64,
    pub why: Why,
    #[serde(default)]
    pub next: Option<i64>,
    /// None: it says nothing of a round. Some(None): there is none.
    #[serde(default, deserialize_with = "told")]
    pub round: Option<Option<Round>>,
    /// The same may be sent again after so long.
    #[serde(default)]
    pub ms: Option<f64>,
    #[serde(default)]
    pub coins: Option<i64>,
    #[serde(default)]
    pub change: Option<i64>,
    #[serde(default)]
    pub left: Option<i64>,
    #[serde(default)]
    pub day: Option<f64>,
}

/// A field that is there and null is something else than one that is not.
fn told<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

// --- past rounds, and what was promised: /api/casino

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Fair {
    /// Our own number.
    pub yours: String,
    /// Of the secret that is in use.
    pub hash: String,
    pub next: i64,
}

/// The answer to having the secret shown.
#[derive(Clone, Debug, Deserialize)]
pub struct Shown {
    pub now: Fair,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Past {
    pub n: i64,
    /// When, in milliseconds.
    pub at: f64,
    pub game: Game,
    pub bet: i64,
    #[serde(flatten)]
    pub how: Choice,
    pub staked: i64,
    pub won: i64,
    pub jackpot: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Rounds {
    pub rounds: Vec<Past>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PastRound {
    #[serde(flatten)]
    pub past: Past,
    pub moves: Vec<String>,
    pub view: View,
    pub yours: String,
    /// None while it is in use.
    pub secret: Option<String>,
}
