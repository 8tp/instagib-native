//! Somebody's card as it is shown beside them: the picture of it with its effect, border and medals, and
//! the name plate under that. `CardArt`, `Pins` and `Plate` of `src/ui/player-plate.tsx`.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::{self, symbols, words};
use ig_shell::names;
use serde::Deserialize;

use super::data::Card;
use super::known::{INK, color_of, slab_color};

const PLUM: Color = Color::hex(0x35214A);
const DIM: Color = Color::hex(0xCDBFD6);
/// So many medals are on a card at most.
const PINS: usize = 3;

/// Somebody, as far as the line has told us.
#[derive(Clone, Copy, Debug)]
pub struct Star<'a> {
    pub name: &'a str,
    pub looks: &'a Loadout,
    pub admin: bool,
    pub verified: bool,
    /// Aims with a controller.
    pub pad: bool,
}

// --- small drawings: `src/ui/card/medal.tsx`, `src/ui/badges.tsx`

const SHAPES: [&str; 4] = [
    "M20 2.5 A17.5 17.5 0 1 1 19.99 2.5Z",
    "M20 1.6 L36 10.8 V29.2 L20 38.4 L4 29.2 V10.8Z",
    "M20 1.4 L25.4 6 L32.4 5.6 L33.6 12.6 L39 17.2 L36 23.6 L36.6 30.6 L29.8 32.4 L25.4 38 L20 34.6 L14.6 38 L10.2 32.4 L3.4 30.6 L4 23.6 L1 17.2 L6.4 12.6 L7.6 5.6 L14.6 6Z",
    "M20 1 L25 7.8 L33.4 6.6 L32.2 15 L39 20 L32.2 25 L33.4 33.4 L25 32.2 L20 39 L15 32.2 L6.6 33.4 L7.8 25 L1 20 L7.8 15 L6.6 6.6 L15 7.8Z",
];
/// The metal, its light edge, and what stands on it.
const METALS: [[&str; 3]; 4] = [
    ["#dd8a4c", "#f5b27a", "#4a2114"],
    ["#bccad6", "#eff5f9", "#2c3550"],
    ["#ffcb1f", "#fff0a8", "#6a3205"],
    ["#3b2850", "#8d6fb0", "#ffd95c"],
];
const MEDAL_HIGH: f32 = 45.0 / 42.0;

const STAFF: Icon = Icon::new(
    "plaza-staff",
    r##"<svg viewBox="0 0 24 24"><path d="M2.6 8.4l4 3.3L12 4.6l5.4 7.1 4-3.3-1.7 10H4.3z" fill="#ffcf3f" stroke="#7a5a10" stroke-width="1.1"/><circle cx="2.6" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="21.4" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="12" cy="4.6" r="1.5" fill="#ffe79a"/></svg>"##,
);
const VERIFIED: Icon = Icon::new(
    "plaza-verified",
    r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#3b9eff"/><path d="M6.5 12.5l3.4 3.4L17.6 8.4" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round"/></svg>"##,
);
const PAD: Icon = Icon::new(
    "plaza-pad",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M7 4.500h12c3 0 4.600 1.600 5.100 4.600l1.500 9.600c.6 3.700-3.700 5.300-5.800 2.500L17 17.500H9l-2.800 3.700C4.100 24-.2 22.400.4 18.700L1.900 9.100C2.400 6.100 4 4.500 7 4.500zM7 7.300v2.200H4.800v2.700H7v2.200h2.700v-2.200h2.200V9.500H9.700V7.300zM18.300 8.200a2.700 2.700 0 1 0 0 5.400a2.700 2.700 0 1 0 0-5.400z"/></svg>"##,
);

#[derive(Deserialize)]
struct Career {
    glyphs: HashMap<String, String>,
    feats: HashMap<String, String>,
}

#[derive(Deserialize)]
struct Feats {
    all: Vec<Feat>,
}

#[derive(Deserialize)]
struct Feat {
    id: String,
    tier: usize,
}

#[derive(Default)]
struct Drawn {
    medals: HashMap<String, Icon>,
    emblems: HashMap<String, Icon>,
    /// The same, seen through to something light: for the signs in the lot.
    #[cfg_attr(not(feature = "world"), allow(dead_code))]
    on_paper: HashMap<String, Icon>,
}

