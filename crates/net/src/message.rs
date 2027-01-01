//! The rare messages, which are JSON.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer};

use ig_items::{Loadout, Look};

use crate::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Ffa,
    Duel,
    Tdm,
    /// King of the Hill. Scores count its seconds.
    Hill,
    /// The Drive-in: a place, and nothing of a match.
    Hub,
    /// One this client does not know. It says so in its `hello` and is not sent there, but the list
    /// of rooms names them all.
    Other,
}

impl Mode {
    /// Those one can choose.
    pub const PLAYED: [Mode; 3] = [Mode::Ffa, Mode::Tdm, Mode::Duel];
    /// Those the server may put us into: the hill comes by vote, and on its nights.
    pub const KNOWN: [Mode; 4] = [Mode::Ffa, Mode::Tdm, Mode::Duel, Mode::Hill];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Ffa => "ffa",
            Mode::Duel => "duel",
            Mode::Tdm => "tdm",
            Mode::Hill => "hill",
            Mode::Hub => "hub",
            Mode::Other => "other",
        }
    }
}

impl<'de> Deserialize<'de> for Mode {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Mode, D::Error> {
        let name = std::borrow::Cow::<str>::deserialize(from)?;
        let known = [Mode::Ffa, Mode::Tdm, Mode::Duel, Mode::Hill, Mode::Hub];
        Ok(known.into_iter().find(|m| m.name() == name).unwrap_or(Mode::Other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Which way one looks there, for a place to come back to.
    pub yaw: Option<f64>,
}

impl From<Point> for [f64; 3] {
    fn from(p: Point) -> [f64; 3] {
        [p.x, p.y, p.z]
    }
}

/// More letters than any name may have.
const NAME: usize = 32;

/// On one line, and as long as a name can be.
fn name<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    let name = String::deserialize(from)?;
    let plain = |c: char| !c.is_control() && !matches!(c, '\u{2028}' | '\u{2029}');
    Ok(name.chars().filter(|c| plain(*c)).take(NAME).collect())
}

/// One of the two there are, or none.
fn team<'de, D: Deserializer<'de>>(from: D) -> Result<Option<u8>, D::Error> {
    Ok(Option::<u8>::deserialize(from)?.filter(|t| *t < 2))
}

/// What they aim with: "pad", or nothing of note.
fn pad<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(Option::<String>::deserialize(from)?.is_some_and(|kind| kind == "pad"))
}

/// Who somebody is. It changes rarely, so it is not in the snapshots.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: Id,
    /// Their number in the snapshots of this room.
    pub seat: Option<u8>,
    #[serde(deserialize_with = "name")]
    pub name: String,
    #[serde(default)]
    pub bot: bool,
    #[serde(default, deserialize_with = "team")]
    pub team: Option<u8>,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub verified: bool,
    /// They aim with a controller.
    #[serde(default, rename = "aim", deserialize_with = "pad")]
    pub pad: bool,
    #[serde(default)]
    pub looks: Loadout,
    /// As a code of the web game's, for whoever watches them.
    #[serde(default)]
    pub crosshair: String,
    /// Shots at somebody who was there to be hit, and those that did, as the server counts.
    #[serde(default)]
    pub shots: u32,
    #[serde(default)]
    pub landed: u32,
}

/// A line of the chat.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Said {
    pub name: String,
    /// The font of their name: "font.pixel".
    pub font: Option<String>,
    pub text: String,
    pub admin: bool,
    pub verified: bool,
}

/// Somebody's whole match, as it stood at the end.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Standing {
    pub id: Id,
    pub frags: u16,
    pub deaths: u16,
    #[serde(default)]
    pub shots: u32,
    #[serde(default)]
    pub landed: u32,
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
    /// On the hill there are two teams as soon as enough people fight for it.
    #[serde(default)]
    pub teams: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub room_id: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub ranked: bool,
    #[serde(default, deserialize_with = "team")]
    pub team: Option<u8>,
    pub map_id: String,
    pub spawn: Point,
    #[serde(flatten)]
    pub rules: Rules,
    pub resume_at: Option<f64>,
    /// How much help a stick gets in here. An old server says nothing.
    pub assist: Option<serde_json::Value>,
}

