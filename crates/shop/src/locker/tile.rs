//! A thing in the locker, and what can be done with it: `Item` of `src/screens/Locker.tsx`.

use aim_ui::prelude::*;
use ig_items::count;
use ig_shell::kit::{self, Tone, symbols};
use ig_shell::names;

use crate::bits::{Coins, Little, Sure, agreed, asking, buy_face, little, sure};
use crate::known::known;
use crate::locker::shelves::{CaseBox, Shape};
use crate::market::SURE_FROM;
use crate::thing::{Kind, Ranks, Thing, precious};
use crate::tile::{Form, Looks, NOTE, PLUM_LIP, Plate, art, name, note, stage};
use ig_items::Slot;

/// What was pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Pick,
    Equip,
    TakeOff,
    Buy,
    Poor,
    Sell,
    Trade,
    Salvage,
}

impl Shape {
    pub fn form(self) -> Form {
        match self {
            Shape::Stand => Form::STAND,
            Shape::Tall => Form::TALL,
            Shape::Bust => Form::BUST,
            Shape::Sheet => Form::PIECE,
            Shape::Flat => Form::FLAT,
            Shape::Paint => Form::PAINT,
            Shape::Dot => Form { wide: 66.5, art: 0.0, high: 42.0, slab: 42.0, ..Form::STAND },
            Shape::Wide => Form::WIDE,
        }
    }

    /// Nothing stands on it.
    fn bare(self) -> bool {
        matches!(self, Shape::Flat | Shape::Paint | Shape::Wide | Shape::Dot)
    }

    /// How much room it takes in its row: one that says how it is earned may need a second line.
    pub fn high(self, t: &Thing) -> f32 {
        let more = matches!(self, Shape::Bust | Shape::Sheet) && !how(t).is_empty();
        self.form().high + if more { 18.0 } else { 0.0 }
    }
}

fn how(t: &Thing) -> &str {
    let words = match &t.ranks {
        Some(ranks) => ranks.next.as_deref(),
        None => t.lock.as_deref().filter(|_| !t.own && t.price.is_none()),
    };
    words.unwrap_or("")
}

/// Who looks at it.
#[derive(Clone, Copy)]
pub struct Who<'a> {
    pub name: &'a str,
    /// Of the robot, as a slab.
    pub color: Color,
    pub coins: u64,
    /// They may sell and trade.
    pub trades: bool,
    /// Something is on its way to the till.
    pub busy: bool,
}

pub fn item(ui: &mut Ui, (id, at): (Id, Vec2), t: &Thing, shape: Shape, open: bool, who: Who) -> Option<Press> {
    let worn = ui.animate(id.child("on"), f32::from(u8::from(t.on)), Motion::curve(160.0, Curve::OUT));
    let lip = known().lip(t.tier);
    let plate = match (open, t.on) {
        _ if shape == Shape::Paint => painted(t),
        (true, _) => Plate::paper(),
        (_, true) => Plate::of(who.color),
        _ if !t.own => Plate::locked(),
        _ => Plate::plum(),
    };
    let plate = Plate { lip: lip.filter(|_| shape != Shape::Paint).unwrap_or(plate.lip), ..plate };
    let fill = if t.on && !open && shape != Shape::Paint { worn } else { 1.0 };
    let looks = Looks { you: who.name, form: shape.form(), plate, open, center: false, fill };
    let mut press = None;
    let picture = |ui: &mut Ui, el: El| art(ui, el, t, &looks.form, who.name);
    let r = stage(ui, (id, at), &looks, picture, |ui, plate| {
        press = match shape {
            Shape::Wide => wide(ui, id, t, open, who, plate),
            _ => standing(ui, id, t, shape, open, who, plate),
        };
    });
    let again = (r.double_clicked && t.own && !t.on).then_some(Press::Equip);
    press.or(again).or_else(|| r.clicked.then_some(Press::Pick))
}

/// A slab in the colour itself.
fn painted(t: &Thing) -> Plate {
    let own = t.color.unwrap_or(Color::WHITE);
    let face = crate::tile::slab_color(&format!("#{:06x}", own.to_hex()));
    let ink = kit::cloth(Tone::Paper).ink;
    Plate { face, hover: face, lip: own.mix(ink, 0.28), ink }
}