fn drawn() -> &'static Drawn {
    static ALL: OnceLock<Drawn> = OnceLock::new();
    ALL.get_or_init(|| {
        let all = ig_items::all();
        let (Ok(career), Ok(feats)) = (all.part::<Career>("career"), all.part::<Feats>("feats")) else {
            return Drawn::default();
        };
        let tiers: HashMap<&str, usize> = feats.all.iter().map(|f| (f.id.as_str(), f.tier)).collect();
        let medals = career.feats.iter().filter_map(|(id, glyph)| {
            let svg = medal(career.glyphs.get(glyph)?, tiers.get(id.as_str()).copied().unwrap_or(1));
            Some((id.clone(), icon_of(format!("plaza-medal-{id}"), svg)))
        });
        let glyphs = |kind: &str, cut: &str| {
            let glyph = |(id, glyph): (&String, &String)| {
                let glyph = glyph.replace("var(--cut)", cut);
                let svg = format!(r##"<svg viewBox="0 0 24 24" fill="currentColor">{glyph}</svg>"##);
                (id.clone(), icon_of(format!("plaza-{kind}-{id}"), svg))
            };
            career.glyphs.iter().map(glyph).collect()
        };
        Drawn { medals: medals.collect(), emblems: glyphs("glyph", "#35214a"), on_paper: glyphs("paper", "#fbf0dc") }
    })
}

/// "emblem.skull" as on the paper of a sign. None: there is nothing of it to see.
#[cfg_attr(not(feature = "world"), allow(dead_code))]
pub fn emblem(id: &str) -> Option<Icon> {
    drawn().on_paper.get(id.trim_start_matches("emblem.")).copied()
}

/// The toolkit tells icons apart by a name that lives as long as the program does.
fn icon_of(name: String, svg: String) -> Icon {
    Icon::new(name.leak(), svg.leak())
}

fn medal(glyph: &str, tier: usize) -> String {
    let kind = tier.clamp(1, 4) - 1;
    let (shape, [metal, edge, on]) = (SHAPES[kind], METALS[kind]);
    let glyph = glyph.replace("var(--cut)", metal).replace("currentColor", on);
    let round = r##"stroke-linecap="round""##;
    format!(
        r##"<svg viewBox="-1 -1 42 45"><path d="{shape}" transform="translate(0 3)" fill="#24142e" stroke="#24142e" stroke-width="2.2" {round}/><path d="{shape}" fill="{metal}" stroke="#24142e" stroke-width="2.2" {round}/><path d="{shape}" transform="translate(3 3) scale(.85)" fill="none" stroke="{edge}" stroke-width="1.8" {round}/><g transform="translate(9.2 9.2) scale(.9)" fill="{on}">{glyph}</g></svg>"##
    )
}

// --- the card

/// "card.ember" is the picture "career/card/ember". None: there is nothing of it to see.
fn layer(kind: &str, id: Option<&str>) -> Option<String> {
    let name = id?.split_once('.')?.1;
    (name != "none" && !(kind == "card" && name == "slate")).then(|| format!("career/{kind}/{name}"))
}

/// The picture of the card, filling this box. Without one: their colour.
fn art(p: &mut Painter, size: Vec2, card: Option<&Card>, color: Color) {
    let (all, round) = (size.to_rect(), Corners::round(4.5));
    let plain = color.mix(INK, 0.42);
    p.shape(all, round, plain, None);
    p.clipped(all, round, |p| {
        let (w, h) = (size.x, size.y);
        let spot = rect(0.64 * w - 0.7 * w, 0.62 * h - 1.1 * h, 1.4 * w, 2.2 * h);
        let lit = plain.mix(Color::WHITE, 0.22);
        super::bits::light(p, spot, &[(0.0, lit), (1.0, lit.alpha(0.0))]);
    });
    let Some(card) = card else { return };
    let layers =
        [layer("card", Some(&card.style)), layer("fx", card.fx.as_deref()), layer("border", card.border.as_deref())];
    for name in layers.into_iter().flatten() {
        let id = p.res.images.get(&name);
        p.image(id, all, round, 1.0);
    }
}

