//! What the server answers to the career's pages.

use ig_items::Loadout;
use serde::{Deserialize, Deserializer};

// The desk keeps one type for each address, and other pages ask for the same with theirs: the server
// does not look at the end of these.
pub const PROFILE: &str = "/profile?for=career";
pub const GOALS: &str = "/challenges?for=career";
pub const FEATS: &str = "/achievements?for=career";
pub const SHEET: &str = "/card?for=career";
pub const CASES: &str = "/cases?for=career";
pub const WEEK: &str = "/weekly?for=career";
pub const LADDER: &str = "/ranked/leaderboard?for=career";

/// The server says 0 and 1 in some places, and false and true in others.
fn yes<'de, D: Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Bool(bool),
        Number(f64),
        Nothing(()),
    }
    Ok(match Either::deserialize(from)? {
        Either::Bool(b) => b,
        Either::Number(n) => n != 0.0,
        Either::Nothing(()) => false,
    })
}

// --- progress

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct ProfileSaid {
    pub profile: Profile,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Profile {
    pub level: u32,
    pub total_xp: u64,
    pub xp_into_level: u64,
    /// 0: there is no next level.
    pub xp_for_next: u64,
    pub stats: Option<Totals>,
    /// What we wear.
    pub looks: Loadout,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Totals {
    pub total_kills: u64,
    pub total_deaths: u64,
    pub total_wins: u64,
    pub total_games: u64,
    pub best_kill_streak: u64,
    pub headshots: u64,
    pub best_accuracy: Option<f64>,
}

impl Totals {
    pub fn numbers(&self) -> Numbers {
        Numbers {
            kills: self.total_kills,
            deaths: self.total_deaths,
            wins: self.total_wins,
            games: self.total_games,
            streak: self.best_kill_streak,
            headshots: self.headshots,
            accuracy: self.best_accuracy,
            ..Numbers::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GoalsSaid {
    pub challenges: Goals,
    pub resets_at: Resets,
    /// The first things to do, until they are done.
    pub steps: Vec<FirstStep>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Goals {
    pub daily: Vec<Goal>,
    pub weekly: Vec<Goal>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Resets {
    pub daily: f64,
    pub weekly: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Goal {
    pub id: String,
    pub title: String,
    pub metric: String,
    pub goal: f64,
    pub progress: f64,
    pub claimed: bool,
    pub complete: bool,
    pub reward_xp: u64,
    pub reward_credits: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FirstStep {
    pub id: String,
    pub label: String,
    pub goal: f64,
    pub progress: f64,
    pub xp: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Claimed {
    pub xp_gained: u64,
    pub credits_gained: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FeatsSaid {
    pub list: Vec<FeatNow>,
    /// Nobody is told what these are before they are earned.
    pub hidden_left: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FeatNow {
    pub id: String,
    /// When it was earned.
    pub at: Option<f64>,
    pub have: f64,
}

/// Our own card, and the numbers it can show.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub numbers: Numbers,
    pub card: Option<Card>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Numbers {
    pub kills: u64,
    pub deaths: u64,
    pub wins: u64,
    pub games: u64,
    pub streak: u64,
    pub headshots: u64,
    pub accuracy: Option<f64>,
    pub far: u64,
    pub metres: f64,
    pub speed: f64,
}

/// What of the cases waits for us.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CasesSaid {
    pub free_rolls: u32,
    pub daily_available: bool,
}

// --- cards

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct CardSaid {
    pub card: Card,
}

/// Somebody's card: `CardPayload` of `src/game/types.ts`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Card {
    pub name: String,
    pub level: u32,
    /// The picture behind it, and around and over that.
    pub style: String,
    pub border: Option<String>,
    pub fx: Option<String>,
    pub emblem: Option<String>,
    pub name_color: Option<String>,
    pub font: Option<String>,
    pub title: Option<String>,
    pub stats: Vec<Stat>,
    pub pins: Vec<String>,
    #[serde(deserialize_with = "yes")]
    pub verified: bool,
    #[serde(deserialize_with = "yes")]
    pub admin: bool,
    pub aim: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stat {
    pub label: String,
    pub value: String,
}

// --- boards

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Board {
    pub leaderboard: Vec<Entry>,
    pub you: Option<You>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct You {
    /// 0: not enough played to have a place.
    pub rank: usize,
    pub entry: Entry,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entry {
    pub user_name: String,
    pub total_kills: u64,
    pub total_deaths: u64,
    pub total_wins: u64,
    pub total_games: u64,
    pub best_accuracy: Option<f64>,
    #[serde(deserialize_with = "yes")]
    pub admin: bool,
    #[serde(deserialize_with = "yes")]
    pub verified: bool,
    pub looks: Loadout,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ladder {
    pub entries: Vec<Duelist>,
    pub me: Option<Duelist>,
    pub season: Option<Season>,
}

/// Somebody who plays ranked.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Duelist {
    /// Only our own entry has one.
    pub rank: usize,
    pub user_name: String,
    /// None: still placing.
    pub rating: Option<f64>,
    pub games: u32,
    pub wins: u32,
    pub losses: u32,
    /// Below 0: lost one after the other.
    pub streak: i32,
    /// No place yet.
    pub provisional: bool,
    #[serde(deserialize_with = "yes")]
    pub admin: bool,
    #[serde(deserialize_with = "yes")]
    pub verified: bool,
    pub looks: Loadout,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Season {
    pub id: u32,
    pub name: String,
    pub ends_at: Option<String>,
    /// Ours this season, and how many of them give a title.
    pub games: u32,
    pub title_at: u32,
    pub last: Option<LastSeason>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LastSeason {
    pub name: String,
    pub rating: f64,
    pub tier: String,
    pub title: bool,
}

// --- the week

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Week {
    pub now: f64,
    pub week: u32,
    pub id: String,
    pub ends: f64,
    pub board: Vec<Runner>,
    pub me: Option<MyRun>,
    /// What we did when this challenge was last on.
    pub before: Option<f64>,
    /// The best of the week before, until this one has some of its own.
    pub last: Option<LastWeek>,
    /// The week before it that anybody entered.
    pub older: Option<Older>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Runner {
    pub name: String,
    pub score: f64,
    pub medal: usize,
    #[serde(deserialize_with = "yes")]
    pub admin: bool,
    #[serde(deserialize_with = "yes")]
    pub verified: bool,
    pub looks: Loadout,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct MyRun {
    pub score: f64,
    pub medal: usize,
    pub place: usize,
    pub guest: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct LastWeek {
    pub week: u32,
    pub id: String,
    pub top: Vec<Runner>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Older {
    pub week: u32,
    pub race: bool,
}

/// A week of "First to 20", the challenge until December 2026.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Race {
    pub week: u32,
    pub board: Vec<Racer>,
    pub me: Option<Racer>,
    pub older: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Racer {
    pub name: String,
    /// None: a bot was faster.
    pub ms: Option<f64>,
    pub kills: u32,
    pub place: usize,
    #[serde(deserialize_with = "yes")]
    pub admin: bool,
    #[serde(deserialize_with = "yes")]
    pub verified: bool,
    pub looks: Loadout,
}
