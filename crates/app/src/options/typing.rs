//! A keyboard for a controller: names, a friend, a room code, a line in the chat. The field keeps the focus
//! and gets every letter at once, as if it was typed there; the frame on the keys is our own.
//! `src/pad/Typing.tsx` of the web game.

use std::cell::Cell;
use std::ops::RangeInclusive;

use aim_ui::input::KeyPress;
use aim_ui::prelude::*;
use ig_pads::glyphs::{self, Sign, Way as Lit};
use ig_pads::place::{self, Here};
use ig_pads::{Button, Move, Way, signs};

use super::rows::{cloths, knob};
use crate::kit::{self, words};

const CAPS: Icon = Icon::new(
    "keyboard-caps",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path d="M13 2l11 11h-6v5H8v-5H2zM8 20.500h10V24H8z"/></svg>"##,
);
const ERASE: Icon = Icon::new(
    "keyboard-erase",
    r##"<svg viewBox="0 0 26 26" fill="currentColor"><path fill-rule="evenodd" d="M9 4h15v18H9L1 13zM12 8.800l-2 2 2.300 2.200L10 15.200l2 2 2.300-2.200 2.200 2.200 2-2-2.200-2.200 2.200-2.200-2-2-2.200 2.200z"/></svg>"##,
);

const KEY: f32 = 66.0;
const HIGH: f32 = 50.0;
const GAP: f32 = 9.0;
/// From one row to the next.
const DOWN: f32 = 62.0;
const WIDE: f32 = 103.5;
const DONE: f32 = 150.0;
/// The letters, and the numbers alone.
const ALL: [f32; 2] = [741.0, 320.0];