/// One of the ten free colours: a small slab in it.
pub fn dot(ui: &mut Ui, (id, at): (Id, Vec2), t: &Thing) -> bool {
    let own = t.color.unwrap_or(Color::WHITE);
    let ink = kit::cloth(Tone::Paper).ink;
    let seen = ui.peek(id);
    let down = seen.pressed && !t.on;
    let sink = ui.animate(id.child("sink"), if down { 5.0 } else { 0.0 }, Motion::curve(100.0, Curve::OUT));
    let plate = Plate { face: own, hover: own, lip: own.mix(ink, 0.34), ink };
    let el = row().id(id).at(at.x, at.y).size(66.5, 42.0).clickable().quiet_focus();
    let r = el.show(ui, |ui| {
        let feel = crate::tile::Feel { hovered: false, sink, lip: 5.0, ring: seen.focus_visible, fill: 1.0 };
        plate.lay(ui, feel);
        if t.on {
            row().cover().center().show(ui, |ui| _ = icon(symbols::CHECK.0[2], 27.3).color(ink).show(ui));
        }
    });
    r.clicked && !t.on
}

fn mark(ui: &mut Ui, size: f32, ink: Color) {
    icon(symbols::CHECK.0[3], size).color(ink).show(ui);
}

/// On a dark slab small symbols are yellow.
fn accent(plate: Plate) -> Color {
    if plate.ink == kit::CREAM { kit::YELLOW } else { plate.ink }
}

fn standing(ui: &mut Ui, id: Id, t: &Thing, shape: Shape, open: bool, who: Who, plate: Plate) -> Option<Press> {
    let ink = plate.ink;
    // Words alone have their check in the corner, and names are large.
    let corner = matches!(shape, Shape::Flat | Shape::Paint);
    let least = if shape == Shape::Flat { 32.0 } else { 0.0 };
    row().gap(6.0).min_height(least).show(ui, |ui| {
        block().expand(1.0).show(ui, |ui| match t.slot() {
            Some(Slot::NameFont) => {
                let style = TextStyle { line_height: 1.15, ..kit::words(27.0) };
                let style = names::style(&mut ui.res.text, &t.name, names::font(&t.id), style);
                line(&t.name, style).color(ink).show(ui);
            }
            _ => name(ui, t, open, ink),
        });
        if t.copies > 1 {
            line(&t.many, NOTE).color(ink.fade(0.85)).rigid().show(ui);
        }
        if t.on && !open && !corner {
            mark(ui, 18.0, ink);
        }
        if t.fresh && !t.on && !open {
            line("New", NOTE).color(kit::YELLOW).rigid().show(ui);
        }
    });
    if t.on && !open && corner {
        let at = if shape == Shape::Flat { 12.0 } else { 10.0 };
        block().inset(Len::Auto, Len::Auto, at, at).show(ui, |ui| mark(ui, 18.0, ink));
    }
    let words = match (open, &t.note) {
        (true, _) if shape.bare() || t.slot() == Some(Slot::Body) => None,
        (true, Some(words)) => Some(words.as_str()),
        (true, None) => Some(known().word(t.tier)),
        (false, words) => words.as_deref().filter(|_| t.own),
    };
    if let Some(words) = words {
        crate::tile::note_words(ui, words, ink);
    }
    let how = how(t);
    if !how.is_empty() {
        locked(ui, how, plate, !open && shape != Shape::Flat, !open);
    }
    if let (false, false, Some(price)) = (open, t.own, t.price) {
        note(ui, |ui| {
            Coins::on(price.into(), NOTE, ink).show(ui);
            if shape != Shape::Paint {
                spring(ui);
                icon(symbols::LOCK.0[3], 15.0).color(accent(plate)).show(ui);
            }
        });
    }
    if !open {
        return None;
    }
    let flat = shape == Shape::Flat;
    let main = main(ui, id, t, who, if flat { (34.0, 3.0) } else { (38.0, 10.0) }, shape != Shape::Paint);
    let less = if t.own && !t.on && !shape.bare() { small(ui, id, t, who) } else { None };
    main.or(less)
}

