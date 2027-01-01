//! A player's card, drawn: `src/ui/player-card.tsx` and its `.css`, in the same measures. It is 340 by
//! 148 and is drawn in whatever size it gets.

use aim_ui::draw::ImageId;
use aim_ui::prelude::*;
use ig_items::{Slot, all, item};
use ig_shell::kit;
use ig_shell::names;

use crate::known::color;
use crate::medals::{self, emblem};

/// What is on it. Ids where there are pictures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Face {
    pub name: String,
    pub level: u32,
    pub picture: String,
    pub border: String,
    pub effect: String,
    pub emblem: String,
    /// The id of the name's colour.
    pub color: String,
    /// And that of its font.
    pub font: String,
    pub title: String,
    /// A number and what it counts.
    pub stats: Vec<(String, String)>,
    /// Achievements.
    pub pins: Vec<String>,
    pub verified: bool,
    pub admin: bool,
}

const INK: Color = Color::hex(0xFFF4DC);
const CUT: Color = Color::hex(0x120C18);
const EDGE: Color = Color::hex(0x180E20);
const PENNANT: Icon = Icon::new("pennant", r#"<svg viewBox="0 0 44 69"><path d="M0 0H44V69L22 58L0 69Z"/></svg>"#);
const PENNANT_LOW: Icon =
    Icon::new("pennant-low", r#"<svg viewBox="0 0 44 64"><path d="M0 0H44V64L22 53L0 64Z"/></svg>"#);
const VERIFIED: Icon = Icon::new(
    "verified",
    r##"<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="11" fill="#3b9eff"/><path d="M6.5 12.5l3.4 3.4L17.6 8.4" fill="none" stroke="#fff" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
);
const ADMIN: Icon = Icon::new(
    "admin",
    r##"<svg viewBox="0 0 24 24"><path d="M2.6 8.4l4 3.3L12 4.6l5.4 7.1 4-3.3-1.7 10H4.3z" fill="#ffcf3f" stroke="#7a5a10" stroke-width="1.1" stroke-linejoin="round"/><circle cx="2.6" cy="8.4" r="1.4" fill="#ffe79a" stroke="#7a5a10" stroke-width="0.7"/><circle cx="21.4" cy="8.4" r="1.4" fill="#ffe79a" stroke="#7a5a10" stroke-width="0.7"/><circle cx="12" cy="4.6" r="1.5" fill="#ffe79a" stroke="#7a5a10" stroke-width="0.7"/></svg>"##,
);
/// How small a name gets before it is cut.
const LEAST: f32 = 0.62;

fn is(id: &str, slot: Slot) -> bool {
    !id.is_empty() && id != all().slot(slot).bare
}

/// "card.inferno" as "inferno".
fn short(id: &str) -> &str {
    id.split_once('.').map_or(id, |(_, name)| name)
}

/// A card's own colours: two behind its picture, and one for what stands on it.
fn paint(id: &str) -> ([Color; 2], Color) {
    let look = item(id).map(|i| &i.look);
    let text = |key| look.and_then(|l| l.get(key)?.as_str());
    let bg = text("bg").unwrap_or("#1e293b");
    let mut all = bg.match_indices('#').filter_map(|(i, _)| Color::parse(bg.get(i..i + 7)?));
    let first = all.next().unwrap_or(Color::BLACK);
    ([first, all.next_back().unwrap_or(first)], text("accent").map_or(INK, color))
}

/// One of the pictures a card is made of, all over it.
fn layer(p: &mut Painter, name: &str, r: Rect) {
    let id = p.res.images.get(name);
    p.image(id, r, Corners::SQUARE, 1.0);
}

/// The picture with its effect, in its border.
fn scene(p: &mut Painter, f: &Face, r: Rect, k: f32, strip: bool) {
    let framed = is(&f.border, Slot::CardBorder);
    let (bg, _) = paint(&f.picture);
    p.gradient(r, Corners::SQUARE, 135.0, &[(0.0, bg[0]), (1.0, bg[1])]);
    // The plain one has no picture.
    if is(&f.picture, Slot::Card) {
        layer(p, &format!("items/{}", f.picture), r);
    }
    // These two without a card under them are of `crates/career/tools/pictures.mjs`.
    if is(&f.effect, Slot::CardFx) {
        layer(p, &format!("career/fx/{}", short(&f.effect)), r);
    }
    if strip {
        let (inset, high) = if framed { (8.0 * k, 39.0 * k) } else { (0.0, 47.0 * k) };
        let foot = rect(r.x + inset, r.y + r.h - inset - high, r.w - 2.0 * inset, high);
        p.fill(foot, CUT.alpha(0.74));
    }
    if framed {
        layer(p, &format!("career/border/{}", short(&f.border)), r);
    }
}

/// Only the picture: how a part of a card is shown in a list.
pub fn sheet(ui: &mut Ui, el: El, picture: &str) {
    let bg = paint(&all().slot(Slot::Card).bare).0;
    ui.canvas(el, |p, size| {
        let (r, round) = (size.to_rect(), Corners::round(6.0 * size.x / 340.0));
        p.gradient(r, round, 135.0, &[(0.0, bg[0]), (1.0, bg[1])]);
        let id = p.res.images.get(picture);
        p.image(id, r, round, 1.0);
    });
}

/// One line with a thin dark edge, so that it can be read on any picture. How wide it is.
fn named(p: &mut Painter, words: &str, style: TextStyle, r: Rect, ink: Color) -> f32 {
    let id = p.res.text.shape(&[(words, style)]);
    let soft = Shadow { offset: vec2(0.0, 0.06 * style.size), ..Shadow::glow(0.3 * style.size, EDGE.alpha(0.85)) };
    let edge = Shadow { spread: 0.065 * style.size, ..Shadow::glow(0.5, EDGE.alpha(0.92)) };
    for s in [soft, edge] {
        p.text_shadow(id, r, 0.0, 1, s);
    }
    p.shaped_text(id, r, 0.0, 1, &[ink]);
    p.res.text.measure(id, f32::INFINITY, 1).x
}

pub fn show(ui: &mut Ui, el: El, f: &Face) {
    let accent = paint(&f.picture).1;
    let sign = is(&f.emblem, Slot::Emblem).then(|| emblem(ui, &f.emblem, accent));
    let pins: Vec<ImageId> = f.pins.iter().map(|id| medals::badge(ui, id, true)).collect();
    ui.canvas(el, |p, size| {
        let k = size.x / 340.0;
        let r = size.to_rect();
        p.clipped(r, Corners::round(6.0 * k), |p| {
            scene(p, f, r, k, true);
            pennant(p, f.level, sign, is(&f.border, Slot::CardBorder), k);
            words(p, f, accent, k);
            foot(p, f, &pins, k);
        });
    });
}

fn pennant(p: &mut Painter, level: u32, sign: Option<ImageId>, framed: bool, k: f32) {
    let (top, high, shape) = if framed { (8.0, 64.0, PENNANT_LOW) } else { (0.0, 69.0, PENNANT) };
    p.icon(shape, rect(16.0 * k, top * k, 44.0 * k, high * k), CUT.alpha(0.86));
    let style = kit::words(if sign.is_some() { 19.0 } else { 28.0 } * k);
    let style = TextStyle { line_height: 1.0, ..style };
    let high = high - 11.0;
    let mut y = top * k + (high * k - style.size) / 2.0;
    if let Some(sign) = sign {
        y -= 15.5 * k;
        p.image(sign, rect(24.0 * k, y, 28.0 * k, 28.0 * k), Corners::SQUARE, 1.0);
        y += 31.0 * k;
    }
    let text = level.to_string();
    let w = p.number_width(&text, style);
    p.number(&text, style, vec2(38.0 * k - w / 2.0, y), INK);
}

fn words(p: &mut Painter, f: &Face, accent: Color, k: f32) {
    let framed = is(&f.border, Slot::CardBorder);
    let (x, y) = (70.0 * k, if framed { 20.0 } else { 17.0 } * k);
    let signs = [(f.admin, ADMIN), (f.verified, VERIFIED)];
    let signs = signs.into_iter().filter(|(on, _)| *on).map(|(_, icon)| icon);
    let room = 254.0 * k - 26.0 * k * signs.clone().count() as f32;
    let ink = if is(&f.color, Slot::NameColor) {
        item(&f.color).and_then(|i| i.look.get("color")?.as_str()).map_or(INK, color)
    } else {
        INK
    };
    let whole = TextStyle { line_height: 1.15, ..kit::words(26.0 * k) };
    let id = p.res.text.shape(&[(&f.name, whole)]);
    let wide = p.res.text.measure(id, f32::INFINITY, 1).x;
    let fit = (room / wide.max(1.0) * 0.99).clamp(LEAST, 1.0);
    let style = TextStyle { size: whole.size * fit, line_height: 1.15 / fit, ..whole };
    let line = 29.9 * k;
    let style = names::style(&mut p.res.text, &f.name, names::font(&f.font), style);
    let w = named(p, &f.name, style, rect(x, y, room, line), ink).min(room);
    for (i, icon) in signs.enumerate() {
        let side = 19.2 * k;
        let at = x + w + 6.5 * k + i as f32 * (side + 4.0 * k);
        p.icon(icon, rect(at, y + (line - side) / 2.0, side, side), INK);
    }
    if !f.title.is_empty() {
        let style = TextStyle { line_height: 1.2, ..kit::words(15.0 * k) };
        named(p, &f.title, style, rect(x, y + line + 1.5 * k, 254.0 * k, 18.0 * k), accent);
    }
}

fn foot(p: &mut Painter, f: &Face, pins: &[ImageId], k: f32) {
    let framed = is(&f.border, Slot::CardBorder);
    let (top, high) = if framed { (101.0 * k, 39.0 * k) } else { (101.0 * k, 47.0 * k) };
    let mut x = 16.0 * k;
    for (value, name) in &f.stats {
        let long = value.chars().count() > 7;
        let size = if long {
            17.5
        } else if framed {
            19.5
        } else {
            22.0
        };
        let big = TextStyle { line_height: if long { 1.25 } else { 1.0 }, ..kit::words(size * k) };
        let small = TextStyle { line_height: 1.0, ..kit::words(12.5 * k) };
        let (high_of, gap) = (big.size * big.line_height, 1.9 * k);
        let y = top + (high - high_of - gap - small.size) / 2.0;
        p.number(value, big, vec2(x, y), INK);
        let under = p.text(name, small, vec2(x, y + high_of + gap), INK.alpha(0.8));
        x += p.number_width(value, big).max(under.x) + 13.0 * k;
    }
    // Long numbers beside them make the badges smaller, and never push them out.
    let n = pins.len() as f32;
    let free = (324.0 * k - x - (n - 1.0).max(0.0) * 4.0 * k) / n.max(1.0);
    let side = free.min(if framed { 30.0 } else { 34.0 } * k).max(0.0);
    for (i, id) in pins.iter().rev().enumerate() {
        let at = 324.0 * k - side - i as f32 * (side + 4.0 * k);
        let tall = side * medals::HIGH;
        p.image(*id, rect(at, top + (high - tall) / 2.0, side, tall), Corners::SQUARE, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_its_colours() {
        assert_eq!(paint("card.slate").0.map(Color::to_hex), [0x1E293B, 0x0B1220]);
        assert_eq!(paint("card.koi").0.map(Color::to_hex), [0x12403F, 0x12403F]);
        for card in all().in_slot(Slot::Card) {
            assert_ne!(paint(&card.id).1, INK, "{}", card.id);
        }
    }
}
