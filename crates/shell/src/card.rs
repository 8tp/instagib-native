//! Somebody's card: what the server says of it, the picture of it with what lies over and around that,
//! and the plate with their name. The Drive-in shows it beside them, and the end of a match lets them
//! stand in front of it. `CardArt`, `Pins` and `Plate` of `src/ui/player-plate.tsx`.

use std::collections::HashMap;
use std::sync::OnceLock;

use aim_ui::prelude::*;
use ig_items::{Loadout, Slot};
use serde::Deserialize;
use serde_json::Value;

use crate::kit::{self, INK, symbols, words};
use crate::names;

/// `CardPayload` of `src/game/types.ts`: what of somebody's card is shown.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Card {
    pub level: u32,
    pub style: String,
    pub border: Option<String>,
    pub fx: Option<String>,
    pub emblem: Option<String>,
    pub name_color: Option<String>,
    pub font: Option<String>,
    pub title: Option<String>,
    pub pins: Vec<String>,
    /// Up to three, which they have chosen themselves.
    pub stats: Vec<Stat>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stat {
    pub label: String,
    pub value: String,
}

impl Card {
    /// As it comes with a request.
    pub fn of(v: Option<&Value>) -> Option<Card> {
        v.and_then(|v| Card::deserialize(v).ok())
    }

    /// Somebody in a match. What they wear is known from the start, the rest when the match is over, and
    /// never of a bot. `cardFor` in `replay-cinematic.ts`.
    pub fn worn(card: Option<&Card>, looks: Option<&Loadout>, bot: bool) -> Card {
        let mut all = card.cloned().unwrap_or_default();
        if let Some(looks) = looks {
            let of = |slot| looks.get(slot).map(|l| l.id.clone());
            (all.border, all.fx, all.emblem) = (of(Slot::CardBorder), of(Slot::CardFx), of(Slot::Emblem));
            (all.name_color, all.font) = (of(Slot::NameColor), of(Slot::NameFont));
            if card.is_none() && !bot {
                all.style = of(Slot::Card).unwrap_or_default();
                let title = of(Slot::Title).and_then(|id| ig_items::item(&id)?.look.get("text")?.as_str());
                all.title = title.map(Into::into);
            }
        }
        if card.is_none() && bot {
            all.title = Some("Bot".into());
        }
        all
    }

    /// Their three numbers, and what each is. Of whoever never sent a card: kills, deaths and headshots of
    /// this match. `Numbers` of `player-plate.tsx`.
    pub fn numbers(&self, tally: [u32; 3]) -> Vec<(String, String)> {
        let of = |label: &str, value: &str| {
            let value = match value.parse::<u64>() {
                Ok(n) if value.len() > 3 => ig_items::count(n),
                _ => value.to_owned(),
            };
            let label = label.to_lowercase();
            let one = if value == "1" { label.strip_suffix('s').map(str::to_owned) } else { None };
            (value, one.unwrap_or(label))
        };
        if self.stats.is_empty() {
            let named = ["kills", "deaths", "headshots"].into_iter().zip(tally);
            return named.map(|(label, n)| of(label, &n.to_string())).collect();
        }
        self.stats.iter().take(3).map(|s| of(&s.label, &s.value)).collect()
    }

    /// The colour of their name, if they have one of their own.
    pub fn ink(&self) -> Option<Color> {
        Color::parse(ig_items::item(self.name_color.as_deref()?)?.look.get("color")?.as_str()?)
    }

    /// The files of its picture, the lowest first. `window`: with the border that goes around a window.
    pub fn layers(&self, window: bool) -> [Option<String>; 3] {
        let border = if window { "window" } else { "border" };
        [layer("card", Some(&self.style)), layer("fx", self.fx.as_deref()), layer(border, self.border.as_deref())]
    }
}

/// "card.ember" is the picture "career/card/ember". None: there is nothing of it to see.
fn layer(kind: &str, id: Option<&str>) -> Option<String> {
    let name = id?.split_once('.')?.1;
    (name != "none" && !(kind == "card" && name == "slate")).then(|| format!("career/{kind}/{name}"))
}

// --- colours

fn bright(c: Color) -> f32 {
    let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
}

