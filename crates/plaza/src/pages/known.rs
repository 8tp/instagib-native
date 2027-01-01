//! What the pages know before the server says anything: colours of rarity and of robots, and how large
//! each thing stands in its picture. Of `content.json`'s part `shop` and the shop's own sizes.

use ig_shell::portrait;
use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::*;
use ig_items::{Loadout, Slot, Tier};
use serde::Deserialize;

/// The dark behind words, and of words on paper.
pub const INK: Color = Color::hex(0x241630);
pub const SHADE: Color = Color::hex(0x1E0E2A);
pub const RED: Color = Color::hex(0xC03E2F);
pub const TOMATO: Color = Color::hex(0xFF4D2E);
pub const OFF_INK: Color = Color::hex(0xB3A3BD);
pub const PAPER_LIP: Color = Color::hex(0xC3A184);
/// Ticked, on something dark and on paper.
pub const YES: Color = Color::hex(0x7ED34F);
pub const YES_ON_PAPER: Color = Color::hex(0x3F8A2F);

#[derive(Deserialize)]
struct Shop {
    lips: HashMap<Tier, Option<String>>,
    words: HashMap<Tier, String>,
    skins: Vec<String>,
}

fn shop() -> &'static Shop {
    static ALL: OnceLock<Shop> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| ig_items::all().part("shop").expect("content.json has the shop"))
}

/// Under a slab, in the colour of its rarity. None: the slab's own.
pub fn lip(tier: Tier) -> Option<Color> {
    shop().lips.get(&tier)?.as_deref().and_then(Color::parse)
}

pub fn tier_word(tier: Tier) -> &'static str {
    shop().words.get(&tier).map_or("", String::as_str)
}

/// The colour of a robot as it is seen, of the ten there are pictures of: its dye, or by its name
/// (`skinColorFor` in `character/skin.ts`).
pub fn skin_hex(name: &str, looks: &Loadout) -> &'static str {
    let skins = &shop().skins;
    let dye = looks.get(Slot::Dye).and_then(|d| ig_items::item(&d.id)?.look.get("hex")?.as_str());
    let one = dye.and_then(|hex| skins.iter().find(|s| *s == hex));
    one.map_or(skins[skin(name)].as_str(), String::as_str)
}

/// Which of the ten, by the name alone.
pub fn skin(name: &str) -> usize {
    let hash = name.encode_utf16().fold(2_166_136_261_u32, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
    hash as usize % shop().skins.len().max(1)
}

/// A robot's colour as it is, whatever the dye.
pub fn color_of(name: &str, looks: &Loadout) -> Color {
    let dye = looks.get(Slot::Dye).and_then(|d| ig_items::item(&d.id)?.look.get("hex")?.as_str());
    Color::parse(dye.unwrap_or(skin_hex(name, looks))).unwrap_or(Color::WHITE)
}

/// The same as a slab with dark words on it: a dark one is made lighter until they can be read.
/// `slabColor` of `src/screens/look.ts`.
pub fn slab_color(mut c: Color) -> Color {
    let ink = light(INK) + 0.05;
    for _ in 0..20 {
        if (light(c) + 0.05) / ink >= 4.8 {
            break;
        }
        c = c.mix(Color::WHITE, 0.1);
    }
    c
}

fn light(c: Color) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
}

/// How much of the studio's frame a thing fills, and the width of its picture for a height of 1.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Size(pub f32, pub f32, pub f32);

pub fn size_of(id: &str) -> Option<Size> {
    static ALL: OnceLock<HashMap<String, Size>> = OnceLock::new();
    let read = || serde_json::from_str(include_str!("../../../shop/src/sizes.json")).expect("a test reads it");
    ALL.get_or_init(read).get(id).copied()
}

/// The same for its picture by name: one that was drawn just so is cut to the thing itself.
pub fn laid_as(picture: &str, id: &str, (w, h): (f32, f32), x: f32, foot: f32) -> Rect {
    let Some([.., wide]) = portrait::part(picture) else { return laid(id, (w, h), x, foot) };
    let high = h.min(w / wide);
    rect(x - high * wide / 2.0, foot - high, high * wide, high)
}

/// How a square picture is laid so that the thing in it fits into this box, in the middle of its floor.
pub fn laid(id: &str, (w, h): (f32, f32), x: f32, foot: f32) -> Rect {
    let Size(_, part, wide) = size_of(id).unwrap_or(Size(1.0, 1.0, 1.0));
    let high = h.min(w / wide);
    // In the square nothing is less than seven tenths high.
    let inside = part.max(0.7).min(1.0 / wide);
    let side = high / inside;
    rect(x - side / 2.0, foot - (side + high) / 2.0, side, side)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_exported_can_be_read() {
        assert_eq!((lip(Tier::Common), lip(Tier::Rare)), (None, Some(Color::hex(0x3F7FD0))));
        assert_eq!(tier_word(Tier::Relic), "Relic");
        // What `skinColorFor` answers.
        let hex = |name| skin_hex(name, &Loadout::default());
        assert_eq!([hex("tester"), hex("pal"), hex("rookie")], ["#27b8ff", "#c976ff", "#e7cb34"]);
        assert_eq!(slab_color(Color::hex(0xA4DD2B)).to_hex(), 0xA4DD2B);
        let Size(_, part, wide) = size_of("hat.tophat").unwrap();
        let at = laid("hat.tophat", (100.0, 50.0), 60.0, 80.0);
        assert!(at.h >= 50.0 && (at.x + at.w / 2.0 - 60.0).abs() < 1e-3 && part > 0.0 && wide > 1.0);
    }
}
