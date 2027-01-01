//! Before a trade. The mouse is caught, so nothing here is a slab: keys only. The card of whoever is in
//! reach and looked at; somebody who would like something, at the right edge; what one says over one's
//! head; and the chip that leads to somebody. `screens/plaza/{Meet,Way,Seat,Cars}.tsx`, `meet.css`.

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::{self, Does, What, symbols, words};
use ig_shell::{Cx, Doll, Shown};

use super::bits::{cap, eased, since, tag};
use super::card::{Star, card};
use super::data::{self, Card};
use super::known::{INK, YES_ON_PAPER, color_of, slab_color};
use super::stand::head;
use crate::guide::Way;
use crate::inside::signs::Place;
use crate::talk::Talk;
use crate::wire::{Asks, Kind, Person};

/// So far it stays off the edge of the picture.
const EDGE: f32 = 12.0;
/// A card's unit.
const ONE: f32 = 9.0;
/// Before whoever asks would take the arm down they wave again.
const WAVES: f32 = 1.6;
const NO: Color = Color::hex(0xFF8A73);
const POP: Curve = Curve::Bezier(0.3, 1.6, 0.5, 1.0);

fn star<'a>(name: &'a str, p: Option<&'a Person>) -> Star<'a> {
    static BARE: std::sync::LazyLock<Loadout> = std::sync::LazyLock::new(Loadout::default);
    Star {
        name,
        looks: p.and_then(|p| p.looks.as_ref()).unwrap_or(&BARE),
        admin: p.is_some_and(|p| p.admin),
        verified: p.is_some_and(|p| p.verified),
        pad: p.and_then(|p| p.aim.as_ref()?.as_str()) == Some("pad"),
    }
}

/// A controller's buttons for the two keys of the place.
pub const ASK: What = What::Letter(Does::Inspect);
pub const FIGHT: What = What::Letter(Does::Center);

/// A point of the page that something is put at: where it stands in the world, or a part of the page
/// until that is known.
pub fn at(ui: &Ui, place: Place, or: (f32, f32)) -> Vec2 {
    let window = ui.window();
    place.map_or(vec2(window.x * or.0, window.y * or.1), |[x, y]| vec2(x, y))
}

/// Comes in: a little smaller first, for a sixth of a second.
fn popped(ui: &mut Ui, id: Id) -> (f32, f32) {
    let t = since(ui, id, true).unwrap_or(0.0);
    let k = eased(ui, t, 160.0, Curve::Bezier(0.2, 0.9, 0.3, 1.2));
    (0.86 + 0.14 * k, k.clamp(0.0, 1.0))
}

/// A key and its word, as large as they stand on the picture.
fn key_word(ui: &mut Ui, what: What, key: &str, word: &str) {
    row().key(word).gap(11.0).align(Align::Center).rigid().show(ui, |ui| {
        cap(ui, Some(what), key, 46.0, 28.0, 5.0);
        tag(word, words(32.0).line_height(1.0)).show(ui);
    });
}

// --- near

pub struct Near<'a> {
    pub id: &'a str,
    pub place: Place,
    pub ask: char,
    /// None: there are no battles now.
    pub fight: Option<char>,
}

pub fn near(ui: &mut Ui, cx: &mut Cx, talk: &Talk, n: Near) {
    let Some(p) = talk.people.get(n.id) else { return };
    let known = if p.guest { None } else { data::card(cx.desk, &p.name) };
    let (grow, seen) = popped(ui, Id::global(("near", n.id)));
    let (to, window) = (at(ui, n.place, (0.565, 0.42)), ui.window());
    // Whole, in the picture.
    let (w, h) = (34.0 * ONE, 19.4 * ONE + 60.0);
    let x = to.x.min(window.x - w - EDGE).max(EDGE);
    let y = to.y.min(window.y - h - EDGE).max(EDGE);
    let el = col().key(("near", n.id)).at(x, y).width(34.0 * ONE).pivot(0.0, 0.6);
    el.scale(grow).opacity(seen).show(ui, |ui| {
        card(ui, star(&p.name, Some(p)), known.as_ref(), ONE, |_| {});
        row().margin_top(14.0).min_height(46.0).gap(20.0).align(Align::Center).show(ui, |ui| {
            if let Some(a) = talk.asked.iter().find(|a| a.to == n.id) {
                let sign = if a.kind == Kind::Battle { symbols::DUEL } else { symbols::TRADES };
                kit::sym_on_picture(ui, sign, 34.0);
                tag("Asked", words(32.0).line_height(1.0)).show(ui);
            } else if p.trades && !p.busy {
                let mut name = [0; 4];
                key_word(ui, ASK, n.ask.encode_utf8(&mut name), "Trade");
                if let Some(key) = n.fight.filter(|_| !p.no_battles) {
                    key_word(ui, FIGHT, key.encode_utf8(&mut name), "Battle");
                }
            }
        });
    });
}