/// The same as a slab with dark words on it: a dark one is made lighter until they can be read.
/// `slabColor` of `src/screens/look.ts`.
pub fn slab_color(mut c: Color) -> Color {
    let ink = bright(INK) + 0.05;
    for _ in 0..20 {
        if (bright(c) + 0.05) / ink >= 4.8 {
            break;
        }
        c = c.mix(Color::WHITE, 0.1);
    }
    c
}

/// A soft light around the middle of this box, as a CSS `radial-gradient(closest-side, …)`.
pub fn light(p: &mut Painter, r: Rect, stops: &[(f32, Color)]) {
    // The fill is as round as the box is square.
    let side = r.w.max(r.h);
    let square = rect(-side / 2.0, -side / 2.0, side, side);
    let m = Affine::scale(r.w / side, r.h / side);
    let m = Affine { tx: r.x + r.w / 2.0, ty: r.y + r.h / 2.0, ..m };
    p.transformed(m, |p| {
        let fill = Fill::Radial { center: vec2(0.5, 0.5), radius: 0.5, stops: Stops::new(stops) };
        p.shape(square, Corners::round(side / 2.0), fill, None);
    });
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
/// How much higher than wide a medal is.
pub const MEDAL_HIGH: f32 = 45.0 / 42.0;

const STAFF: Icon = Icon::new(
    "card-staff",
    r##"<svg viewBox="0 0 24 24"><path d="M2.6 8.4l4 3.3L12 4.6l5.4 7.1 4-3.3-1.7 10H4.3z" fill="#ffcf3f" stroke="#7a5a10" stroke-width="1.1"/><circle cx="2.6" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="21.4" cy="8.4" r="1.4" fill="#ffe79a"/><circle cx="12" cy="4.6" r="1.5" fill="#ffe79a"/></svg>"##,
);
const VERIFIED: Icon = Icon::new(
    "card-verified",
    r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#3b9eff"/><path d="M6.5 12.5l3.4 3.4L17.6 8.4" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round"/></svg>"##,
);
const PAD: Icon = Icon::new(
    "card-pad",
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
            let svg = struck(career.glyphs.get(glyph)?, tiers.get(id.as_str()).copied().unwrap_or(1));
            Some((id.clone(), icon_of(format!("card-medal-{id}"), svg)))
        });
        let glyphs = |kind: &str, cut: &str| {
            let glyph = |(id, glyph): (&String, &String)| {
                let glyph = glyph.replace("var(--cut)", cut);
                let svg = format!(r##"<svg viewBox="0 0 24 24" fill="currentColor">{glyph}</svg>"##);
                (id.clone(), icon_of(format!("card-{kind}-{id}"), svg))
            };
            career.glyphs.iter().map(glyph).collect()
        };
        Drawn { medals: medals.collect(), emblems: glyphs("glyph", "#35214a"), on_paper: glyphs("paper", "#fbf0dc") }
    })
}

/// "emblem.skull", seen through to the plum of a plate or to paper. None: there is nothing of it to see.
pub fn emblem(id: &str, paper: bool) -> Option<Icon> {
    let all = if paper { &drawn().on_paper } else { &drawn().emblems };
    all.get(id.trim_start_matches("emblem.")).copied()
}

/// What an achievement hangs on.
pub fn medal(id: &str) -> Option<Icon> {
    drawn().medals.get(id).copied()
}

/// The toolkit tells icons apart by a name that lives as long as the program does.
fn icon_of(name: String, svg: String) -> Icon {
    Icon::new(name.leak(), svg.leak())
}

fn struck(glyph: &str, tier: usize) -> String {
    let kind = tier.clamp(1, 4) - 1;
    let (shape, [metal, edge, on]) = (SHAPES[kind], METALS[kind]);
    let glyph = glyph.replace("var(--cut)", metal).replace("currentColor", on);
    let round = r##"stroke-linecap="round""##;
    format!(
        r##"<svg viewBox="-1 -1 42 45"><path d="{shape}" transform="translate(0 3)" fill="#24142e" stroke="#24142e" stroke-width="2.2" {round}/><path d="{shape}" fill="{metal}" stroke="#24142e" stroke-width="2.2" {round}/><path d="{shape}" transform="translate(3 3) scale(.85)" fill="none" stroke="{edge}" stroke-width="1.8" {round}/><g transform="translate(9.2 9.2) scale(.9)" fill="{on}">{glyph}</g></svg>"##
    )
}

