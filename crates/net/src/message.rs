//! The rare messages, which are JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

use crate::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Ffa,
    Duel,
    Tdm,
    /// One this client does not know. It says so in its `hello` and is not sent there, but the list
    /// of rooms names them all.
    Other,
}

impl Mode {
    pub const PLAYED: [Mode; 3] = [Mode::Ffa, Mode::Tdm, Mode::Duel];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Ffa => "ffa",
            Mode::Duel => "duel",
            Mode::Tdm => "tdm",
            Mode::Other => "other",
        }
    }
}

impl<'de> Deserialize<'de> for Mode {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Mode, D::Error> {
        let name = std::borrow::Cow::<str>::deserialize(from)?;
        Ok(Mode::PLAYED.into_iter().find(|m| m.name() == name).unwrap_or(Mode::Other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl From<Point> for [f64; 3] {
    fn from(p: Point) -> [f64; 3] {
        [p.x, p.y, p.z]
    }
}

/// Who somebody is. It changes rarely, so it is not in the snapshots.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: Id,
    /// Their number in the snapshots of this room.
    pub seat: Option<u8>,
    pub name: String,
    #[serde(default)]
    pub bot: bool,
    pub team: Option<u8>,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub looks: Looks,
}

/// What they wear, as far as this client can show it.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Looks {
    pub dye: Option<Worn>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Worn {
    #[serde(rename = "d", default)]
    pub id: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub mode: Mode,
    pub map_id: String,
    pub players: u32,
    #[serde(default)]
    pub bots: u32,
    pub capacity: u32,
    pub joinable: bool,
}

/// How the match stands besides the scores.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    #[serde(default)]
    pub frag_limit: u32,
    /// The server's clock, 0 while none runs.
    #[serde(default)]
    pub ends_at: f64,
    /// Time is up, and the next kill wins.
    #[serde(default)]
    pub overtime: bool,
    /// Kills of those who have left still count for their team.
    pub team_base: Option<[u32; 2]>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub room_id: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub ranked: bool,
    pub team: Option<u8>,
    pub map_id: String,
    pub spawn: Point,
    #[serde(flatten)]
    pub rules: Rules,
    pub resume_at: Option<f64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Kill {
    pub killer_id: Id,
    pub killer_name: String,
    pub victim_id: Id,
    pub victim_name: String,
    pub headshot: bool,
    #[serde(default)]
    pub first_blood: bool,
    pub victim_pos: Point,
    /// Where the victim comes back once their killcam is over.
    pub respawn_pos: Point,
    /// What it paid, by reason. Only the shooter is told.
    #[serde(default)]
    pub xp: Vec<Paid>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Paid {
    pub xp: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FromServer {
    Welcome {
        client_id: Id,
        server_time: f64,
        resume_token: Option<String>,
    },
    Pong {
        ts: f64,
        server_time: f64,
    },
    Rooms {
        rooms: Vec<Room>,
    },
    Created {
        room_id: String,
    },
    Matched {
        room_id: String,
    },
    Joined(Joined),
    JoinFailed {
        reason: String,
        why: Option<String>,
    },
    Match(Rules),
    Meta {
        players: Vec<Profile>,
    },
    PeerLeft {
        client_id: Id,
    },
    Kill(Kill),
    Respawn {
        x: f64,
        y: f64,
        z: f64,
    },
    Beam {
        id: Id,
        ox: f64,
        oy: f64,
        oz: f64,
        ex: f64,
        ey: f64,
        ez: f64,
    },
    Chat {
        name: String,
        text: String,
    },
    VoteStart {
        options: Vec<String>,
        /// What is played on each. None: what is played now.
        modes: Option<Vec<Mode>>,
        ends_at: f64,
        #[serde(default)]
        duration_ms: f64,
        winner_id: Option<Id>,
        winner_team: Option<u8>,
    },
    VoteUpdate {
        counts: BTreeMap<String, u32>,
        #[serde(default)]
        by: BTreeMap<String, String>,
    },
    VoteResult {
        map_id: String,
        mode: Option<Mode>,
        team: Option<u8>,
        resume_at: f64,
        spawn: Option<Point>,
    },
    Error {
        message: String,
    },
    /// Newer than this client, or nothing it shows.
    #[serde(other)]
    Unknown,
}
