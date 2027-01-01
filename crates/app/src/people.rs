//! Who wears what: the colour a name has, and what the server says somebody put on, as the renderer
//! takes it. `src/game/character/skin.ts`, `free-colors.ts` and `look-runtime.ts`.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::text::TextEngine;
use ig_items::{Loadout, Look, Slot};
use ig_render::{Dress, Gear, GunLook, Paint, Rail};

use crate::show::linear;

/// The ten robots everybody can have, in the order of the game's palette.
pub const SKINS: [(&str, u32); 10] = [
    ("blaze", 0xFF6B4E),
    ("amber", 0xFFB21E),
    ("lime", 0x99DF2C),
    ("jade", 0x1FD6A0),
    ("sky", 0x27B8FF),
    ("cobalt", 0x8791FF),
    ("violet", 0xC976FF),
    ("magenta", 0xFF5FA5),
    ("volt", 0xE7CB34),
    ("crimson", 0xFF6873),
];

/// The server calls its bots "BOT Vex". No person's name has a space in it.
pub fn plain_name(name: &str) -> &str {
    name.strip_prefix("BOT ").unwrap_or(name)
}

fn hash(name: &str, start: u32) -> u32 {
    plain_name(name).encode_utf16().fold(start, |h, c| (h ^ u32::from(c)).wrapping_mul(16777619))
}

/// A name always has the same colour.
pub fn skin_of(name: &str) -> usize {
    hash(name, 2166136261) as usize % SKINS.len()
}

/// Where the spots of a dye with spots lie, 0 to 1: everybody has their own.
fn own_spots(name: &str) -> f32 {
    (hash(name, 84696351) % 9973) as f32 / 9973.0
}

/// The one somebody chose, as "skin.sky". None for those that are not free.
pub fn skin_named(id: &str) -> Option<usize> {
    let name = id.strip_prefix("skin.")?;
    SKINS.iter().position(|s| s.0 == name)
}

/// The picture of their head.
pub fn head(skin: usize) -> String {
    format!("head-{:06x}", SKINS[skin % SKINS.len()].1)
}

/// And in the colour of their team.
pub fn head_in(team: Option<u8>, skin: usize) -> String {
    match team {
        Some(0) => "head-cf4a3a".into(),
        Some(_) => "head-3f78b8".into(),
        None => head(skin),
    }
}

/// What somebody wears, ready to be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    /// In the colour of their dye, or white where that is the colour of their name.
    pub dress: Dress,
    pub dyed: bool,
    pub rail: Rail,
}

impl Worn {
    /// As seen in a match: a team's colour goes over everything, then the one we want to see enemies
    /// in, then their own.
    pub fn seen(&self, team: Option<[f32; 3]>, bright: Option<[f32; 3]>, own: [f32; 3]) -> Dress {
        let paint = match (team, bright) {
            (Some(color), _) => Paint::plain(color),
            (None, Some(color)) => Paint::bright(color),
            (None, None) if self.dyed => self.dress.paint,
            (None, None) => Paint::plain(own),
        };
        Dress { paint, forced: team.or(bright).is_some(), ..self.dress }
    }
}

/// Something newer than this program is left out, and everybody's is there instead. `name`: whose
/// it is, for dyes that no two wear alike.
pub fn worn(looks: &Loadout, name: &str) -> Worn {
    let (all, items, people, wardrobe) =
        (ig_render::all(), ig_items::all(), ig_render::people(), ig_render::wardrobe());
    let gear = |slot| {
        let look = looks.get(slot)?;
        let tint = look.tint.as_ref().filter(|t| t.trim_start_matches('#').len() == 6);
        Some(Gear { item: wardrobe.find(&look.id)?, tint: tint.map(|t| linear(t)), festive: look.festive == Some(1) })
    };
    let paint = people.paint(looks.id(Slot::Dye));
    let rail = all.rail(looks.id(Slot::Beam)).unwrap_or_else(crate::show::plain_rail);
    let finish = looks.get(Slot::Finish);
    let sheen = finish.and_then(|f| items.sheen(f.sheen.as_deref()?));
    let mark = looks.get(Slot::Mark).filter(|m| m.id == "mark.coil");
    let gun = GunLook {
        finish: all.finish(looks.id(Slot::Finish)).unwrap_or(0),
        marks: mark.map_or(0, |m| m.rank.unwrap_or(1).clamp(1, 4)),
        sheen: sheen.map(|s| linear(&s.color)),
        pro: finish.is_some_and(|f| f.streak.is_some()),
        festive: finish.is_some_and(|f| f.festive.is_some()),
        kills: None,
        streak: 0,
    };
    let effect = looks.get(Slot::Hat).and_then(|h| ig_render::effect(h.effect.as_deref()?));
    let eyes = finish.and_then(|f| ig_render::in_eyes(f.streak.as_deref()?));
    let dress = Dress {
        body: people.body(looks.id(Slot::Body)).unwrap_or(0),
        paint: paint.copied().unwrap_or_else(|| Paint::plain([1.0; 3])),
        spots: own_spots(name),
        forced: false,
        gear: [Slot::Hat, Slot::Face, Slot::Back].map(gear),
        gun,
        rail: rail.glow,
        effect,
        eyes,
        trail: looks.get(Slot::Trail).and_then(|t| trail_color(&t.id, t.rank)),
    };
    Worn { dress, dyed: paint.is_some(), rail }
}