// --- asked

/// Somebody would like to trade with us; gone after a while. `all`: seconds there were when it came.
pub fn asked(ui: &mut Ui, cx: &mut Cx, talk: &Talk, ask: &Asks, known: Option<&Card>, all: f64) {
    let p = talk.people.get(&ask.from.id);
    let who = star(&ask.from.name, p);
    let t = since(ui, Id::global(("asked", ask.id)), true).unwrap_or(0.0);
    let side = eased(ui, t, 260.0, Curve::Bezier(0.2, 0.9, 0.3, 1.15));
    ui.keep_animating();
    let (window, wide) = (ui.window(), 34.0 * ONE + 20.0);
    let x = window.x - 36.0 - wide + (1.0 - side) * (wide + 40.0);
    let y = (0.21 * window.y).round();
    let battle = ask.kind == Kind::Battle;
    let fill = kit::SHADE.alpha(0.95);
    let el = col().key(("asked", ask.id)).at(x, y).width(wide).pads(10.0, 10.0, 10.0, 20.0);
    el.corners(kit::ROUND).fill(fill).show(ui, |ui| {
        card(ui, who, known, ONE, |ui| {
            // Themselves, waving, out of the card. They are there from head to foot: the name and the rest of
            // the panel lie over the legs, so no more of them than that hides. (A little smaller than in the
            // web game, which cuts them off, and has a still of them.)
            let r = rect(x + 10.0 + 1.4 * ONE, y + 10.0 - 6.2 * ONE, 24.0 * ONE, 32.2 * ONE);
            let doing = Some(("emote.wave".to_owned(), t % WAVES));
            let what = Shown::Robot { looks: who.looks.clone(), skin: super::known::skin(who.name), doing };
            cx.dolls.push(Doll { at: r, what, turn: -0.35, near: 1.0 });
            // The card lies behind them, its words before.
            ui.canvas(block().cover(), |p, _| p.split());
        });
        ui.canvas(block().inset(0.0, 0.0, 0.0, 0.0), |p, size| {
            let top = 10.0 + 19.0 * ONE;
            let low = rect(0.0, top, size.x, size.y - top);
            p.clipped(low, Corners::SQUARE, |p| p.shape(size.to_rect(), kit::ROUND, kit::SHADE, None));
        });
        let style = words(27.0).line_height(1.0);
        row().margin_top(13.0).margin_x(4.0).gap(9.0).align(Align::Center).show(ui, |ui| {
            let plum = kit::cloth(kit::Tone::Plum);
            let (sign, word) = match () {
                () if battle => (symbols::DUEL, "Battle?"),
                () if ask.from.friend => (symbols::PEOPLE, "Trade?"),
                () => (symbols::TRADES, "Trade?"),
            };
            kit::sym(ui, sign, 27.0, plum);
            line(word, style).color(kit::CREAM).show(ui);
            spring(ui);
            for (key, sign, ink) in [("1", symbols::CHECK, kit::cloth(kit::Tone::You).face), ("2", symbols::CLOSE, NO)]
            {
                row().key(key).gap(7.0).margin_left(8.0).align(Align::Center).show(ui, |ui| {
                    cap(ui, What::named(key), key, 36.0, 23.0, 5.0);
                    icon(sign.0[0], 26.0).color(ink).show(ui);
                });
            }
        });
        // How long it stays.
        let left = (talk.until(ask.until) / all.max(0.1)).clamp(0.0, 1.0) as f32;
        ui.canvas(block().inset(0.0, 0.0, 0.0, 0.0), |p, size| {
            let strip = rect(0.0, size.y - 6.0, size.x * left, 6.0);
            p.clipped(strip, Corners::SQUARE, |p| p.shape(size.to_rect(), kit::ROUND, kit::YELLOW, None));
        });
    });
}

// --- what one says

