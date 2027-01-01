//! A thing on its slab, small: in an offer, on the shelf, on the last page. The whole of it is one
//! button. What is special about it colours the light behind it and its slab, so the same hat without
//! that is another thing at a glance. `screens/plaza/Stand.tsx`.

use aim_ui::prelude::*;
use aim_ui::text::TextEngine;
use ig_items::{Loadout, Slot};
use ig_shell::kit::{self, Symbol, Tone, symbols, words};
use ig_shell::names;

use super::bits::{self, big, coins, crossed, light, shake, since, struck, swaying};
use super::goods::Good;
use super::known::{INK, OFF_INK, PAPER_LIP, RED, SHADE, YES, YES_ON_PAPER, laid, lip, robot, tier_word};

const LIP: f32 = 6.0;

/// The picture of a thing in a box of this size, on the middle of its floor.
pub fn picture(p: &mut Painter, good: &Good, size: Vec2, seen: f32) {
    let id = p.res.images.get(&good.picture);
    if p.res.images.state(id) != ImageState::Ready {
        let at = rect(size.x / 2.0 - 17.0, size.y - 44.0, 34.0, 34.0);
        return p.faded(0.3, |p| p.icon(good.kind.symbol().0[0], at, kit::CREAM));
    }
    let at = match good.slot {
        // Cards and their like are 340 by 148 in a square's place.
        Some(Slot::Card | Slot::CardBorder | Slot::CardFx) => {
            let wide = (0.96 * size.x).min(size.y * 340.0 / 148.0);
            let high = wide * 148.0 / 340.0;
            rect((size.x - wide) / 2.0, size.y - high, wide, high)
        }
        _ => laid(&good.id, (0.96 * size.x, size.y), size.x / 2.0, size.y),
    };
    p.image(id, at, Corners::SQUARE, seen);
}

/// A name's colour, a title: words, and not a thing one could hold.
fn worded(good: &Good) -> bool {
    matches!(good.slot, None | Some(Slot::NameFont | Slot::NameColor | Slot::Title))
}

/// What is written in its place, and how: a colour and a letter as our own name.
fn said<'a>(text: &mut TextEngine, good: &'a Good, you: &'a str) -> (&'a str, TextStyle) {
    let own = matches!(good.slot, Some(Slot::NameFont | Slot::NameColor)) && !you.is_empty();
    let said = if own { you } else { &good.name };
    (said, names::style(text, said, names::font(&good.id).filter(|_| own), words(22.0)))
}

/// It in the air: in the middle of its box, and nothing until its picture is there.
pub fn flying(p: &mut Painter, good: &Good, size: Vec2, you: &str) {
    if !worded(good) {
        let id = p.res.images.get(&good.picture);
        if p.res.images.state(id) == ImageState::Ready {
            picture(p, good, size, 1.0);
        }
        return;
    }
    let (said, style) = said(&mut p.res.text, good, you);
    let id = p.res.text.shape(&[(said, style)]);
    let wide = p.res.text.measure(id, f32::INFINITY, 0);
    let at = rect((size.x - wide.x) / 2.0, (size.y - wide.y) / 2.0, wide.x, wide.y);
    p.text_shadow(id, at, 0.0, 0, Shadow::glow(6.0, kit::NIGHT.alpha(0.6)));
    p.shaped_text(id, at, 0.0, 0, &[good.color.unwrap_or(kit::CREAM)]);
}

/// The same built as a box, with what is only words, too.
#[track_caller]
pub fn art(ui: &mut Ui, el: El, good: &Good, you: &str) {
    if !worded(good) {
        ui.canvas(el, |p, size| picture(p, good, size, 1.0));
        return;
    }
    el.show(ui, |ui| {
        row().cover().justify(Justify::Center).align(Align::End).show(ui, |ui| {
            let (said, style) = said(&mut ui.res.text, good, you);
            kit::on_picture(said, style).color(good.color.unwrap_or(kit::CREAM)).show(ui);
        });
    });
}

/// How large it all is.
#[derive(Clone, Copy)]
pub struct Form {
    /// None: as wide as there is room.
    pub wide: Option<f32>,
    pub most: f32,
    pub pic: f32,
    pub face: f32,
    pub text: f32,
    pub pad: f32,
    /// No room for the second line: the slab has the colour.
    pub tight: bool,
    /// On the last page: no slab, a line under it.
    pub flat: bool,
    /// … or over it.
    pub over: bool,
    /// At a car: the price stands under the name, and the slab has the colour of the rest.
    pub rows: bool,
}