// --- the card

/// Somebody's colour where a card has no picture: deep enough that a robot of that colour stands out.
pub fn deep(color: Color) -> Color {
    color.mix(INK, 0.42)
}

/// A box of one colour, with a light in it.
pub fn plain(p: &mut Painter, r: Rect, corners: Corners, color: Color) {
    p.shape(r, corners, color, None);
    p.clipped(r, corners, |p| {
        let spot = rect(r.x + (0.64 - 0.7) * r.w, r.y + (0.62 - 1.1) * r.h, 1.4 * r.w, 2.2 * r.h);
        let lit = color.mix(Color::WHITE, 0.22);
        light(p, spot, &[(0.0, lit), (1.0, lit.alpha(0.0))]);
    });
}

/// The picture of a card, filling this box. Without one: their colour.
pub fn art(p: &mut Painter, r: Rect, corners: Corners, card: Option<&Card>, color: Color) {
    plain(p, r, corners, deep(color));
    for name in card.into_iter().flat_map(|c| c.layers(false)).flatten() {
        let id = p.res.images.get(&name);
        p.image(id, r, corners, 1.0);
    }
}

/// The same over a whole window. `at`: which part of what is too wide is to be seen, 0 its left and 1 its
/// right end. `over`: so much of the box is below the window, which its border goes around.
pub fn window_art(p: &mut Painter, r: Rect, card: &Card, color: Color, at: f32, over: f32) {
    plain(p, r, Corners::SQUARE, deep(color));
    let [picture, effect, border] = card.layers(true);
    for name in [picture, effect].into_iter().flatten() {
        let id = p.res.images.get(&name);
        let (w, h) = p.res.images.size(id);
        if h > 0 {
            let k = (r.w / w as f32).max(r.h / h as f32);
            let (w, h) = (w as f32 * k, h as f32 * k);
            p.image(id, rect(r.x + (r.w - w) * at, r.y + (r.h - h) / 2.0, w, h), Corners::SQUARE, 1.0);
        }
    }
    let Some(name) = border else { return };
    let id = p.res.images.get(&name);
    let (w, h) = p.res.images.size(id);
    if h > 0 {
        // Stretched: it goes along every edge, whatever the window is like.
        let (w, h) = (w as f32, h as f32);
        let m = Affine { tx: r.x, ty: r.y, ..Affine::scale(r.w / w, (r.h - over) / h) };
        p.transformed(m, |p| p.image(id, rect(0.0, 0.0, w, h), Corners::SQUARE, 1.0));
    }
}

/// The plate with somebody's name. Its sizes are in a unit of its own; it is 6.8 of them high.
pub struct Plate<'a> {
    pub name: &'a str,
    /// Of their robot.
    pub color: Color,
    pub card: Option<&'a Card>,
    /// Staff, verified, and aims with a controller.
    pub marks: [bool; 3],
    /// In place of their emblem and level, or of the robot of whoever has none.
    pub count: Option<u32>,
    /// Under the name.
    pub under: Option<&'a str>,
    /// The name, whatever else stands there, and what is quieter.
    pub inks: [Color; 3],
    /// It lies over a match, on a panel that may be hard to read on.
    pub on_match: bool,
    /// So far from its place the name still is.
    pub away: f32,
}