/// Over somebody's head. `ok`: no words, but that they are ready.
pub fn bubble(ui: &mut Ui, id: Id, at: Vec2, words: &str, ok: bool) {
    let t = since(ui, id, true).unwrap_or(0.0);
    let grow = eased(ui, t, 200.0, POP);
    let style = kit::MID.line_height(1.0);
    let high = if ok { 48.0 } else { 47.0 };
    let middle = row().id(id).at(at.x - 200.0, at.y - high).width(400.0).justify(Justify::Center);
    let el = row().height(high).pad_x(if ok { 12.0 } else { 16.0 }).pivot(0.5, 1.2).scale(grow).center();
    middle.show(ui, |ui| {
        _ = el.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let r = size.to_rect();
                let shade = Color::hex(0x1E0E2A).alpha(0.35);
                p.shadow(r, Corners::round(9.0), Shadow { offset: vec2(0.0, 4.0), ..Shadow::glow(12.0, shade) });
                p.shape(r, Corners::round(9.0), kit::CREAM, None);
                let tip = Path::polygon([vec2(-9.0, 0.0), vec2(9.0, 0.0), vec2(0.0, 9.0)]);
                p.path(&tip, vec2(size.x / 2.0, size.y - 1.0), Ink::Fill, kit::CREAM);
            });
            if ok {
                icon(symbols::CHECK.0[0], 30.0).color(YES_ON_PAPER).show(ui);
            } else {
                line(words, style).color(INK).show(ui);
            }
        })
    });
}

// --- the way

const ARROW: Icon =
    Icon::new("plaza-way", r#"<svg viewBox="0 0 24 24"><path d="M12 1.500 21 21l-9-5.200L3 21z"/></svg>"#);
/// In parts of half the window: an oval that stays clear of the crosshair, the gun and the score.
const WIDE: f32 = 0.8;
const HIGH: f32 = 0.6;
/// The middle of the top belongs to others.
const BESIDE: f32 = 0.42;

/// On which side the chip stood last: it changes that only for somebody who is clearly on the other.
#[derive(Clone, Copy, Debug)]
pub struct Side(f32);

impl Default for Side {
    fn default() -> Side {
        Side(1.0)
    }
}

/// Leads to somebody: their head, the way, how far.
pub fn way(ui: &mut Ui, name: &str, looks: &Loadout, way: Way, side: &mut Side) {
    let window = ui.window();
    let turn = way.right.atan2(way.ahead) as f32;
    if turn.abs() > 0.08 {
        side.0 = turn.signum();
    }
    let a = side.0 * (turn.abs() * 1.35).clamp(BESIDE, 1.9);
    let (x, y) = (window.x / 2.0 * (1.0 + a.sin() * WIDE), window.y / 2.0 * (1.0 - a.cos() * HIGH));
    let style = kit::big(25.0).line_height(1.0);
    row().at(x - 200.0, y - 20.0).size(400.0, 40.0).justify(Justify::Center).show(ui, |ui| {
        let chip = row().height(40.0).pads(9.0, 0.0, 11.0, 5.0).gap(7.0).align(Align::Center);
        chip.corners(kit::ROUND).fill(kit::PANEL).show(ui, |ui| {
            row().height(35.0).align(Align::End).show(ui, |ui| head(ui, name, looks, 34.0, 38.0));
            block().size(21.5, 21.5).rotate(turn.to_degrees()).show(ui, |ui| {
                icon(ARROW, 21.5).color(kit::BRIGHT).show(ui);
            });
            number(way.far, style).color(kit::BRIGHT).min_width(27.5).show(ui);
            let color = slab_color(color_of(name, looks));
            ui.canvas(block().cover(), |p, size| {
                let foot = rect(0.0, size.y - 5.0, size.x, 5.0);
                p.clipped(foot, Corners::SQUARE, |p| p.shape(size.to_rect(), kit::ROUND, color, None));
                p.fill(rect(0.0, size.y - 6.0, size.x, 1.0), Color::BLACK.alpha(0.45));
            });
        });
    });
    let under = row().at(x - 200.0, y + 25.0).width(400.0).justify(Justify::Center);
    under.show(ui, |ui| _ = kit::on_match(name, words(17.0), kit::BRIGHT).show(ui));
}

// --- places

/// The key at a machine or a car, its middle there.
pub fn prompt(ui: &mut Ui, id: Id, at: Vec2, what: What, key: char, word: &str) {
    let (grow, seen) = popped(ui, id);
    let mut name = [0; 4];
    let name = key.encode_utf8(&mut name);
    let el = row().id(id).at(at.x - 400.0, at.y).width(800.0).justify(Justify::Center);
    el.scale(grow).opacity(seen).show(ui, |ui| key_word(ui, what, name, word));
}
