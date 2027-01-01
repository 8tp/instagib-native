//! What `assets/content.json` says for these pages, read once: names of maps, events and weekly
//! challenges, the free robots and colours, the letters' pictures. And who wears which colour.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::Color;
use ig_items::{Loadout, Slot, Tier};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub struct Known {
    #[serde(default)]
    people: People,
    /// Where the button of a letter leads, and what it says.
    #[serde(default)]
    pub letters: HashMap<String, String>,
    #[serde(default)]
    pub news: Vec<Entry>,
    #[serde(default)]
    shop: Shop,
}

#[derive(Debug, Default, Deserialize)]
struct Shop {
    /// How rare a thing is, as the colour under it. The common ones have none.
    #[serde(default)]
    lips: HashMap<Tier, Option<String>>,
}

#[derive(Debug, Default, Deserialize)]
struct People {
    maps: HashMap<String, String>,
    /// Those this program can draw.
    playable: Vec<String>,
    plaza: String,
    colors: Vec<Skin>,
    bodies: Vec<Body>,
    events: HashMap<String, Kind>,
    weekly: HashMap<String, Weekly>,
    pics: HashMap<String, Pic>,
    hall: Vec<String>,
    /// The words of the names the dice throw.
    #[serde(default)]
    dice: [Vec<String>; 2],
}

#[derive(Debug, Deserialize)]
pub struct Skin {
    pub id: String,
    pub hex: String,
}

#[derive(Debug, Deserialize)]
pub struct Body {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct Kind {
    pub name: String,
    /// What is paid twice: "xp" or "coins".
    pub twice: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Weekly {
    name: String,
}

#[derive(Debug, Deserialize)]
struct Pic {
    pic: String,
}

/// One update, as "What's new" tells it.
#[derive(Debug, Deserialize)]
pub struct Entry {
    pub id: String,
    pub date: String,
    pub title: String,
    #[serde(default)]
    pub tiles: Vec<Tile>,
    pub also: Option<String>,
    #[serde(default)]
    pub added: Vec<String>,
    #[serde(default)]
    pub changed: Vec<String>,
    #[serde(default)]
    pub fixed: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Tile {
    pub name: String,
    pub line: String,
    pic: Src,
}

#[derive(Debug, Deserialize)]
struct Src {
    src: String,
}

impl Tile {
    /// "/news/robots.webp" is the picture "news/robots".
    pub fn picture(&self) -> &str {
        let path = self.pic.src.trim_start_matches('/');
        path.rsplit_once('.').map_or(path, |(name, _)| name)
    }
}

pub fn known() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(|| {
        let read = ig_shell::files::read("content.json");
        let known = read.and_then(|t| serde_json::from_slice(&t).map_err(|e| e.to_string()));
        known.unwrap_or_else(|e| {
            eprintln!("content.json, people: {e}");
            Known::default()
        })
    })
}

impl Known {
    pub fn map<'a>(&'a self, id: &'a str) -> &'a str {
        self.people.maps.get(id).map_or(id, String::as_str)
    }

    pub fn playable(&self, map: &str) -> bool {
        self.people.playable.iter().any(|m| m == map)
    }

    /// One of the maps, as good as by chance.
    pub fn any_map(&self, n: usize) -> &str {
        let all = &self.people.playable;
        all.get(n % all.len().max(1)).map_or("", String::as_str)
    }

    /// The name of the Drive-in.
    pub fn plaza(&self) -> &str {
        &self.people.plaza
    }

    pub fn skins(&self) -> &[Skin] {
        &self.people.colors
    }

    pub fn bodies(&self) -> &[Body] {
        &self.people.bodies
    }

    pub fn dice(&self) -> &[Vec<String>; 2] {
        &self.people.dice
    }

    pub fn event(&self, kind: &str) -> Option<&Kind> {
        self.people.events.get(kind)
    }

    pub fn weekly<'a>(&'a self, id: &'a str) -> &'a str {
        self.people.weekly.get(id).map_or(id, |w| &w.name)
    }

    pub fn letter_picture(&self, id: &str) -> Option<&str> {
        self.people.pics.get(id).map(|p| p.pic.as_str())
    }

    /// The colour under the name of something this rare.
    pub fn lip(&self, tier: Tier) -> Option<Color> {
        self.shop.lips.get(&tier)?.as_deref().and_then(Color::parse)
    }

    /// It is only told while the games hall is open.
    pub fn about_the_hall(&self, words: &str) -> bool {
        self.people.hall.iter().any(|w| w == words)
    }
}

/// The colour of a name, one of the ten: always the same one. `src/game/character/skin.ts`.
pub fn skin_of(name: &str) -> usize {
    // The server calls its bots "BOT Vex". No person's name has a space in it.
    let name = name.strip_prefix("BOT ").unwrap_or(name);
    let hash = name.encode_utf16().fold(2_166_136_261_u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
    hash as usize % known().skins().len().max(1)
}

/// The colour somebody has on: the free one they chose, or that of their name.
pub fn skin(name: &str, looks: &Loadout) -> usize {
    let chosen = looks.id(Slot::Dye);
    known().skins().iter().position(|s| s.id == chosen).unwrap_or_else(|| skin_of(name))
}

pub fn skin_color(skin: usize) -> Color {
    known().skins().get(skin).and_then(|s| Color::parse(&s.hex)).unwrap_or(ig_shell::kit::CREAM)
}

/// The picture of a head in that colour.
pub fn head(skin: usize) -> String {
    format!("head-{:06x}", skin_color(skin).to_hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_these_pages_need_is_there() {
        let k = known();
        assert_eq!((k.map("nuketown"), k.map("somewhere"), k.plaza()), ("Cul-de-sac", "somewhere", "Drive-in"));
        assert!(k.playable("nuketown") && !k.playable("backrooms"));
        assert_eq!((k.skins().len(), k.bodies().len()), (10, 4));
        assert_eq!(k.event("rush").map(|e| e.twice.as_deref()), Some(Some("coins")));
        assert_eq!(k.weekly("nomiss"), "No miss");
        assert_eq!(k.letter_picture("hill"), Some("maps/hill"));
        assert_eq!(k.letters["weekly"], "Weekly challenge");
        assert_eq!((k.lip(Tier::Common), k.lip(Tier::Epic)), (None, Color::parse("#a05ad0")));
        let big = k.news.iter().find(|n| !n.tiles.is_empty()).unwrap();
        assert_eq!(big.tiles[0].picture(), "news/parting-shots");
        assert!(k.news.iter().flat_map(|n| &n.added).any(|l| k.about_the_hall(l)));
    }

    #[test]
    fn a_name_has_its_colour_and_a_choice_goes_before_it() {
        // As `skinColorFor` has them.
        let hex = |name: &str| known().skins()[skin_of(name)].hex.as_str();
        assert_eq!(["tester", "pal", "BOT Vex", "Vex"].map(hex), ["#27b8ff", "#c976ff", "#e7cb34", "#e7cb34"]);
        let looks: Loadout = serde_json::from_str(r#"{ "dye": { "d": "skin.sky" } }"#).unwrap();
        assert_eq!(known().skins()[skin("pal", &looks)].hex, "#27b8ff");
        for s in 0..10 {
            assert!(ig_shell::files::read(&format!("pictures/{}.webp", head(s))).is_ok());
        }
    }
}