impl Form {
    pub const COUNTER: Form = Form {
        wide: None,
        most: f32::MAX,
        pic: 76.0,
        face: 44.0,
        text: 18.0,
        pad: 9.0,
        tight: false,
        flat: false,
        over: false,
        rows: false,
    };
    pub const MANY: Form = Form { text: 14.0, pad: 5.0, tight: true, ..Form::COUNTER };
    pub const SHELF: Form = Form { wide: Some(94.0), pic: 48.0, face: 38.0, text: 16.0, ..Form::COUNTER };
    pub const SHEET: Form = Form { most: 150.0, pic: 102.0, face: 48.0, pad: 0.0, flat: true, ..Form::COUNTER };
    pub const GOT: Form =
        Form { wide: Some(124.0), pic: 78.0, face: 50.0, pad: 0.0, flat: true, over: true, ..Form::COUNTER };
    pub const CAR: Form = Form { wide: Some(128.0), pic: 74.0, face: 56.0, text: 18.0, rows: true, ..Form::COUNTER };
}

/// What happened to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Plain,
    /// It came just now.
    Fresh,
    /// It was taken out: only its shadow is there.
    Gone,
    /// It is in the offer already.
    In,
}

/// What stands at the corner of the slab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    Check,
    Heart,
    /// It stands on the car.
    Car,
    /// They would like it.
    Wish,
}

pub struct Stand<'a> {
    pub id: Id,
    pub good: &'a Good,
    pub form: Form,
    /// A better one of these lay here before.
    pub was: Option<&'a Good>,
    /// So many of them.
    pub count: usize,
    pub price: Option<i64>,
    pub paper: bool,
    pub mark: Mark,
    pub state: State,
    /// The name a name's colour is shown with.
    pub you: &'a str,
    pub press: bool,
    /// It can be taken with the mouse and pulled aside.
    pub pull: bool,
}