/// How to get it, with a lock. `apart`: the lock stands at the far end.
fn locked(ui: &mut Ui, how: &str, plate: Plate, apart: bool, short: bool) {
    let style = TextStyle { line_height: 1.15, ..kit::TEXT };
    let sign = |ui: &mut Ui| icon(symbols::LOCK.0[3], 15.0).color(accent(plate)).show(ui);
    row().min_height(17.0).margin_top(5.0).gap(6.0).align(Align::Start).show(ui, |ui| {
        let words = |ui: &mut Ui| {
            let words = text(how, style).color(plate.ink);
            let words = if short { words.max_lines(2) } else { words };
            block().expand(1.0).show(ui, |ui| words.show(ui));
        };
        if apart {
            words(ui);
            sign(ui);
        } else {
            block().margin_top(1.0).show(ui, |ui| sign(ui));
            words(ui);
        }
    });
}

/// The one thing to do with it. `high`: its height, and how far under the words.
fn main(ui: &mut Ui, id: Id, t: &Thing, who: Who, (high, above): (f32, f32), word: bool) -> Option<Press> {
    let id = id.child("do");
    let plain = |what, tone| Sure { what: (what, 0), ask: false, words: "", tone, busy: false, high, above };
    let words = |words: &'static str| {
        move |ui: &mut Ui, cloth: kit::Cloth| _ = line(words, kit::LABEL).color(cloth.ink).show(ui)
    };
    if t.on {
        return sure(ui, id, plain("off", Tone::Plum), words("Take off")).then_some(Press::TakeOff);
    }
    if t.own {
        return sure(ui, id, plain("on", Tone::Yellow), words("Equip")).then_some(Press::Equip);
    }
    let price = t.price?;
    let poor = who.coins < price.into();
    let asked = format!("Buy for {}?", count(price.into()));
    // On a narrow tile the question must not lose its price.
    let small = !word && asking(ui, id);
    let tone = if poor { Tone::Plum } else { Tone::Yellow };
    let s = Sure { ask: !poor && price >= SURE_FROM, words: &asked, busy: who.busy, ..plain("", tone) };
    let s = Sure { what: (if poor { "poor" } else { "buy" }, price), ..s };
    let s = if small { Sure { words: "", ..s } } else { s };
    let yes = sure(ui, id, s, |ui, cloth| {
        if small {
            line(&asked, kit::TINY).color(cloth.ink).show(ui);
        } else {
            buy_face(ui, cloth, price, word);
        }
    });
    yes.then_some(if poor { Press::Poor } else { Press::Buy })
}

/// What else a spare is good for.
fn small(ui: &mut Ui, id: Id, t: &Thing, who: Who) -> Option<Press> {
    let coin = id.child("salvage");
    let sells = who.trades && t.sells.is_some();
    if !sells && t.salvage.is_none() {
        return None;
    }
    let asked = asking(ui, coin);
    let plain = Little { words: "", sym: None, red: false, busy: who.busy, gain: None };
    let mut press = None;
    row().gap(6.0).margin_x(-2.0).margin_top(9.0).margin_bottom(4.0).show(ui, |ui| {
        if sells && !asked {
            if little(ui, row().key("sell"), Little { words: "Sell", sym: Some(symbols::TAG), ..plain }) {
                press = Some(Press::Sell);
            }
            if little(ui, row().key("trade"), Little { sym: Some(symbols::TRADES), ..plain }) {
                press = Some(Press::Trade);
            }
        }
        let Some(coins) = t.salvage else { return };
        // The last one and anything precious is asked about first.
        let last = t.copies < 2;
        let words = match (asked, last) {
            (true, true) => "Last one?",
            (true, false) => "Sure?",
            _ => "",
        };
        let one = Little { words, red: asked, gain: Some(coins.into()), ..plain };
        if little(ui, row().id(coin).expand(1.0).pad_x(4.0), one) && agreed(ui, coin, last || precious(t.tier)) {
            press = Some(Press::Salvage);
        }
    });
    press
}

