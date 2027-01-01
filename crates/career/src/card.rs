//! Somebody's card, the same everywhere it shows: a picture with an effect over it, in a border, and
//! on top the emblem and level, name, title, numbers and medals. `src/ui/player-card.tsx`, drawn at any
//! size: a card is 34 by 14.8 of its units.

use aim_ui::prelude::*;
use ig_shell::kit::{self, words};
use ig_shell::names;

use crate::art::{MEDAL_HIGH, emblem, medal_of};
use crate::known::{color, known};
use crate::parts::{badges, fit};
use crate::wire::Card;

pub const WIDE: f32 = 34.0;
pub const HIGH: f32 = 14.8;
/// Words on a card, and the dark behind them.
const PALE: Color = Color::hex(0xFFF4DC);
const DARK: Color = Color::hex(0x120C18);
const EDGE: Color = Color::hex(0x180E20);

/// A colour out of what is known about the look of an item.
fn look(id: &str, key: &str) -> Option<&'static str> {
    ig_items::item(id)?.look.get(key)?.as_str()
}

/// "card.ember" is the picture "career/card/ember". None: there is nothing of it to see.
fn picture(kind: &str, id: &str) -> Option<String> {
    let name = id.split_once('.')?.1;
    (name != "none").then(|| format!("career/{kind}/{name}"))
}

/// The colour in which a card is written.
pub fn accent(style: &str) -> Color {
    look(style, "accent").map_or(PALE, color)
}

/// What a card is made of before its picture is there: the two colours of its gradient.
fn ground(style: &str) -> [Color; 2] {
    let bg = look(style, "bg").unwrap_or("");
    let mut all = bg.match_indices('#').filter_map(|(i, _)| {
        let hex: &str = bg[i + 1..].split(|c: char| !c.is_ascii_hexdigit()).next()?;
        Color::parse(&format!("#{hex}"))
    });
    let first = all.next().unwrap_or(Color::hex(0x1E293B));
    [first, all.next().unwrap_or(first)]
}

/// The picture of a card alone, with its effect and its border, in this box.
pub fn paint_picture(p: &mut Painter, at: Rect, style: &str, border: Option<&str>, fx: Option<&str>, round: f32) {
    let corners = Corners::round(round);
    let [from, to] = ground(style);
    p.gradient(at, corners, 135.0, &[(0.0, from), (1.0, to)]);
    let layers = [("card", Some(style)), ("fx", fx), ("border", border)];
    for (kind, id) in layers {
        let Some(name) = id.and_then(|id| picture(kind, id)) else { continue };
        // A card without a picture is its gradient alone.
        if kind == "card" && name == "career/card/slate" {
            continue;
        }
        let id = p.res.images.get(&name);
        p.image(id, at, corners, 1.0);
    }
}

/// `one`: how large a unit is, as the card's `1em`.
#[track_caller]
pub fn card(ui: &mut Ui, c: &Card, one: f32) {
    let e = |n: f32| n * one;
    let framed = c.border.as_deref().is_some_and(|b| b != "border.none");
    // A border takes 0.8 all around.
    let (foot, high) = if framed { (0.8, 3.9) } else { (0.0, 4.7) };
    let sign = c.emblem.as_deref().and_then(emblem);
    block().size(e(WIDE), e(HIGH)).rigid().show(ui, |ui| {
        ui.canvas(block().cover(), |p, size| {
            let all = size.to_rect();
            let round = e(0.6);
            paint_picture(p, all, &c.style, None, c.fx.as_deref(), round);
            let strip = if framed {
                rect(e(0.8), e(HIGH - foot - high), e(WIDE - 1.6), e(high))
            } else {
                rect(0.0, e(HIGH - high), e(WIDE), e(high))
            };
            let corner = if framed {
                Corners::SQUARE
            } else {
                Corners([Corner::Square, Corner::Square, Corner::Round(round), Corner::Round(round)])
            };
            p.shape(strip, corner, DARK.alpha(0.74), None);
            if let Some(name) = c.border.as_deref().and_then(|b| picture("border", b)) {
                let id = p.res.images.get(&name);
                p.image(id, all, Corners::round(round), 1.0);
            }
            pennant(p, c, sign, one, if framed { (0.8, 6.4) } else { (0.0, 6.9) });
        });
        let top = if framed { 2.0 } else { 1.7 };
        col().at(e(7.0), e(top)).width(e(WIDE - 8.6)).show(ui, |ui| who(ui, c, one));
        row().at(e(1.6), e(HIGH - foot - high)).size(e(WIDE - 3.2), e(high)).gap(e(1.3)).show(ui, |ui| {
            for (i, s) in c.stats.iter().enumerate() {
                let long = s.value.chars().count() > 7;
                let size = if long {
                    1.75
                } else if framed {
                    1.95
                } else {
                    2.2
                };
                col().key(("stat", i)).rigid().show(ui, |ui| {
                    line(&s.value, words(e(size)).line_height(1.0)).color(PALE).show(ui);
                    let small = words(e(1.25).max(12.5_f32.min(e(1.45)))).line_height(1.0);
                    line(known().number_name(&s.label), small).color(PALE.alpha(0.8)).margin_top(e(0.15)).show(ui);
                });
            }
            spring(ui);
            let size = e(if framed { 3.0 } else { 3.4 });
            row().gap(e(0.4)).show(ui, |ui| {
                for pin in c.pins.iter().filter_map(|id| medal_of(id, true)).take(3) {
                    medal(ui, pin, size);
                }
            });
        });
    });
}