/// Of a look that grows with what somebody has done, at the rank they have reached.
fn trail_color(id: &str, rank: Option<u8>) -> Option<[f32; 3]> {
    #[derive(serde::Deserialize)]
    struct Rank {
        color: String,
    }
    static ALL: OnceLock<HashMap<String, Vec<Rank>>> = OnceLock::new();
    let ranks = ALL.get_or_init(|| ig_items::all().part("earnedRanks").unwrap_or_default()).get(id)?;
    let at = usize::from(rank.unwrap_or(1)).clamp(1, ranks.len().max(1)) - 1;
    ranks.get(at).map(|r| linear(&r.color))
}

/// A font that names can be written in. `src/ui/name-font.ts`.
#[derive(Debug, PartialEq, serde::Deserialize)]
pub struct NameFont {
    id: String,
    face: String,
    /// How large it is drawn beside the usual one, so that no name is higher than another.
    tall: f32,
    /// For `Face::Own`: letters it lacks come from the usual one.
    #[serde(skip)]
    pub family: String,
}

impl NameFont {
    /// How large a name is drawn in it, 1 as in the usual one: never wider than there. `usual` and
    /// `own` are how wide the name is in both at the same size.
    pub fn fit(&self, usual: f32, own: f32) -> f32 {
        if usual > 0.0 && own > 0.0 { self.tall.min(usual / own) } else { self.tall }
    }
}

fn name_fonts() -> &'static [NameFont] {
    static ALL: OnceLock<Vec<NameFont>> = OnceLock::new();
    ALL.get_or_init(|| {
        let text = include_str!("../../../assets/looks/names.json");
        // It is part of the program, and a test reads it.
        let mut all: Vec<NameFont> = serde_json::from_str(text).expect("the exporter writes it");
        for f in &mut all {
            f.family = format!("name {}, Sofia Sans Condensed", f.face);
        }
        all
    })
}

/// Reads the fonts for names, once and before the first name is written. One that is missing is
/// written in the usual font.
pub fn bring_fonts(text: &mut TextEngine) {
    for f in name_fonts() {
        if let Ok(file) = crate::world::read(&format!("fonts/names/{}.ttf", f.face)) {
            // They are needed as long as the program runs.
            text.add_font(&format!("name {}", f.face), file.leak());
        }
    }
}

/// How somebody's name is written, where no team has its own colour.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Written {
    /// 0xrrggbb; `None`: as all names.
    pub color: Option<u32>,
    pub font: Option<&'static NameFont>,
    /// Of the pointer below it: that of their dye, if they wear one.
    pub pointer: Option<u32>,
}

pub fn written(looks: &Loadout) -> Written {
    let of = |slot, key| {
        let item = ig_items::item(&looks.get(slot)?.id).filter(|i| i.slot == slot && !i.free)?;
        u32::from_str_radix(item.look.get(key)?.as_str()?.strip_prefix('#')?, 16).ok()
    };
    let font = looks.get(Slot::NameFont).and_then(|l| name_fonts().iter().find(|f| f.id == l.id));
    Written { color: of(Slot::NameColor, "color"), font, pointer: of(Slot::Dye, "a") }
}

/// Seconds of this taunt, or of the one that everybody has.
pub fn taunt_lasts(look: Option<&Look>) -> f64 {
    let bare = &ig_items::all().slot(Slot::Emote).bare;
    let people = ig_render::people();
    f64::from(people.taunt_lasts(people.taunt(look.map_or(bare, |l| &l.id))))
}

