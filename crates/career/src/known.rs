//! What the career's pages know before the server says anything: parts of `content.json`, and where
//! the robots on their pictures stand (`tools/pictures.mjs`).

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::Color;
use ig_items::{Loadout, Slot};
use serde::Deserialize;
use serde::de::DeserializeOwned;

pub struct Known {
    pub career: Table,
    road: Vec<Step>,
    pub feats: Feats,
    pub card: CardTable,
    pub set_cases: SetCases,
    /// For each medal of the week, from none to the star.
    pub medal_coins: Vec<u64>,
    people: People,
    skins: Vec<String>,
    pub pictures: Pictures,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    /// The highest first.
    pub ranks: Vec<Rank>,
    /// So many matches until there is a rating.
    pub placement: u32,
    worth: Vec<Worth>,
    pub weekly: WeekTable,
    pub glyphs: HashMap<String, String>,
    /// Which of them an achievement has.
    pub feats: HashMap<String, String>,
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct Rank {
    pub name: String,
    pub min: f64,
    color: String,
}

impl Rank {
    pub fn color(&self) -> Color {
        color(&self.color)
    }
}

#[derive(Deserialize)]
struct Worth {
    counts: f64,
    words: String,
}

#[derive(Deserialize)]
pub struct WeekTable {
    limits: HashMap<String, [f64; 4]>,
    /// The names of the medals; none has none.
    pub medals: Vec<String>,
}

/// A level that gives something.
#[derive(Deserialize)]
pub struct Step {
    pub level: u32,
    pub rewards: Vec<Reward>,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Reward {
    Cosmetic {
        id: String,
    },
    Credits {
        amount: u64,
    },
    Case {
        #[serde(default = "one")]
        count: u32,
    },
}

fn one() -> u32 {
    1
}

#[derive(Deserialize)]
pub struct Feats {
    pub cats: Vec<Cat>,
    pub all: Vec<Feat>,
}

#[derive(Deserialize)]
pub struct Cat {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Deserialize)]
pub struct Feat {
    pub id: String,
    pub cat: String,
    pub tier: u32,
    pub name: String,
    pub how: String,
    pub goal: f64,
    #[serde(default)]
    pub unit: String,
    /// What it pays.
    #[serde(default)]
    pub credits: u64,
}

impl Feat {
    /// A number of it with its unit: `fmtStat` of `src/game/achievements.ts`.
    pub fn say(&self, n: f64) -> String {
        match self.unit.as_str() {
            "" => ig_items::count(n.max(0.0) as u64),
            "m" => format!("{} km", tenths((n / 100.0).floor() / 10.0)),
            "%" => format!("{}%", tenths((n * 10.0).floor() / 10.0)),
            unit => format!("{} {unit}", tenths((n * 10.0).floor() / 10.0)),
        }
    }
}

/// With at most one decimal, and commas between the thousands.
pub fn tenths(n: f64) -> String {
    let whole = ig_items::count(n.max(0.0) as u64);
    match (n.fract() * 10.0).round() as u32 {
        0 => whole,
        d => format!("{whole}.{d}"),
    }
}

#[derive(Deserialize)]
pub struct CardTable {
    stats: Vec<Numbered>,
    /// From so many of something on a number counts for a place.
    pub floor: HashMap<String, Floor>,
}

#[derive(Deserialize)]
struct Numbered {
    label: String,
    name: String,
}

#[derive(Deserialize)]
pub struct Floor {
    pub least: u32,
}

#[derive(Deserialize)]
pub struct SetCases {
    pub daily: u32,
    pub weekly: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
struct Economy {
    set_cases: SetCases,
    weekly_medal_credits: Vec<u64>,
}

#[derive(Deserialize)]
struct People {
    maps: HashMap<String, String>,
    weekly: HashMap<String, Challenge>,
}

/// A weekly challenge by name.
#[derive(Deserialize)]
pub struct Challenge {
    pub name: String,
    pub how: String,
    /// What is counted.
    pub counts: String,
}

#[derive(Deserialize)]
struct Shop {
    /// The ten colours a robot has by its name.
    skins: Vec<String>,
}

#[derive(Deserialize)]
pub struct Pictures {
    /// How wide that of somebody is for a height of 1.
    pub them: f32,
    /// Width and height for the width of a block.
    pub bust: [f32; 2],
    pub winners: Vec<Winner>,
}

/// Where somebody stands on the podium: in widths of its picture, from its left and its lower edge.
#[derive(Deserialize)]
pub struct Winner {
    pub at: [f32; 4],
    /// The middle over the head.
    pub top: [f32; 2],
}

pub fn known() -> &'static Known {
    static ALL: OnceLock<Known> = OnceLock::new();
    ALL.get_or_init(|| {
        // It is part of the program, and a test reads it.
        fn part<T: DeserializeOwned>(name: &str) -> T {
            ig_items::all().part(name).expect("content.json has it")
        }
        let economy: Economy = part("economy");
        Known {
            career: part("career"),
            road: part("road"),
            feats: part("feats"),
            card: part("card"),
            set_cases: economy.set_cases,
            medal_coins: economy.weekly_medal_credits,
            people: part("people"),
            skins: part::<Shop>("shop").skins,
            pictures: serde_json::from_str(include_str!("pictures.json")).expect("a test reads it"),
        }
    })
}

pub fn color(hex: &str) -> Color {
    Color::parse(hex).unwrap_or(Color::WHITE)
}

impl Known {
    /// The levels that give something, the lowest first.
    pub fn road(&self) -> &[Step] {
        &self.road
    }