impl Plate<'_> {
    pub const HIGH: f32 = 6.8;

    /// `el`: its panel, as a row.
    pub fn show(&self, ui: &mut Ui, el: El, one: f32) {
        let e = |n: f32| n * one;
        let [own, text, dim] = self.inks;
        let words_in = |s: &str, style: TextStyle, ink: Color, ui: &mut Ui| {
            let words = if self.on_match { kit::on_panel(s, style, ink) } else { line(s, style).color(ink) };
            words.min_width(0.0).show(ui);
        };
        el.height(e(Self::HIGH)).clip().align(Align::Center).show(ui, |ui| {
            block().at(0.0, 0.0).size(e(0.4), e(Self::HIGH)).fill(slab_color(self.color)).leaf(ui);
            row().margin_left(e(1.7)).gap(e(0.55)).align(Align::Center).rigid().show(ui, |ui| {
                let level = self.card.map_or(0, |c| c.level);
                let Some(number) = self.count.or((level > 0).then_some(level)) else {
                    icon(symbols::ROBOT.0[0], e(3.6)).color(text).show(ui);
                    return;
                };
                let sign = self.card.and_then(|c| emblem(c.emblem.as_deref()?, false));
                if let Some(sign) = sign.filter(|_| self.count.is_none()) {
                    icon(sign, e(2.7)).color(text).show(ui);
                }
                let style = kit::big(e(3.9)).line_height(1.0);
                match self.on_match {
                    true => kit::count_on_panel(number, style, text).show(ui),
                    false => aim_ui::prelude::number(number, style).color(text).show(ui),
                };
            });
            row().height(e(Self::HIGH)).align(Align::Center).min_width(0.0).expand(1.0).clip().show(ui, |ui| {
                let names = col().pads(e(1.5), 0.0, e(1.9), 0.0).gap(e(0.34)).min_width(0.0).expand(1.0);
                names.offset(self.away, 0.0).show(ui, |ui| {
                    let usual = words(e(3.9 * fit(self.name))).line_height(1.12);
                    row().gap(0.2 * usual.size).align(Align::Center).show(ui, |ui| {
                        let font = self.card.and_then(|c| names::font(c.font.as_deref()?));
                        let style = names::style(&mut ui.res.text, self.name, font, usual);
                        words_in(self.name, style, own, ui);
                        let size = (0.7 * usual.size).max(14.0);
                        let marks = [(STAFF, size), (VERIFIED, size), (PAD, 1.15 * size)];
                        for ((mark, size), _) in marks.into_iter().zip(self.marks).filter(|m| m.1) {
                            icon(mark, size).key(mark.name).color(own).show(ui);
                        }
                    });
                    if let Some(under) = self.under.filter(|t| !t.is_empty()) {
                        words_in(under, words(e(1.7)).line_height(1.0), dim, ui);
                    }
                });
            });
        });
    }
}

/// Long names get smaller, so the plate stays a plate.
fn fit(name: &str) -> f32 {
    match name.chars().count() {
        16.. => 0.55,
        13.. => 0.64,
        10.. => 0.74,
        8.. => 0.82,
        _ => 0.89,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_items::Look;

    #[test]
    fn there_is_a_medal_and_an_emblem() {
        assert!(medal("first_frag").unwrap().svg.contains("#dd8a4c"));
        assert!(emblem("emblem.star", false).is_some() && emblem("star", true).is_some());
        assert!(emblem("emblem.none", false).is_none());
    }

    #[test]
    fn a_card_has_what_they_wear_on_it() {
        let card = Card::of(Some(&serde_json::json!({ "level": 7, "style": "card.ember", "border": "border.none" })));
        let mut looks = Loadout::default();
        let all = [(Slot::CardBorder, "border.rope"), (Slot::Card, "card.koi"), (Slot::NameColor, "name.gold")];
        for (slot, id) in all {
            looks.set(slot, Some(Look { id: id.into(), ..Look::default() }));
        }
        let worn = Card::worn(card.as_ref(), Some(&looks), false);
        let [picture, effect, border] = worn.layers(true);
        assert_eq!((picture.as_deref(), effect), (Some("career/card/ember"), None));
        for name in [picture, border].into_iter().flatten().chain(worn.layers(false).into_iter().flatten()) {
            assert!(crate::files::read(&format!("pictures/{name}.webp")).is_ok(), "{name}");
        }
        // Whoever never said what their card is like has the one they wear, and a bot its colour.
        assert_eq!(Card::worn(None, Some(&looks), false).style, "card.koi");
        let bot = Card::worn(None, None, true);
        assert_eq!((bot.layers(true), bot.title.as_deref()), ([None, None, None], Some("Bot")));
        assert_eq!(layer("card", Some("card.slate")), None);
    }

    #[test]
    fn a_card_says_what_they_chose_to_say() {
        let said =
            serde_json::json!({ "stats": [{ "label": "Kills", "value": "9000" }, { "label": "Wins", "value": "1" }] });
        let card = Card::of(Some(&said)).unwrap();
        let all = |card: &Card| card.numbers([12, 1, 0]).iter().map(|n| format!("{} {}", n.0, n.1)).collect::<Vec<_>>();
        assert_eq!(all(&card), ["9,000 kills", "1 win"]);
        assert_eq!(all(&Card::default()), ["12 kills", "1 death", "0 headshots"]);
    }
}