impl<'a> Stand<'a> {
    pub fn new(id: Id, good: &'a Good, form: Form, you: &'a str) -> Stand<'a> {
        Stand {
            id,
            good,
            form,
            was: None,
            count: 1,
            price: None,
            paper: false,
            mark: Mark::None,
            state: State::Plain,
            you,
            press: false,
            pull: false,
        }
    }

    /// Its slab: face, under the pointer, lip, ink.
    fn cloth(&self) -> [Color; 4] {
        let (paper, good) = (self.paper, self.good);
        let c = kit::cloth(if paper { Tone::Paper } else { Tone::Plum });
        let low = if paper || self.form.flat { PAPER_LIP } else { Color::hex(0x23142F) };
        let rare = lip(good.tier).unwrap_or(low);
        if self.was.is_some() {
            return [RED, RED, rare, Color::WHITE];
        }
        match good.glow {
            _ if self.state == State::Gone => [INK.alpha(0.72), INK.alpha(0.72), RED, OFF_INK],
            Some(q) if paper => [q.mix(c.face, 0.7), q.mix(c.face, 0.78), rare, c.ink],
            Some(q) => [q.mix(INK, 0.58), q.mix(INK, 0.46), rare, c.ink],
            None if paper => [c.face, Color::hex(0xFFFAF0), rare, c.ink],
            None => [c.face, Color::hex(0x5F447A), rare, c.ink],
        }
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> Response {
        let Stand { id, good, form, state, .. } = self;
        let seen = ui.peek(id);
        let [face, hover, low, ink] = self.cloth();
        let up = self.press && (seen.hovered || seen.focus_visible);
        let focus = bits::ring(&seen);
        let down = self.press && seen.pressed;
        let sink = ui.animate(id.child("sink"), if down { LIP } else { 0.0 }, Motion::curve(90.0, Curve::OUT));
        let spring = Motion::curve(160.0, Curve::Bezier(0.3, 1.5, 0.5, 1.0));
        let grow = ui.animate_move(id.child("grow"), if up { 1.0 } else { 0.0 }, spring);
        let squash = ui.animate_move(id.child("squash"), if down { 1.0 } else { 0.0 }, spring);
        let seen_by = if state == State::In || (self.paper && form.wide.is_some()) { 0.48 } else { 1.0 };
        let dim = ui.animate(id.child("dim"), seen_by, Motion::linear(160.0));

        // Came in just now: it drops, and its slab glows three times.
        let fresh = since(ui, id.child("fresh"), state == State::Fresh);
        let calm = ui.reduced_motion();
        let (mut drop, mut ring) = (1.0, 0.0);
        if let Some(t) = fresh.filter(|t| *t < 2.7 && !calm) {
            ui.keep_animating();
            drop = Curve::Bezier(0.3, 1.5, 0.5, 1.0).at((t / 0.38).min(1.0));
            ring = 1.0 - Curve::OUT.at((t / 0.9).fract());
        }
        let lost = since(ui, id.child("lost"), self.was.is_some());
        let sway = lost.map_or(0.0, |t| shake(ui, t, 420.0));

        let mut el = col().id(id).rigid().justify(Justify::End).min_width(0.0).max_width(form.most);
        el = match form.wide {
            Some(w) => el.width(w),
            None => el.grow(1.0),
        };
        if self.press {
            el = el.clickable().quiet_focus();
            if ui.reaches(id) {
                kit::place::control(id);
            }
        }
        if self.pull {
            el = el.draggable();
        }
        el.show(ui, |ui| {
            let over = (1.0 + 0.08 * grow, 1.0 + 0.08 * grow - 0.22 * squash);
            let lift = -3.0 * grow * (1.0 - squash) + LIP * squash - 40.0 * (1.0 - drop);
            let box_ = block().height(form.pic);
            ui.canvas(box_, |p, size| {
                if let Some(q) = good.glow {
                    let high = 1.28 * size.y;
                    let r = rect(-0.02 * size.x, size.y + 10.0 - high, 1.04 * size.x, high);
                    light(p, r, &[(0.0, q), (0.45, q.alpha(0.55)), (1.0, q.alpha(0.0))]);
                }
            });
            let big = 1.0 + 0.2 * (1.0 - drop);
            let pic = block().inset(0.0, 0.0, 0.0, Len::Auto).height(form.pic).pivot(0.5, 1.0);
            let pic = pic.offset(0.0, lift).scale_xy(over.0 * big, over.1 * big).opacity(dim * drop.clamp(0.0, 1.0));
            if state == State::Gone {
                // Only its shadow is left.
                ui.canvas(pic, |p, size| p.faded(0.32, |p| picture(p, good, size, 1.0)));
            } else {
                art(ui, pic, good, self.you);
            }
            let plate = row().min_height(form.face).align(Align::Center).offset(sway, 0.0);
            let plate = if form.flat && !form.over { plate.margin_top(6.0) } else { plate };
            plate.show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    let r = size.to_rect();
                    if form.over {
                        return p.shape(rect(0.0, 0.0, r.w, 4.0), Corners::round(2.0), low, None);
                    }
                    if form.flat {
                        let red = self.was.is_some();
                        if red {
                            p.shape(r, kit::ROUND, RED, None);
                        }
                        let foot = if red { RED } else { low };
                        return p.fill(rect(0.0, r.h - 5.0, r.w, 5.0), foot);
                    }
                    let under = Shadow { offset: vec2(0.0, 10.0), blur: 16.0, spread: 0.0, color: SHADE.alpha(0.3) };
                    p.shadow(r, kit::ROUND, under);
                    if state == State::Gone {
                        // What one sees through has no lip behind it.
                        let foot = rect(0.0, r.h, r.w, LIP);
                        p.shape(foot, FOOT, low, None);
                    } else {
                        p.shape(r.translate(vec2(0.0, LIP)), kit::ROUND, low, None);
                    }
                    let top = r.translate(vec2(0.0, sink));
                    let lit = self.press && seen.hovered;
                    p.shape(top, kit::ROUND, if lit { hover } else { face }, None);
                    if ring > 0.0 {
                        let edge = Border { width: 5.0, color: kit::YELLOW.alpha(ring) };
                        p.shape(top.inset(-5.0), Corners::round(10.0), Fill::None, Some(edge));
                    }
                    if focus {
                        let edge = Border { width: 4.0, color: kit::CREAM };
                        p.shape(top.inset(-7.0), Corners::round(12.0), Fill::None, Some(edge));
                    }
                });
                let center = if form.flat { Justify::Center } else { Justify::Start };
                let inner = row().expand(1.0).min_width(0.0).pad_x(form.pad).align(Align::Center).justify(center);
                let inner = match () {
                    () if form.over => inner.margin_top(11.0).align(Align::Start),
                    () if form.flat => inner.margin_bottom(7.0),
                    () => inner,
                };
                inner.gap(4.0).offset(0.0, sink).show(ui, |ui| self.words(ui, ink));
            });
            if self.count > 1 {
                let badge = row().at(3.0, form.pic - 17.0).min_width(23.0).height(21.0).pad_x(5.0).center();
                badge.round(5.0).fill(kit::CREAM).show(ui, |ui| {
                    number(self.count, words(15.0).line_height(1.0)).color(INK).show(ui);
                });
            }
            if state == State::Gone {
                ui.canvas(block().at(0.0, 0.0).size(pct(100.0), form.pic), |p, size| {
                    crossed(p, vec2(size.x / 2.0, size.y - 42.0), 56.0);
                });
            }
        })
    }

    fn words(&self, ui: &mut Ui, ink: Color) {
        let Stand { good, form, .. } = self;
        let style = words(form.text).line_height(1.02);
        let small = words(0.9 * form.text).line_height(1.1);
        if form.rows {
            return self.priced(ui, ink);
        }
        let middle = if form.flat { Align::Center } else { Align::Start };
        let names = col().min_width(0.0).align(middle);
        names.show(ui, |ui| {
            let second = !form.tight && (self.was.is_some() || good.note.is_some());
            let mut name = text(&good.name, style).color(ink).max_lines(if second { 1 } else { 2 }).min_width(0.0);
            if form.flat {
                name = name.center();
            }
            if self.state == State::Gone {
                struck(ui, &good.name, style, ink);
            } else {
                name.show(ui);
            }
            if !second {
                return;
            }
            if let Some(was) = self.was {
                struck(ui, was.note.as_deref().unwrap_or(tier_word(was.tier)), small, ink);
            } else if let (Some(note), State::Gone) = (&good.note, self.state) {
                struck(ui, note, small, ink);
            } else if let Some(note) = &good.note {
                let q = good.glow.unwrap_or(ink);
                let paper = self.paper;
                let tone = if paper { q.mix(INK, 0.58) } else { q.mix(Color::WHITE, 0.58) };
                line(note, small).color(tone).min_width(0.0).show(ui);
            }
        });
        if let Some(price) = self.price {
            spring(ui);
            coins(ui, price, words(form.text), ink, false);
        }
        self.mark(ui, ink);
    }

    /// The name alone in its row, and under it what it costs.
    fn priced(&self, ui: &mut Ui, ink: Color) {
        let Stand { good, form, .. } = self;
        col().min_width(0.0).expand(1.0).gap(3.0).align(Align::Stretch).show(ui, |ui| {
            line(&good.name, words(form.text).line_height(1.02)).color(ink).min_width(0.0).show(ui);
            row().gap(8.0).align(Align::Center).show(ui, |ui| {
                if let Some(price) = self.price {
                    coins(ui, price, words(1.06 * form.text), ink, false);
                }
                self.mark(ui, ink);
            });
        });
    }

    fn mark(&self, ui: &mut Ui, ink: Color) {
        let size = 1.1 * self.form.text;
        let sym = |ui: &mut Ui, s: Symbol| {
            spring(ui);
            let accent = if self.paper { 2 } else { 0 };
            icon(s.0[accent], size).color(ink).show(ui);
        };
        match self.mark {
            Mark::None => {}
            Mark::Check => sym(ui, symbols::CHECK),
            Mark::Heart => sym(ui, symbols::HEART),
            Mark::Car => sym(ui, symbols::CAR),
            Mark::Wish => {
                let t = swaying(ui, 1000.0);
                let hand = row().inset(Len::Auto, -23.0, -5.0, Len::Auto).size(27.0, 27.0).round(13.5).center();
                hand.fill(kit::YELLOW).scale(1.0 + 0.18 * t).rotate(8.0 * t).show(ui, |ui| {
                    icon(symbols::HEART.0[0], 17.0).color(INK).show(ui);
                });
            }
        }
    }
}