/// 34 of `one` wide and 19.4 high. `between` is drawn before its plate.
pub fn card(ui: &mut Ui, star: Star, card: Option<&Card>, one: f32, between: impl FnOnce(&mut Ui)) {
    let e = |n: f32| n * one;
    let color = color_of(star.name, star.looks);
    block().size(e(34.0), e(19.4)).rigid().show(ui, |ui| {
        ui.canvas(block().at(0.0, 0.0).size(e(34.0), e(14.8)), |p, size| {
            let shade = Shadow { offset: vec2(0.0, e(0.4)), ..Shadow::glow(e(1.2), Color::hex(0x1E0E2A).alpha(0.45)) };
            p.shadow(size.to_rect(), Corners::round(e(0.5)), shade);
            art(p, size, card, color);
        });
        let pins = card.map_or(&[][..], |c| &c.pins);
        row().inset(Len::Auto, e(1.4), e(1.4), Len::Auto).gap(e(0.64)).show(ui, |ui| {
            for art in pins.iter().filter_map(|id| drawn().medals.get(id)).take(PINS) {
                let el = block().key(art.name).size(e(4.0), e(4.0 * MEDAL_HIGH)).rigid();
                ui.canvas(el, |p, size| p.icon(*art, size.to_rect(), kit::CREAM));
            }
        });
        between(ui);
        plate(ui, star, card, color, one);
    });
}

fn plate(ui: &mut Ui, star: Star, card: Option<&Card>, color: Color, one: f32) {
    let e = |n: f32| n * one;
    let foot = Corners([Corner::Square, Corner::Square, Corner::Round(e(0.5)), Corner::Round(e(0.5))]);
    let el = row().inset(0.0, Len::Auto, 0.0, 0.0).height(e(6.8)).corners(foot).fill(PLUM).clip();
    el.align(Align::Center).show(ui, |ui| {
        block().at(0.0, 0.0).size(e(0.4), e(6.8)).fill(slab_color(color)).leaf(ui);
        row().margin_left(e(1.7)).gap(e(0.55)).align(Align::Center).rigid().show(ui, |ui| {
            let level = card.map_or(0, |c| c.level);
            if level == 0 {
                icon(symbols::ROBOT.0[0], e(3.6)).color(kit::CREAM).show(ui);
                return;
            }
            let emblem = card.and_then(|c| c.emblem.as_deref()?.strip_prefix("emblem."));
            if let Some(sign) = emblem.and_then(|id| drawn().emblems.get(id)) {
                icon(*sign, e(2.7)).color(kit::CREAM).show(ui);
            }
            number(level, kit::big(e(3.9)).line_height(1.0)).color(kit::CREAM).show(ui);
        });
        let names = col().pads(e(1.5), 0.0, e(1.9), 0.0).gap(e(0.34)).min_width(0.0).expand(1.0);
        names.show(ui, |ui| {
            // Long names get smaller, so the plate stays a plate.
            let fit = match star.name.chars().count() {
                16.. => 0.55,
                13.. => 0.64,
                10.. => 0.74,
                8.. => 0.82,
                _ => 0.89,
            };
            let usual = words(e(3.9 * fit)).line_height(1.12);
            row().gap(0.2 * usual.size).align(Align::Center).show(ui, |ui| {
                let font = card.and_then(|c| names::font(c.font.as_deref()?));
                let style = names::style(&mut ui.res.text, star.name, font, usual);
                let own = card.and_then(|c| ig_items::item(c.name_color.as_deref()?)?.look.get("color")?.as_str());
                let own = own.and_then(Color::parse).unwrap_or(kit::CREAM);
                line(star.name, style).color(own).min_width(0.0).show(ui);
                let size = (0.7 * usual.size).max(14.0);
                let marks = [(star.admin, STAFF, size), (star.verified, VERIFIED, size), (star.pad, PAD, 1.15 * size)];
                for (_, mark, size) in marks.into_iter().filter(|m| m.0) {
                    icon(mark, size).key(mark.name).color(own).show(ui);
                }
            });
            if let Some(title) = card.and_then(|c| c.title.as_deref()).filter(|t| !t.is_empty()) {
                line(title, words(e(1.7)).line_height(1.0)).color(DIM).min_width(0.0).show(ui);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_medal_and_an_emblem() {
        let all = drawn();
        assert!(all.medals["first_frag"].svg.contains("#dd8a4c") && all.emblems.contains_key("star"));
        assert_eq!(layer("card", Some("card.ember")).as_deref(), Some("career/card/ember"));
        assert_eq!((layer("border", Some("border.none")), layer("card", Some("card.slate"))), (None, None));
    }
}