    pub fn feat(&self, id: &str) -> Option<&Feat> {
        self.feats.all.iter().find(|f| f.id == id)
    }

    pub fn map<'a>(&'a self, id: &'a str) -> &'a str {
        self.people.maps.get(id).map_or(id, String::as_str)
    }

    pub fn challenge(&self, id: &str) -> Option<&Challenge> {
        self.people.weekly.get(id)
    }

    /// What one number of a card is called in a line: "K/D", "Best streak".
    pub fn number_name<'a>(&'a self, label: &'a str) -> &'a str {
        self.card.stats.iter().find(|s| s.label == label).map_or(label, |s| s.name.as_str())
    }

    pub fn rank(&self, rating: f64) -> &Rank {
        let all = &self.career.ranks;
        all.iter().find(|r| rating >= r.min).unwrap_or(&all[all.len() - 1])
    }

    /// The one after it. None: it is the highest.
    pub fn next_rank(&self, rating: f64) -> Option<&Rank> {
        self.career.ranks.iter().rev().find(|r| rating < r.min)
    }

    /// How much a match moves the rating when the same two meet again and again. "": as always.
    pub fn worth(&self, counts: f64) -> &str {
        self.career.worth.iter().find(|w| w.counts == counts).map_or("", |w| &w.words)
    }

    /// Bronze, silver, gold and the star of a challenge.
    pub fn limits(&self, challenge: &str) -> Option<&[f64; 4]> {
        self.career.weekly.limits.get(challenge)
    }