/// Round below only.
const FOOT: Corners = {
    let Corners([.., r, l]) = kit::ROUND;
    Corners([Corner::Square, Corner::Square, r, l])
};

/// Whose half it is: their head, and what it means for us. `ink`: cream, or dark on paper.
#[track_caller]
pub fn title(ui: &mut Ui, (name, looks): (&str, &Loadout), words: &str, size: f32, ink: Color, tick: bool) {
    row().gap(0.24 * size).align(Align::Center).rigid().show(ui, |ui| {
        head(ui, name, looks, 34.0, 36.0);
        big(ui, words, size, ink);
        if tick {
            let yes = if ink == INK { YES_ON_PAPER } else { YES };
            icon(symbols::CHECK.0[0], 0.9 * size).color(yes).show(ui);
        }
    });
}

/// So much of a box's height a head without a hat takes up, as the ready pictures show it.
const BARE: f32 = 0.58;

/// Somebody's head, standing on the floor of its box. Shoulders may stand out at its sides.
#[track_caller]
pub fn head(ui: &mut Ui, name: &str, looks: &Loadout, wide: f32, high: f32) {
    let file = robot("head", name, looks);
    ui.canvas(block().size(wide, high).rigid(), |p, size| {
        let id = p.res.images.get(&file);
        if p.res.images.state(id) != ImageState::Ready {
            return;
        }
        let (w, h) = p.res.images.size(id);
        let high = BARE * size.y;
        let wide = high * w as f32 / h.max(1) as f32;
        p.image(id, rect((size.x - wide) / 2.0, size.y - high, wide, high), Corners::SQUARE, 1.0);
    });
}