// --- one that grows

fn wide(ui: &mut Ui, id: Id, t: &Thing, open: bool, who: Who, plate: Plate) -> Option<Press> {
    let Some(ranks) = &t.ranks else { return None };
    let mut press = None;
    let marks = t.kind == Kind::Slot(Slot::Mark);
    row().height(58.0).pads(if marks { 0.0 } else { 12.0 }, 0.0, 12.0, 0.0).gap(22.0).show(ui, |ui| {
        if marks {
            // As high as the slab and out of it: the gun goes on past the edge.
            let picture = ui.res.images.get(&t.picture);
            let left = Corners([Corner::Round(5.0), Corner::Square, Corner::Square, Corner::Round(5.0)]);
            ui.canvas(block().size(168.0, 58.0), |p, size| p.image(picture, size.to_rect(), left, 1.0));
        }
        row().width(172.0).gap(6.0).rigid().show(ui, |ui| {
            block().expand(1.0).show(ui, |ui| name(ui, t, false, plate.ink));
            if t.on && !open {
                mark(ui, 18.0, plate.ink);
            }
        });
        steps(ui, ranks, plate);
        if open {
            if let Some(next) = &ranks.next {
                block().show(ui, |ui| locked(ui, next, plate, false, false));
            }
            spring(ui);
            block().width(164.0).show(ui, |ui| press = main(ui, id, t, who, (38.0, 0.0), true));
        } else if let Some(next) = &ranks.next {
            spring(ui);
            line(next, NOTE).color(plate.ink).show(ui);
            icon(symbols::LOCK.0[3], 15.0).color(accent(plate)).margin_left(-16.0).show(ui);
        }
    });
    press
}

/// A square for each rank, in its colour once it is reached.
fn steps(ui: &mut Ui, ranks: &Ranks, plate: Plate) {
    let all = known().grown.get(&ranks.id).map_or(&[][..], Vec::as_slice);
    row().gap(5.0).rigid().show(ui, |ui| {
        ui.canvas(block().size(all.len() as f32 * 23.0 - 5.0, 18.0), |p, _| {
            for (i, step) in all.iter().enumerate() {
                let r = rect(i as f32 * 23.0, 0.0, 18.0, 18.0);
                let on = i < ranks.have;
                let face = if on { crate::known::color(&step.color) } else { plate.ink.alpha(0.2) };
                p.shape(r, Corners::round(3.0), face, None);
                if on {
                    let foot = rect(r.x, 15.0, 18.0, 3.0);
                    p.clipped(foot, Corners::SQUARE, |p| {
                        p.shape(r, Corners::round(3.0), Color::hex(0x241630).alpha(0.28), None);
                    });
                }
            }
        });
        if let Some(now) = ranks.have.checked_sub(1).and_then(|i| all.get(i)) {
            line(&now.name, NOTE).color(plate.ink).margin_left(6.0).show(ui);
        }
    });
}

/// The case things of this kind come from, after all of them.
pub fn case(ui: &mut Ui, (id, at): (Id, Vec2), c: &CaseBox) -> bool {
    let plate = Plate { lip: PLUM_LIP, ..Plate::plum() };
    let looks = Looks { you: "", form: Form::STAND, plate, open: false, center: false, fill: 1.0 };
    let picture = |ui: &mut Ui, el: El| {
        ui.canvas(el, |p, room| {
            let id = p.res.images.get(&format!("cases/{}", c.id));
            let (w, h) = p.res.images.size(id);
            // There is some air around it in its picture.
            let high = 126.0;
            let wide = high * w as f32 / h.max(1) as f32;
            p.image(id, rect((room.x - wide) / 2.0, room.y - 0.875 * high, wide, high), Corners::SQUARE, 1.0);
        });
    };
    let r = stage(ui, (id, at), &looks, picture, |ui, plate| {
        line(&c.name, TextStyle { line_height: 1.0, ..kit::LABEL }).color(plate.ink).show(ui);
        note(ui, |ui| Coins::on(c.cost.into(), NOTE, plate.ink).show(ui));
    });
    r.clicked
}
