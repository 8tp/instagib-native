//! What the web game has in tables, as `tools/export` (content) writes it under `training`: where
//! everything in the range is, who comes from where, what is painted on the signs, and the words and
//! limits of the drills.

use std::collections::HashMap;
use std::sync::OnceLock;

use ig_sim::{Aabb, Vec3};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Drill {
    Warmup,
    Flick,
    Strafe,
    Air,
    Doors,
    Behind,
    Heads,
    Duel,
    Course,
}

impl Drill {
    /// In the order of the list, and of its digits.
    pub const ALL: [Drill; 9] = [
        Drill::Warmup,
        Drill::Flick,
        Drill::Strafe,
        Drill::Air,
        Drill::Doors,
        Drill::Behind,
        Drill::Heads,
        Drill::Duel,
        Drill::Course,
    ];

    /// As it is written down: "flick".
    pub fn id(self) -> &'static str {
        ["warmup", "flick", "strafe", "air", "doors", "behind", "heads", "duel", "course"][self as usize]
    }

    pub fn info(self) -> &'static DrillInfo {
        &tables().drills[self as usize]
    }

    /// Less is better: seconds.
    pub fn is_timed(self) -> bool {
        self == Drill::Course
    }

    /// 0 none, 1 bronze, 2 silver, 3 gold, 4 the star.
    pub fn medal(self, score: f64) -> u8 {
        medal(&self.info().limits, score, self.is_timed())
    }
}

pub fn medal(limits: &[f64; 4], score: f64, timed: bool) -> u8 {
    limits.iter().filter(|l| if timed { score <= **l } else { score >= **l }).count() as u8
}

/// Another end for a drill, only in the weekly challenge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rule {
    /// The first miss ends it.
    Nomiss,
    /// Bots that get better for as long as one has lives.
    Climb,
    /// Robots that come faster, until three got away.
    Strikes,
}

/// What goes on right now: a drill, or a part of the warm-up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Flick,
    Strafe,
    Air,
    Doors,
    Behind,
    Heads,
    Duel,
    Course,
    Free,
    /// Out there with them, as in a match.
    Roam,
}

#[derive(Debug, Deserialize)]
pub struct DrillInfo {
    pub id: Drill,
    pub name: String,
    pub limits: [f64; 4],
    pub color: String,
    /// A path on a field of 24 by 24, filled with the even-odd rule.
    pub symbol: String,
    /// What is drawn over it in another colour, mostly nothing.
    pub second: String,
    /// 0: it has its own end.
    pub seconds: f64,
}

#[derive(Debug, Deserialize)]
pub struct Stretch {
    pub drill: Part,
    pub seconds: f64,
}

/// Feet, and where one looks: 0 north, half of pi west.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Mark {
    pub at: Vec3,
    pub yaw: f64,
}

/// A piece of floor at the height `top`.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Zone {
    pub x0: f64,
    pub x1: f64,
    pub z0: f64,
    pub z1: f64,
    pub weight: f64,
    pub top: f64,
}

#[derive(Debug, Deserialize)]
pub struct Band {
    pub band: String,
    pub weight: f64,
}

/// Somebody hides here and steps out there.
#[derive(Debug, Deserialize)]
pub struct Spot {
    pub band: String,
    pub hide: Vec3,
    pub show: Vec3,
    pub via: Option<Vec3>,
    pub door: bool,
}

#[derive(Debug, Deserialize)]
pub struct Ledge {
    pub weight: f64,
    pub from: Vec3,
    pub edge: Vec3,
    pub below: Zone,
}

#[derive(Debug, Deserialize)]
pub struct LowWall {
    pub weight: f64,
    pub a: Vec3,
    pub b: Vec3,
}

#[derive(Debug, Deserialize)]
pub struct Roam {
    pub at: Vec3,
    #[serde(deserialize_with = "six")]
    pub zone: Aabb,
}

#[derive(Debug, Deserialize)]
pub struct Behind {
    pub at: Vec3,
    #[serde(deserialize_with = "six")]
    pub zone: Aabb,
    pub ring: Vec<Vec3>,
}

#[derive(Debug, Deserialize)]
pub struct Range {
    pub mark: Mark,
    #[serde(deserialize_with = "six")]
    pub zone: Aabb,
    /// What of the map the robots of the range can reach.
    #[serde(deserialize_with = "six")]
    pub cut: Aabb,
}

#[derive(Debug, Deserialize)]
pub struct Duel {
    #[serde(deserialize_with = "six")]
    pub area: Aabb,
    pub spawns: Vec<Mark>,
}

#[derive(Debug, Deserialize)]
pub struct Gate {
    pub part: String,
    #[serde(deserialize_with = "six")]
    pub zone: Aabb,
    /// Where one goes on after a fall before this gate, and what counts as fallen.
    pub back: Vec3,
    pub low: f64,
}

#[derive(Debug, Deserialize)]
pub struct Course {
    pub start: Mark,
    /// The clock starts here.
    #[serde(deserialize_with = "six")]
    pub line: Aabb,
    #[serde(deserialize_with = "six")]
    pub finish: Aabb,
    pub gates: Vec<Gate>,
}

/// The steps of the first minute, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Look,
    Shoot,
    Jump,
    Boost,
    Dash,
    Go,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Board {
    pub at: Vec3,
    /// Where it is read from.
    pub from: Vec3,
    /// How high it is, in metres, and how wide each of its cells.
    pub size: f64,
}

