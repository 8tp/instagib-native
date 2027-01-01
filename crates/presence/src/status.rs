//! What the player is doing, borrowed from whoever knows it. Apart from the code of a match that others
//! may come into, nothing here leads to anybody: what is not here cannot reach Discord.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Status<'a> {
    pub who: Who<'a>,
    pub doing: Doing<'a>,
    /// The match the player is in, when others can come in.
    pub room: Option<Room<'a>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Who<'a> {
    /// The public one. None for a player who has not chosen any.
    pub name: Option<&'a str>,
    /// None until the server has said it.
    pub level: Option<u32>,
}

/// A match with a seat left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Room<'a> {
    pub code: &'a str,
    /// On the list of open matches, where anybody can see its code.
    pub open: bool,
    pub people: u32,
    pub seats: u32,
}

/// The id only finds its picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Map<'a> {
    pub id: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Ffa,
    Teams,
    Duel,
    Ranked,
    Hill,
    /// On this computer alone.
    Bots,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Score<'a> {
    /// Nothing to tell yet.
    None,
    /// Everybody for themselves. The place counts from 1.
    Alone {
        kills: u32,
        place: u32,
    },
    /// The same on the hill.
    Points {
        points: u32,
        place: u32,
    },
    Teams {
        ours: u32,
        theirs: u32,
    },
    Duel {
        ours: u32,
        theirs: u32,
        against: Option<&'a str>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Match<'a> {
    pub kind: Kind,
    pub map: Map<'a>,
    pub score: Score<'a>,
}

/// Which of the pages, as far as anybody needs to know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    Menu,
    Locker,
    Market,
    Cases,
    Ladder,
    Training,
    DriveIn,
    Casino,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Doing<'a> {
    Pages(Place),
    /// For a ranked duel, or for any match.
    Seeking {
        ranked: bool,
    },
    Playing(Match<'a>),
    /// It is over, and how it went for the player.
    Over {
        of: Match<'a>,
        won: bool,
    },
    Watching(Match<'a>),
}

/// The player's switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct Shows {
    pub on: bool,
    /// Mode, map and score.
    pub game: bool,
    /// Names, the opponent's too, and the level.
    pub name: bool,
    /// Friends on Discord may come into open matches.
    pub join: bool,
    /// And into private ones.
    pub private: bool,
}

impl Default for Shows {
    fn default() -> Shows {
        Shows { on: true, game: true, name: true, join: true, private: false }
    }
}