thread_local! {
    /// The field with the focus: it is for a number, and what stands in it while it is empty.
    static FIELD: Cell<(Option<Id>, bool, &'static str)> = const { Cell::new((None, false, "")) };
}

/// What stands in a field while it is empty. Said where the field is drawn.
pub fn empty(ui: &Ui, id: Id, words: &'static str) {
    if ui.focused() == Some(id) {
        FIELD.set((Some(id), false, words));
    }
}

/// The kit's field for a number, which gets the keyboard for one.
pub fn number(
    ui: &mut Ui,
    id: Id,
    size: (f32, f32, bool),
    value: &mut f64,
    range: &RangeInclusive<f64>,
    show: &str,
) -> bool {
    if ui.focused() == Some(id) {
        FIELD.set((Some(id), true, ""));
    }
    kit::typed(ui, id, size, value, range, show)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Key {
    Letter(char),
    Capitals,
    Erase,
    Space,
    Done,
}

#[derive(Debug)]
struct Open {
    field: Id,
    numbers: bool,
    empty: &'static str,
    keys: Vec<(Key, Rect)>,
    at: usize,
    big: bool,
    since: Option<f64>,
}

/// The one keyboard there is. Closed most of the time.
#[derive(Debug, Default)]
pub struct Keyboard(Option<Open>);

fn letters(from: &str) -> Vec<(Key, f32)> {
    from.chars().map(|c| (Key::Letter(c), KEY)).collect()
}

fn keys(numbers: bool) -> Vec<(Key, Rect)> {
    let rows = if numbers {
        let last = vec![(Key::Erase, ALL[1] - DONE - GAP), (Key::Done, DONE)];
        vec![letters("123"), letters("456"), letters("789"), letters(".0-"), last]
    } else {
        let mut low = vec![(Key::Capitals, WIDE)];
        low.extend(letters("zxcvbnm"));
        low.push((Key::Erase, WIDE));
        let mut last = letters(",.!?");
        last.extend([(Key::Space, ALL[0] - 4.0 * KEY - DONE - 5.0 * GAP), (Key::Done, DONE)]);
        vec![letters("1234567890"), letters("qwertyuiop"), letters("asdfghjkl_"), low, last]
    };
    let mut all = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        let mut x = 0.0;
        for (key, wide) in row {
            all.push((key, rect(x, i as f32 * DOWN, wide, HIGH)));
            x += wide + GAP;
        }
    }
    all
}

/// The next key that way: in the same row, or the one of the next row that lies nearest under this one.
fn beside(keys: &[(Key, Rect)], at: usize, way: Way) -> usize {
    let here = keys[at].1;
    let far = |r: &Rect| (r.center().x - here.center().x).abs();
    let there = match way {
        Way::Left | Way::Right => {
            let next = if way == Way::Left { at.checked_sub(1) } else { Some(at + 1) };
            next.filter(|i| keys.get(*i).is_some_and(|k| k.1.y == here.y))
        }
        Way::Up | Way::Down => {
            let y = here.y + if way == Way::Up { -DOWN } else { DOWN };
            let row = keys.iter().enumerate().filter(|(_, k)| (k.1.y - y).abs() < 1.0);
            row.min_by(|a, b| far(&a.1.1).total_cmp(&far(&b.1.1))).map(|(i, _)| i)
        }
    };
    there.unwrap_or(at)
}

impl Keyboard {
    pub fn is_open(&self) -> bool {
        self.0.is_some()
    }

    /// The field it writes into.
    pub fn field(&self) -> Option<Id> {
        self.0.as_ref().map(|o| o.field)
    }

    /// What a controller said, before the page gets it. A press on a field opens the keyboard. True: it was
    /// for the keyboard.
    pub fn take(&mut self, ui: &mut Ui, said: Move) -> bool {
        // The page has gone on without us.
        if self.0.as_ref().is_some_and(|o| ui.focused() != Some(o.field)) {
            self.0 = None;
        }
        let Some(open) = &mut self.0 else {
            let field = ui.focused().filter(|_| said == Move::Yes && ui.typing());
            if let Some(field) = field {
                let (numbers, empty) = match FIELD.get() {
                    (Some(id), numbers, words) if id == field => (numbers, words),
                    _ => (false, ""),
                };
                self.lay(ui, field, numbers, empty);
            }
            return field.is_some();
        };
        match said {
            Move::Go { way, .. } => {
                let next = beside(&open.keys, open.at, way);
                if next != open.at {
                    open.at = next;
                    ui.cue(Cue::Move);
                }
            }
            Move::Yes => self.press(ui, self.0.as_ref().map(|o| o.keys[o.at].0)),
            Move::Erase => self.press(ui, Some(Key::Erase)),
            Move::Space => self.press(ui, Some(Key::Space)),
            Move::Menu => self.press(ui, Some(Key::Done)),
            Move::No => {
                self.0 = None;
                ui.cue(Cue::Back);
            }
            _ => {}
        }
        ui.again();
        true
    }

    /// Over a field that has the focus, as the chat's has as soon as it is there.
    /// `empty`: what stands in it while it is empty.
    pub fn open(&mut self, ui: &mut Ui, field: Id, empty: &'static str) {
        self.lay(ui, field, false, empty);
    }

    fn lay(&mut self, ui: &mut Ui, field: Id, numbers: bool, empty: &'static str) {
        let keys = keys(numbers);
        let first = Key::Letter(if numbers { '5' } else { 'g' });
        let at = keys.iter().position(|k| k.0 == first).unwrap_or(0);
        self.0 = Some(Open { field, numbers, empty, keys, at, big: false, since: None });
        // A number is typed anew, and everything else goes on where it ends.
        if !numbers {
            ui.event(Event::Key(KeyPress::named(NamedKey::End)));
        }
    }

    fn press(&mut self, ui: &mut Ui, key: Option<Key>) {
        let (Some(open), Some(key)) = (&mut self.0, key) else { return };
        match key {
            Key::Letter(c) => {
                let c = if open.big { c.to_ascii_uppercase() } else { c };
                ui.event(Event::Text(c.into()));
            }
            Key::Space if open.numbers => {}
            Key::Space => ui.event(Event::Text(" ".into())),
            Key::Erase => ui.event(Event::Key(KeyPress::named(NamedKey::Backspace))),
            Key::Capitals => {
                open.big = !open.big;
                ui.cue(Cue::Select);
            }
            // What Enter does there.
            Key::Done => {
                self.0 = None;
                ui.event(Event::Pad(aim_ui::input::Pad::Accept));
            }
        }
    }

    /// At the bottom, over whatever is there; after everything else. `text`: what is in the field by now. It
    /// goes when the mouse or a key takes over.
    pub fn view(&mut self, ui: &mut Ui, text: &str) {
        if !signs::now().on {
            self.0 = None;
        }
        let Some(open) = &mut self.0 else { return };
        let now = ui.now();
        let since = (now - *open.since.get_or_insert(now)) as f32;
        let up = if ui.reduced_motion() { 1.0 } else { Curve::OUT.at((since / 0.15).min(1.0)) };
        if up < 1.0 {
            ui.keep_animating();
        }
        let open = &*open;
        let wide = ALL[usize::from(open.numbers)];
        ui.float("controller types", Level::Toast, Place::Window, false, |ui| {
            ui.canvas(block().cover().inert(), |p, size| {
                let ink = cloths().ink;
                let stops = [(0.0, ink.alpha(0.12)), (0.42, ink.alpha(0.5)), (1.0, ink.alpha(0.92))];
                p.gradient(size.to_rect(), Corners::SQUARE, 180.0, &stops);
            });
            let all = col().cover().justify(Justify::End).align(Align::Center).pads(0.0, 0.0, 0.0, 36.0);
            all.offset(0.0, 26.0 * (1.0 - up)).inert().show(ui, |ui| {
                written(ui, text, open.empty, now);
                let high = open.keys.last().map_or(0.0, |k| k.1.bottom());
                let id = Id::global("keyboard");
                ui.canvas(block().id(id).size(wide, high).margin_top(20.0), |p, _| board(p, open));
                let key = open.keys[open.at].1;
                let one = ui.rect_of(id).map(|r| (open.at, key.translate(vec2(r.x, r.y))));
                place::here(Here { one, ..Here::default() });
            });
        });
    }
}

/// What is in the field so far, large, with a caret that comes and goes every half second.
fn written(ui: &mut Ui, text: &str, empty: &str, now: f64) {
    let el = row().min_width(320.0).max_width(740.0).height(58.0).pad_x(18.0).round(5.0).clip();
    let ink = cloths().ink;
    el.fill(cloths().cream).align(Align::Center).justify(Justify::End).show(ui, |ui| {
        line(text, words(32.0)).color(ink).rigid().show(ui);
        let there = now.fract() < 0.5;
        ui.wake_at((now * 2.0).floor() / 2.0 + 0.5);
        let bar = if there { Color::hex(0xC67C00) } else { Color::TRANSPARENT };
        block().size(3.0, 32.0).rigid().margin_left(1.0).fill(bar).leaf(ui);
        if text.is_empty() {
            line(empty, words(32.0)).color(ink.fade(0.45)).rigid().show(ui);
        }
        spring(ui);
    });
}

fn board(p: &mut Painter, open: &Open) {
    let whose = (signs::now().family, signs::now().model);
    let c = cloths();
    for (key, r) in &open.keys {
        let (cloth, ink) = match key {
            Key::Done => ([kit::YELLOW, Color::hex(0xFFD95C), Color::hex(0xC67C00)], c.ink),
            Key::Capitals if open.big => (c.paper, c.ink),
            _ => (c.plum, c.cream),
        };
        knob(p, *r, cloth, false);
        let mut small = [0; 4];
        let (said, style) = match key {
            Key::Letter(l) => {
                let l = if open.big { l.to_ascii_uppercase() } else { *l };
                (&*l.encode_utf8(&mut small), words(27.0))
            }
            Key::Space => ("Space", kit::LABEL),
            Key::Done => ("Done", kit::LABEL),
            Key::Capitals | Key::Erase => ("", kit::LABEL),
        };
        // The button that does it from anywhere, before the word, and after "Done".
        let sign = match key {
            Key::Erase => Some(Button::X),
            Key::Space if !open.numbers => Some(Button::Y),
            Key::Done => Some(Button::Menu),
            _ => None,
        };
        let mark = match key {
            Key::Capitals => Some(CAPS),
            Key::Erase => Some(ERASE),
            _ => None,
        };
        let size = if matches!(key, Key::Erase) { 27.0 } else { style.size };
        let (text, glyph) = (p.number_width(said, style), size * 1.25);
        let all = text + mark.map_or(0.0, |_| 27.0) + sign.map_or(0.0, |_| glyph + 8.0);
        let mut x = r.center().x - all / 2.0;
        let mid = r.center().y;
        let glyph_at = |p: &mut Painter, x: f32| {
            if let Some(button) = sign {
                let at = rect(x, mid - glyph / 2.0, glyph, glyph);
                glyphs::paint(p, Sign::Button(button), whose, at, Lit::default());
            }
        };
        if *key != Key::Done && sign.is_some() {
            glyph_at(p, x);
            x += glyph + 8.0;
        }
        if let Some(mark) = mark {
            p.icon(mark, rect(x, mid - 13.5, 27.0, 27.0), ink);
        }
        p.text(said, style, vec2(x, mid - style.size * style.line_height / 2.0), ink);
        if *key == Key::Done {
            glyph_at(p, x + text + 8.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_is_reached_and_none_leads_out() {
        for numbers in [false, true] {
            let keys = keys(numbers);
            let wide = keys.iter().map(|k| k.1.right()).fold(0.0, f32::max);
            assert!((wide - ALL[usize::from(numbers)]).abs() < 0.01, "{wide}");
            let mut seen = vec![false; keys.len()];
            let mut left = vec![0];
            while let Some(at) = left.pop() {
                if !std::mem::replace(&mut seen[at], true) {
                    left.extend([Way::Up, Way::Down, Way::Left, Way::Right].map(|way| beside(&keys, at, way)));
                }
            }
            let lost: Vec<_> = keys.iter().zip(&seen).filter(|(_, s)| !**s).collect();
            assert!(lost.is_empty(), "{lost:?}");
        }
    }

    #[test]
    fn what_is_typed_comes_into_the_field() {
        let mut ui = Ui::new(aim_ui::Options { system_fonts: false });
        ui.set_window(1440, 810, 1.0);
        let (id, mut text, mut sent) = (Id::global("name"), String::from("Mo"), 0);
        let mut keyboard = Keyboard::default();
        let right = Move::Go { way: Way::Right, cross: true, held: false };
        let down = Move::Go { way: Way::Down, cross: true, held: false };
        // It opens on G. To the right is H, then a space that is taken back, and V lies under H.
        let all = [Move::Yes, Move::Yes, right, Move::Yes, Move::Space, Move::Erase, down, Move::Yes, Move::Menu];
        for i in 0..all.len() * 3 + 3 {
            ui.frame(i as f64 * 0.02, |ui| {
                sent += u32::from(field(&mut text).id(id).show(ui).submitted);
            });
            if i == 0 {
                ui.focus(id);
            } else if i % 3 == 0 && i / 3 <= all.len() {
                assert!(keyboard.take(&mut ui, all[i / 3 - 1]), "{i}");
            }
        }
        assert_eq!((text.as_str(), sent, keyboard.is_open()), ("Moghv", 1, false));
        assert!(!keyboard.take(&mut ui, right), "what goes past it is the page's");
    }
}