/// What stands in one cell of a board: a picture, or the key for something.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CellInfo {
    Path(String),
    Key(String),
}

#[derive(Debug, Deserialize)]
pub struct First {
    pub start: Mark,
    #[serde(deserialize_with = "six")]
    pub zone: Aabb,
    pub robots: Vec<Vec3>,
    pub ring: Vec3,
    pub goals: HashMap<Step, Vec3>,
    pub back: HashMap<Step, Vec3>,
    pub boards: HashMap<Step, Vec<Board>>,
    pub cells: HashMap<Step, Vec<CellInfo>>,
}

/// What one can shoot to choose something.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SignId {
    Warmup,
    Flick,
    Strafe,
    Air,
    Doors,
    Behind,
    Heads,
    Duel,
    Course,
    /// To the firing line.
    Range,
    Robots,
    Moves,
    Shoot,
    Gun,
}

impl SignId {
    pub fn drill(self) -> Option<Drill> {
        Drill::ALL.get(self as usize).copied()
    }
}

#[derive(Debug, Deserialize)]
pub struct Sign {
    pub id: SignId,
    /// Its middle. At yaw 0 it faces south, +z.
    pub at: Vec3,
    pub yaw: f64,
    pub size: f64,
    #[serde(rename = "box", deserialize_with = "six")]
    pub zone: Aabb,
}

/// A flat picture on a sign or a board. The ground is all of `color`, what is listed last lies on top.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Painted {
    /// How many of its units it is wide and high: a sign has 256.
    #[serde(default = "square")]
    pub size: [f64; 2],
    pub color: String,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Shape {
    /// An SVG path, filled with the even-odd rule, `scale` times as large and with its origin at `at`.
    Path { path: String, at: [f64; 2], scale: f64, color: String },
    /// Words in Sofia Sans Condensed, `size` high, their middle at `at`. Any that are wider than `most`
    /// are to be made smaller until they fit, 0 being no limit.
    Words {
        words: String,
        at: [f64; 2],
        size: f64,
        color: String,
        #[serde(default = "heaviest")]
        weight: u32,
        #[serde(default)]
        most: f64,
    },
}

fn square() -> [f64; 2] {
    [256.0; 2]
}

fn heaviest() -> u32 {
    800
}

#[derive(Debug, Deserialize)]
pub struct Signs {
    /// Always there; the others only in free practice.
    pub gates: Vec<Sign>,
    pub signs: Vec<Sign>,
    pub painted: HashMap<SignId, Painted>,
    pub robots: Painted,
    pub moves: HashMap<Moves, Painted>,
    /// Off and on.
    pub shoot: [Painted; 2],
    pub gun: [Painted; 2],
}

/// How the robots of free practice move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Moves {
    Strafe,
    Air,
    Mix,
    Still,
}

#[derive(Debug, Deserialize)]
pub struct Turn {
    /// As the server calls it: "nomiss".
    pub id: String,
    pub drill: Drill,
    pub rule: Option<Rule>,
    pub level: u32,
    pub limits: [f64; 4],
}

#[derive(Debug, Deserialize)]
pub struct Weeks {
    pub rules: u8,
    /// The number of the week in which the turn began.
    pub first: i64,
    /// How many seeds are passed over, one digit a week.
    pub passed: String,
    pub turn: Vec<Turn>,
}

#[derive(Debug, Deserialize)]
pub struct Colors {
    pub warmup: String,
    pub range: String,
    pub pit: String,
    pub course: String,
}

#[derive(Debug, Deserialize)]
pub struct Figure {
    pub head: String,
    pub body: String,
}

#[derive(Debug, Deserialize)]
pub struct Tables {
    pub bots: Vec<String>,
    /// The ten levels of the duel on the one scale of how good bots are.
    pub levels: Vec<f64>,
    pub drills: Vec<DrillInfo>,
    pub warmup: Vec<Stretch>,
    /// "hop": "Hop".
    pub parts: HashMap<String, String>,
    /// "late": "Late".
    pub misses: HashMap<String, String>,
    /// The robot in the picture of one's shots.
    pub robot: Figure,
    pub colors: Colors,
    pub bands: Vec<Band>,
    pub spots: Vec<Spot>,
    pub ground: Vec<Zone>,
    pub sky: Vec<Zone>,
    pub floors: Vec<Zone>,
    pub ledges: Vec<Ledge>,
    pub low_walls: Vec<LowWall>,
    pub roam: Roam,
    pub behind: Behind,
    pub hub: Mark,
    pub range: Range,
    /// x and z of the hole's two corners.
    pub pit: [f64; 4],
    pub duel: Duel,
    pub course: Course,
    pub first: First,
    pub signs: Signs,
    pub weekly: Weeks,
}

fn six<'de, D: Deserializer<'de>>(d: D) -> Result<Aabb, D::Error> {
    <[f64; 6]>::deserialize(d).map(Aabb::from_six)
}

pub fn tables() -> &'static Tables {
    static ALL: OnceLock<Tables> = OnceLock::new();
    // It is part of the program, and every test reads it.
    ALL.get_or_init(|| ig_items::all().part("training").expect("content.json is what the exporter writes"))
}