/// A rectangle on a floor, and the air over it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Place {
    pub id: String,
    /// The middle, on the floor.
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Along x and along z.
    pub w: f64,
    pub d: f64,
}

/// Where the hill is, and whose. Its points are everybody's scores.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hill {
    pub hill: Place,
    /// Where it goes, from a while before it does.
    pub next: Option<Place>,
    /// The server's clock.
    pub moves_at: f64,
    /// Who gets the points.
    pub by: Option<Id>,
    /// While it is contested, one of those who want it from them.
    pub vs: Option<Id>,
    /// Whose it is where there are teams.
    #[serde(default, deserialize_with = "team")]
    pub team: Option<u8>,
    #[serde(default)]
    pub contested: bool,
}

/// The match we watch, and are no part of.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Watched {
    pub room_id: String,
    #[serde(default)]
    pub mode: Mode,
    pub map_id: String,
    #[serde(flatten)]
    pub rules: Rules,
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
    /// The victim's feet where the shooter saw and hit them.
    pub hit_pos: Option<Point>,
    /// What the shot was, for the choice of the best play.
    pub shot: Option<ShotFacts>,
    /// It cleared the hill, or came from it.
    pub hill: Option<OnHill>,
    /// How whoever it was falls apart: what the shooter has on for it, as the server has checked it.
    pub finisher: Option<String>,
    /// The card of the shooter, as the server knows it.
    pub killer_card: Option<serde_json::Value>,
    /// When, by the server's clock. The play of the match is named by it.
    pub t: Option<f64>,
}

/// As `ShotFacts` of the web's `replay-pick.ts`.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShotFacts {
    pub dist: f64,
    pub speed: f64,
    pub air: f64,
    pub victim_speed: f64,
    pub victim_air: f64,
    pub flick: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OnHill {
    Clear,
    Hold,
    #[serde(other)]
    Other,
}

/// The one play the whole room watches once the match is over: whose, and the times of their kills.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayPick {
    pub star_id: Id,
    pub times: Vec<f64>,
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
        /// Found by the ranked search, which a page watches over.
        #[serde(default)]
        ranked: bool,
    },
    Joined(Joined),
    /// The same from now on, in this match.
    Assist {
        assist: serde_json::Value,
    },
    JoinFailed {
        reason: String,
        why: Option<String>,
    },
    Spectating(Watched),
    SpectateFailed {},
    SpectateEnded {},
    Match(Rules),
    Hill(Hill),
    Meta {
        players: Vec<Profile>,
    },
    /// At the Drive-in, of those who are new or have changed.
    HubMeta {
        players: Vec<Profile>,
    },
    PeerLeft {
        client_id: Id,
    },
    Kill(Kill),
    Respawn(Point),
    /// Our own count, after every shot.
    Tally {
        shots: u32,
        landed: u32,
    },
    Beam {
        id: Id,
        ox: f64,
        oy: f64,
        oz: f64,
        ex: f64,
        ey: f64,
        ez: f64,
        /// Their count, this one included.
        shots: Option<u32>,
        #[serde(default)]
        landed: u32,
        /// When, by the server's clock.
        t: Option<f64>,
    },
    /// Somebody taunts, ourselves among them. Without a look it is the one they have on.
    Taunt {
        id: Id,
        look: Option<Look>,
    },
    Chat(Said),
    VoteStart {
        options: Vec<String>,
        /// What is played on each. None: what is played now.
        modes: Option<Vec<Mode>>,
        ends_at: f64,
        #[serde(default)]
        duration_ms: f64,
        winner_id: Option<Id>,
        #[serde(default, deserialize_with = "team")]
        winner_team: Option<u8>,
        /// With the last kill, which is in no snapshot any more.
        #[serde(default)]
        standings: Vec<Standing>,
        /// The votes there are already, for whoever comes late.
        #[serde(default)]
        by: BTreeMap<String, String>,
        play: Option<PlayPick>,
        /// Of everybody who sent theirs, as the pages have them.
        #[serde(default)]
        cards: BTreeMap<String, serde_json::Value>,
    },
    VoteUpdate {
        counts: BTreeMap<String, u32>,
        #[serde(default)]
        by: BTreeMap<String, String>,
    },
    VoteResult {
        map_id: String,
        mode: Option<Mode>,
        #[serde(default, deserialize_with = "team")]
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