/// What the bots wear that one plays with alone. `src/game/bot-looks.ts`.
pub fn bot(name: &str) -> Option<&'static Loadout> {
    static ALL: OnceLock<HashMap<String, Loadout>> = OnceLock::new();
    let text = include_str!("../../../assets/looks/bots.json");
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| serde_json::from_str(text).expect("the exporter writes it")).get(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_are_those_of_the_robots() {
        let body = ig_pack::Pack::<ig_pack::Character>::read(&crate::world::read("character.pack").unwrap()).unwrap();
        let ours: Vec<String> = SKINS.iter().map(|s| format!("#{:06x}", s.1)).collect();
        assert_eq!(body.head.skins, ours);
        for skin in 0..SKINS.len() {
            assert!(crate::world::read(&format!("pictures/{}.webp", head(skin))).is_ok());
        }
        for team in 0..2 {
            assert!(crate::world::read(&format!("pictures/{}.webp", head_in(Some(team), 0))).is_ok());
        }
        assert_eq!(skin_of("BOT Vex"), skin_of("Vex"));
        assert_eq!(skin_named("skin.sky"), Some(4));
    }

    #[test]
    fn what_the_server_says_is_what_is_drawn() {
        let text = r##"{ "finish": { "d": "gun.dragon", "s": "sheen.gold", "k": "ks.flames" },
            "beam": { "d": "rail.crimson" }, "mark": { "d": "mark.coil", "r": 3 }, "body": { "d": "body.dart" },
            "dye": { "d": "dye.kohaku" }, "hat": { "d": "hat.propeller", "t": "#ff0000", "f": 1, "e": "fx.storm" },
            "trail": { "d": "trail.afterburner", "r": 3 } }"##;
        let looks: Loadout = serde_json::from_str(text).unwrap();
        let w = worn(&looks, "Vex");
        assert_eq!((w.dress.gun.marks, w.dress.body), (3, 2));
        assert!(w.dress.gun.pro && !w.dress.gun.festive);
        assert!(w.dress.effect == ig_render::effect("fx.storm") && w.dress.eyes == ig_render::in_eyes("ks.flames"));
        assert_eq!(w.dress.trail, Some(linear("#ffbd1f")));
        let hat = w.dress.gear[0].unwrap();
        assert!(hat.tint == Some([1.0, 0.0, 0.0]) && hat.festive);
        assert_eq!(w.seen(None, None, [0.5; 3]).paint, w.dress.paint);
        assert!(w.seen(Some([1.0, 0.1, 0.1]), None, [0.5; 3]).forced);
        assert_eq!(worn(&looks, "BOT Vex").dress.spots, w.dress.spots);
        for item in [Slot::Hat, Slot::Face, Slot::Back].into_iter().flat_map(|s| ig_items::all().in_slot(s)) {
            let bare = item.id.ends_with(".none");
            assert!(bare || ig_render::wardrobe().find(&item.id).is_some(), "{}", item.id);
        }
        for item in ig_items::all().in_slot(Slot::Body) {
            assert!(ig_render::people().body(&item.id).is_some(), "{}", item.id);
        }
        for item in ig_items::all().in_slot(Slot::Dye) {
            let known = ig_render::people().paint(&item.id).is_some() || skin_named(&item.id).is_some();
            assert!(known || item.id.ends_with(".none"), "{}", item.id);
        }
        for item in ig_items::all().in_slot(Slot::Finish) {
            assert!(ig_render::all().finish(&item.id).is_some(), "{}", item.id);
        }
        for item in ig_items::all().in_slot(Slot::Beam) {
            assert!(ig_render::all().rail(&item.id).is_some(), "{}", item.id);
        }
        let text = r#"{ "nameFont": { "d": "namefont.serif" }, "nameColor": { "d": "name.gold" } }"#;
        let name = written(&serde_json::from_str(text).unwrap());
        assert_eq!((name.color, name.font.unwrap().face.as_str(), name.pointer), (Some(0xffd24a), "serif", None));
        assert!(written(&looks).pointer.is_some());
        assert_eq!(written(&Loadout::default()), Written::default());
        for item in ig_items::all().in_slot(Slot::NameFont).filter(|i| !i.free) {
            let font = name_fonts().iter().find(|f| f.id == item.id).expect(&item.id);
            assert!(crate::world::read(&format!("fonts/names/{}.ttf", font.face)).is_ok());
        }
        let plain = worn(&Loadout::default(), "Vex");
        assert_eq!((plain.dress.gun, plain.dress.gear, plain.dyed), (GunLook::default(), [None; 3], false));
        assert_eq!(plain.rail, crate::show::plain_rail());
        assert_eq!(bot("Frost").unwrap().id(Slot::Hat), "hat.beanie");
    }
}