/// A medal this wide.
#[track_caller]
pub fn medal(ui: &mut Ui, art: Icon, wide: f32) {
    let el = block().key(art.name).size(wide, wide * MEDAL_HIGH).rigid();
    ui.canvas(el, |p, size| p.icon(art, size.to_rect(), kit::palette().cream));
}

/// Hangs from the upper edge: the emblem over the level.
fn pennant(p: &mut Painter, c: &Card, sign: Option<Icon>, one: f32, (top, high): (f32, f32)) {
    let e = |n: f32| n * one;
    let (x, y, w, h) = (e(1.6), e(top), e(4.4), e(high));
    let dark = DARK.alpha(0.86);
    let flag = Path::polygon([(0.0, 0.0), (w, 0.0), (w, h), (w / 2.0, h - e(1.1)), (0.0, h)].map(|(x, y)| vec2(x, y)));
    p.path(&flag, vec2(x, y), Ink::Fill, dark);
    let level = c.level.to_string();
    let middle = y + (h - e(1.1)) / 2.0;
    let style = |size: f32| words(e(size)).line_height(1.0);
    let Some(sign) = sign else {
        let w2 = p.number_width(&level, style(2.8));
        p.number(&level, style(2.8), vec2(x + (w - w2) / 2.0, middle - e(1.4)), PALE);
        return;
    };
    let all = 2.8 + 0.3 + 1.9;
    let from = middle - e(all) / 2.0;
    p.icon(sign, rect(x + (w - e(2.8)) / 2.0, from, e(2.8), e(2.8)), accent(&c.style));
    let w2 = p.number_width(&level, style(1.9));
    p.number(&level, style(1.9), vec2(x + (w - w2) / 2.0, from + e(3.1)), PALE);
}

/// Name and title, with the dark edge that lets them be read on any picture.
fn who(ui: &mut Ui, c: &Card, one: f32) {
    let big = words(2.6 * one).line_height(1.15);
    let marks = [c.admin, c.verified, c.aim.as_deref() == Some("pad")].into_iter().filter(|on| *on).count() as f32;
    let room = (WIDE - 8.6 - marks * 2.3) * one;
    let style = fit(ui, &c.name, big, room, 0.6);
    let style = names::style(&mut ui.res.text, &c.name, c.font.as_deref().and_then(names::font), style);
    let own = c.name_color.as_deref().and_then(|id| look(id, "color")).map_or(PALE, color);
    row().height(2.6 * 1.15 * one).gap(0.65 * one).show(ui, |ui| {
        edged(&c.name, style, own).max_width(room).show(ui);
        badges(ui, c.admin, c.verified, c.aim.as_deref() == Some("pad"), 2.6 * one * 1.06);
    });
    if let Some(title) = c.title.as_deref().filter(|t| !t.is_empty()) {
        edged(title, words(1.5 * one).line_height(1.2), accent(&c.style)).margin_top(0.15 * one).show(ui);
    }
}

fn edged(s: &str, style: TextStyle, color: Color) -> Text<'_> {
    let edge = Shadow { spread: 0.065 * style.size, ..Shadow::glow(0.0, EDGE.alpha(0.92)) };
    let soft = Shadow { offset: vec2(0.0, 0.06 * style.size), ..Shadow::glow(0.3 * style.size, EDGE.alpha(0.85)) };
    line(s, style).color(color).shadow(soft).shadow(edge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_of_a_card_has_its_picture() {
        use ig_items::Slot::{Card, CardBorder, CardFx};
        for (slot, kind) in [(Card, "card"), (CardBorder, "border"), (CardFx, "fx")] {
            for item in ig_items::all().in_slot(slot).filter(|i| i.id != "card.slate") {
                let Some(name) = picture(kind, &item.id) else { continue };
                assert!(ig_shell::files::read(&format!("pictures/{name}.webp")).is_ok(), "{name}");
            }
        }
        assert_eq!(ground("card.slate").map(Color::to_hex), [0x1E293B, 0x0B1220]);
        assert_eq!(accent("card.gold").to_hex(), 0xFBBF24);
        assert_eq!(picture("border", "border.none"), None);
    }
}