    /// The colour a name has, one of the ten: `skinColorFor` in `character/skin.ts`. The server calls
    /// its bots "BOT Vex", and nobody else has a space in their name.
    pub fn skin_of(&self, name: &str) -> usize {
        let name = name.strip_prefix("BOT ").unwrap_or(name);
        let hash = name.encode_utf16().fold(2_166_136_261_u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
        hash as usize % self.skins.len().max(1)
    }

    /// The colour somebody's robot has: a free one they chose, or that of their name.
    pub fn skin(&self, name: &str, looks: &Loadout) -> usize {
        let chosen = ig_items::item(looks.id(Slot::Dye)).and_then(|d| d.look.get("hex")?.as_str());
        let chosen = chosen.and_then(|hex| self.skins.iter().position(|s| s.eq_ignore_ascii_case(hex)));
        chosen.unwrap_or_else(|| self.skin_of(name))
    }

    pub fn skin_hex(&self, skin: usize) -> &str {
        self.skins.get(skin).map_or("#27b8ff", String::as_str)
    }
}

/// What somebody's robot is painted in: a dye, or its own colour. `lookColor` in `screens/look.ts`.
pub fn paint(name: &str, looks: &Loadout) -> Color {
    let dye = ig_items::item(looks.id(Slot::Dye));
    let hex = dye.and_then(|d| d.look.get("a").or_else(|| d.look.get("hex"))?.as_str());
    let known = known();
    color(hex.unwrap_or_else(|| known.skin_hex(known.skin(name, looks))))
}

/// A colour as a slab with dark words on it: a dark one is made lighter until they can be read.
/// `slabColor` in `screens/look.ts`.
pub fn slab_color(mut c: Color) -> Color {
    let ink = light(crate::parts::INK) + 0.05;
    for _ in 0..20 {
        if (light(c) + 0.05) / ink >= 4.8 {
            break;
        }
        c = c.mix(Color::WHITE, 0.1);
    }
    c
}

/// How light a colour is to the eye.
fn light(c: Color) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_exported_can_be_read() {
        let k = known();
        assert_eq!((k.rank(1350.0).name.as_str(), k.next_rank(1350.0).unwrap().name.as_str()), ("Gold", "Platinum"));
        assert_eq!((k.rank(-5.0).name.as_str(), k.next_rank(2400.0)), ("Bronze", None));
        assert_eq!((k.worth(1.0), k.worth(0.25)), ("", "Quarter rating today"));
        assert_eq!(k.limits("course"), Some(&[48.0, 34.0, 22.0, 18.5]));
        assert_eq!((k.medal_coins.as_slice(), k.set_cases.weekly), ([0, 40, 80, 150, 150].as_slice(), 2));
        assert_eq!(k.challenge("race").unwrap().name, "First to 20");
        assert_eq!((k.map("nuketown"), k.number_name("K/D"), k.number_name("RANKED")), ("Cul-de-sac", "K/D", "Ranked"));
        assert_eq!(k.pictures.winners.len(), 3);
        assert!(k.road().iter().flat_map(|s| &s.rewards).any(|r| matches!(r, Reward::Case { count: 1 })));
    }

    #[test]
    fn numbers_of_achievements_have_their_units() {
        let feat = |unit: &str| Feat {
            id: String::new(),
            cat: String::new(),
            tier: 1,
            name: String::new(),
            how: String::new(),
            goal: 1.0,
            unit: unit.into(),
            credits: 0,
        };
        assert_eq!(feat("").say(12_345.9), "12,345");
        assert_eq!(feat("m").say(1_234_567.0), "1,234.5 km");
        assert_eq!(feat("%").say(35.0), "35%");
        assert_eq!(feat("m/s").say(20.38), "20.3 m/s");
    }

    #[test]
    fn somebody_has_the_colour_they_have_in_the_web_game() {
        let k = known();
        let hex = |name| k.skin_hex(k.skin_of(name));
        assert_eq!(["tester", "pal", "BOT Vex", "Vex"].map(hex), ["#27b8ff", "#c976ff", "#e7cb34", "#e7cb34"]);
        let looks = |text: &str| serde_json::from_str::<Loadout>(text).unwrap();
        assert_eq!(k.skin_hex(k.skin("pal", &looks(r#"{ "dye": { "d": "skin.sky" } }"#))), "#27b8ff");
        let dyed = paint("pal", &looks(r#"{ "dye": { "d": "dye.gold" } }"#));
        assert!(dyed != color("#c976ff"), "{dyed:?}");
        assert_eq!(slab_color(color("#a4dd2b")).to_hex(), 0xA4DD2B);
        assert!(light(slab_color(color("#101060"))) > 0.1);
    }
}
