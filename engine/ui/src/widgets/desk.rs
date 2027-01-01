//! The settings desk: one row per setting, forty of them on a screen. The controls here are the
//! small ones, for a name and a control in a third of the window.

use super::basic::icon;
use super::button::icon_button;
use super::choice::{step_by_keys, toggle_at};
use super::colorpick::color_picker;
use super::field::field;
use super::float::popover;
use super::menu::{all_options, all_pictures};
use super::slider::{dragged, rail};
use super::text::{line, number, text};
use crate::color::Color;
use crate::draw::Icon;
use crate::geom::{rect, vec2};
use crate::icons;
use crate::input::{Cue, Cursor, NamedKey};
use crate::motion::Transition;
use crate::text::Lang;
use crate::theme;
use crate::ui::id::Id;
use crate::ui::layout::{Align, Justify, Layoutable};
use crate::ui::node::{El, Widget, block, col, row};
use crate::ui::respond::Response;
use crate::ui::{Level, Place, Side, Ui};
use std::ops::RangeInclusive;
use std::panic::Location;

/// How tall the small controls are.
pub const SMALL_H: f32 = 28.0;

/// What stands beside a name, about where its value holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// Set for exactly the place that is looked at.
    Here,
    /// Some closer place has a value of its own.
    Closer,
}

/// `desk_row("DPI").tip("Counts per inch.").show(ui, |ui| { dial(&mut dpi, 50.0..=64_000.0).bare().show(ui); })`
pub struct DeskRow<'a> {
    el: El,
    name: &'a str,
    tip: &'a str,
    wrong: bool,
    mark: Mark,
    origin: &'a str,
    back: bool,
    disabled: bool,
    action: bool,
}

pub struct DeskResponse {
    pub row: Response,
    /// The value should go back to what holds further away.
    pub back: bool,
}

/// A name on the left, a small control on the right. The row has the focus and its control gets
/// the keys. `I` opens the note, Backspace gives the value back.
pub fn desk_row(name: &str) -> DeskRow<'_> {
    let el = row()
        .height(theme::row_desk_h())
        .rigid()
        .pad_x(10.0)
        .gap(14.0)
        .justify(Justify::Between);
    DeskRow {
        el,
        name,
        tip: "",
        wrong: false,
        mark: Mark::None,
        origin: "",
        back: false,
        disabled: false,
        action: false,
    }
}

impl Widget for DeskRow<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

/// The note of a row was asked for with its key.
#[derive(Default)]
struct Noted(bool);

impl<'a> DeskRow<'a> {
    /// What the name does not say, behind a small "i".
    pub fn tip(mut self, words: &'a str) -> Self {
        self.tip = words;
        self
    }
    /// Something is wrong with it: the "i" turns hot and says what.
    pub fn wrong(mut self, words: &'a str) -> Self {
        if !words.is_empty() {
            (self.tip, self.wrong) = (words, true);
        }
        self
    }
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }
    /// Where the value comes from, when it was not set here.
    pub fn origin(mut self, words: &'a str) -> Self {
        self.origin = words;
        self
    }
    /// The value can go back: with a button, and with a key while the row has the focus.
    pub fn back(mut self, yes: bool) -> Self {
        self.back = yes;
        self
    }
    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }
    /// A line over it, between it and the row before.
    pub fn seam(mut self) -> Self {
        self.el = self.el.edge_top(theme::line(), theme::seam());
        self
    }
    /// The whole row is the button.
    pub fn action(mut self) -> Self {
        self.action = true;
        self
    }

    #[track_caller]
    pub fn show(self, ui: &mut Ui, control: impl FnOnce(&mut Ui)) -> DeskResponse {
        let id = self.el.resolve_id(ui, Location::caller());
        let on = ui.peek(id).focused && !self.disabled;
        let DeskRow {
            name,
            tip,
            wrong,
            mark,
            origin,
            back,
            disabled,
            action,
            el,
        } = self;
        let mut el = el.id(id).inner_ring();
        if !disabled {
            let rest = if on {
                theme::row_hover()
            } else {
                theme::row_hover().alpha(0.0)
            };
            el = el.fill(rest).hover_fill(theme::row_hover());
            el = if action {
                el.press_fill(theme::row_pressed()).clickable()
            } else {
                el.focusable()
            };
        }
        let mut given_back = false;
        let r = el.show(ui, |ui| {
            row().gap(8.0).show(ui, |ui| {
                let here = mark == Mark::Here;
                if here {
                    block()
                        .size(7.0, 7.0)
                        .rigid()
                        .fill(theme::signal())
                        .leaf(ui);
                }
                let size = if ui.lang() == Lang::Ja { 14.5 } else { 15.5 };
                let (style, ink) = match () {
                    () if disabled => (theme::BODY, theme::fg_off()),
                    () if here => (theme::BODY_BOLD, theme::signal()),
                    () => (theme::BODY, theme::fg()),
                };
                line(name, style.size(size)).color(ink).show(ui);
                if !tip.is_empty() {
                    note(ui, id.child("note"), tip, wrong, on);
                }
                if mark == Mark::Closer {
                    block()
                        .size(7.0, 7.0)
                        .rigid()
                        .border(1.5, theme::fg_faint())
                        .leaf(ui);
                }
            });
            let mut side = row().gap(10.0).yields();
            if disabled {
                side = side.opacity(0.4).inert();
            }
            side.show(ui, |ui| {
                if !origin.is_empty() {
                    line(origin, theme::LABEL.size(12.5))
                        .color(theme::fg_faint())
                        .show(ui);
                }
                // On this side of the control: it comes with the first touch of a slider, which
                // must stay under the pointer.
                if back {
                    let b = icon_button(icons::RESTART, "").key("back").size(26.0, 26.0);
                    given_back = b
                        .with(|e| e.fill(theme::row_hover()).no_focus())
                        .show(ui)
                        .clicked;
                }
                ui.with_keys_of(id, on, control);
            });
        });
        if on && back {
            given_back |= ui.take_key(|k| k.is(NamedKey::Backspace) || k.is(NamedKey::Delete));
        }
        if given_back {
            ui.cue(Cue::Off);
            ui.again = true;
        }
        DeskResponse {
            row: r,
            back: given_back,
        }
    }
}

/// The square "i" by itself, for what a whole page needs to have explained once.
pub fn info(ui: &mut Ui, id: Id, words: &str) {
    note(ui, id, words, false, false);
}

/// The square "i" and its plate, open under the pointer or once `I` was pressed on the row.
fn note(ui: &mut Ui, id: Id, words: &str, wrong: bool, on: bool) {
    if on && ui.shortcut("i") {
        let noted = &mut ui.memory::<Noted>(id).0;
        *noted = !*noted;
    } else if !on {
        ui.memory::<Noted>(id).0 = false;
    }
    let open = ui.peek(id).hovered || ui.memory::<Noted>(id).0;
    let (ink, edge) = if wrong {
        (theme::hot(), theme::hot())
    } else {
        (theme::fg_faint(), theme::fg_off())
    };
    let mut el = row().id(id).size(15.0, 15.0).center().rigid().hoverable();
    el = if open {
        el.fill(theme::signal())
    } else {
        el.border(theme::line(), edge)
    };
    el.show(ui, |ui| {
        let ink = if open { theme::on_signal() } else { ink };
        text("i", theme::LABEL_BOLD.size(11.0).line_height(1.0))
            .color(ink)
            .show(ui);
    });
    if !open {
        return;
    }
    let place = Place::Beside {
        anchor: id,
        side: Side::Below,
        align: 0.0,
        gap: 9.0,
    };
    ui.float((id, "plate"), Level::Tooltip, place, false, |ui| {
        let t = Transition::fade(80.0);
        let el = block()
            .max_width(330.0)
            .pads(14.0, 12.0, 14.0, 12.0)
            .fill(theme::plate_solid());
        el.border(theme::line(), theme::seam_strong())
            .enter(t)
            .exit(t)
            .show(ui, |ui| {
                text(words, theme::LABEL.line_height(1.45)).show(ui);
            });
    });
}

/// A box that has the focus for the one control in it, as a row has. Where there is no name.
#[track_caller]
pub fn held(ui: &mut Ui, el: El, control: impl FnOnce(&mut Ui)) -> Response {
    let id = el.resolve_id(ui, Location::caller());
    let on = ui.peek(id).focused;
    let rest = if on {
        theme::row_hover()
    } else {
        theme::row_hover().alpha(0.0)
    };
    let el = el
        .id(id)
        .focusable()
        .inner_ring()
        .fill(rest)
        .hover_fill(theme::row_hover());
    el.show(ui, |ui| ui.with_keys_of(id, on, control))
}

/// A number with a short track: `dial(&mut cm, 1.0..=500.0).step(0.1).log().boxed().show(ui)`.
pub struct Dial<'a> {
    el: El,
    value: &'a mut f64,
    range: RangeInclusive<f64>,
    step: f64,
    unit: &'a str,
    log: bool,
    boxed: bool,
    signed: bool,
    wide: f32,
    digits: f32,
    named: Option<(f64, &'a str)>,
}

pub fn dial(value: &mut f64, range: RangeInclusive<f64>) -> Dial<'_> {
    let el = row().gap(10.0).height(SMALL_H).yields();
    Dial {
        el,
        value,
        range,
        step: 1.0,
        unit: "",
        log: false,
        boxed: false,
        signed: false,
        wide: 132.0,
        digits: 46.0,
        named: None,
    }
}

impl Widget for Dial<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

/// The text while the player types a value, and whether it still is the old value.
#[derive(Default)]
struct Typing(Option<String>);

impl<'a> Dial<'a> {
    pub fn step(mut self, s: f64) -> Self {
        self.step = s;
        self
    }
    /// Comes right after the number: `" px"`, `"%"`.
    pub fn unit(mut self, u: &'a str) -> Self {
        self.unit = u;
        self
    }
    /// The track gives small values as much room as large ones.
    pub fn log(mut self) -> Self {
        self.log = true;
        self
    }
    /// The number stands in a box.
    pub fn boxed(mut self) -> Self {
        self.boxed = true;
        self
    }
    /// A plus before what is above 0.
    pub fn signed(mut self) -> Self {
        self.signed = true;
        self
    }
    /// How wide the track may get. 0 for none.
    pub fn wide(mut self, w: f32) -> Self {
        self.wide = w;
        self
    }
    /// The least room of the number, 46 unless said otherwise.
    pub fn digits(mut self, w: f32) -> Self {
        self.digits = w;
        self
    }
    /// At this value it has a word in place of the number.
    pub fn named(mut self, at: f64, word: &'a str) -> Self {
        self.named = Some((at, word));
        self
    }
    /// Only the number, in its box.
    pub fn bare(self) -> Self {
        self.wide(0.0).boxed()
    }

    /// Returns true when the value changed.
    #[track_caller]
    pub fn show(mut self, ui: &mut Ui) -> bool {
        let before = *self.value;
        let el = std::mem::replace(&mut self.el, row());
        let id = el.resolve_id(ui, Location::caller());
        let cell = id.child("value");
        el.id(id).show(ui, |ui| {
            if self.wide > 0.0 {
                self.track(ui, id.child("track"));
            }
            if ui.focus == Some(cell) {
                self.field(ui, cell)
            } else {
                self.number(ui, cell)
            }
        });
        if ui.has_keys(cell) && ui.focus != Some(cell) {
            *self.value = nudged(ui, *self.value, self.step, &self.range);
        }
        let changed = *self.value != before;
        ui.again |= changed;
        changed
    }

    fn share(&self, v: f64) -> f64 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let v = v.clamp(lo, hi);
        if self.log {
            (v / lo).ln() / (hi / lo).ln()
        } else {
            (v - lo) / (hi - lo).max(1e-9)
        }
    }

    fn track(&mut self, ui: &mut Ui, id: Id) {
        if let Some(share) = dragged(ui, id) {
            let (lo, hi) = (*self.range.start(), *self.range.end());
            let share = f64::from(share);
            let v = if self.log {
                lo * (hi / lo).powf(share)
            } else {
                lo + share * (hi - lo)
            };
            *self.value = on_step(v, self.step, &self.range);
        }
        let el = block().id(id).width(self.wide).min_width(40.0).yields();
        rail(ui, el, id, self.share(*self.value) as f32, true);
    }

    fn shell(&self, el: El) -> El {
        let el = el.height(SMALL_H).rigid();
        if self.boxed {
            el.min_width(64.0).pad_x(9.0)
        } else {
            el.min_width(self.digits)
        }
    }

    /// At rest. A press, Enter or a digit on the row makes it a field.
    fn number(&mut self, ui: &mut Ui, id: Id) {
        let mut el = self
            .shell(row().id(id).justify(Justify::End))
            .clickable_only()
            .cursor(Cursor::Text);
        if self.boxed {
            let edge = theme::seam_strong();
            el = el
                .fill(theme::field())
                .hover_fill(theme::field_focus())
                .edge_bottom(theme::line(), edge);
        }
        let plus = if self.signed && *self.value > 0.0 {
            "+"
        } else {
            ""
        };
        let words = match self.named {
            Some((at, word)) if at == *self.value => word.to_owned(),
            _ => format!("{plus}{}{}", shown(*self.value, self.step), self.unit),
        };
        let r = el.show(ui, |ui| number(words, small_number()).show(ui));
        let digit = typed_digit(ui);
        if r.clicked || digit.is_some() || ui.takes_enter() {
            ui.memory::<Typing>(id).0 = digit;
            ui.set_focus_quietly(Some(id));
            ui.again = true;
        }
    }

    fn field(&mut self, ui: &mut Ui, id: Id) {
        let typing = ui.memory::<Typing>(id).0.take();
        // What a digit began goes on; what was there is replaced.
        let began = typing.is_some();
        let mut words = typing.unwrap_or_else(|| shown(*self.value, self.step));
        let mut f = field(&mut words)
            .id(id)
            .style(small_number())
            .max_chars(8)
            .plain()
            .right();
        f = f.accept(|c| {
            c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '０'..='９' | '．' | '，')
        });
        if !began {
            f = f.whole();
        }
        let shell = self.shell(row());
        let wide = if self.boxed { 9.0 } else { 6.0 };
        let r = f.with(|mut e| {
            e.style.merge_size(&shell.style);
            e.width(ui.peek(id).rect.w.max(46.0)).pad_x(wide)
        });
        let r = r.show(ui);
        if let Some(v) = read(&words).filter(|_| r.changed || r.submitted || began) {
            *self.value = v.clamp(*self.range.start(), *self.range.end());
        }
        if r.submitted {
            ui.release_focus();
            ui.cue(Cue::Saved);
        } else {
            ui.memory::<Typing>(id).0 = Some(words);
        }
    }
}

fn small_number() -> crate::text::TextStyle {
    theme::CELL.size(13.5).weight(600.0)
}

/// A digit typed on the row, before any field has the keyboard.
fn typed_digit(ui: &mut Ui) -> Option<String> {
    if !ui.keys_go_to_control() {
        return None;
    }
    let digit = |t: &String| t.chars().all(|c| c.is_ascii_digit() || c == '.');
    ui.moment.text.take_if(|t| !t.is_empty() && digit(t))
}

/// As typed: with a comma, or in the wide digits of a Japanese keyboard.
fn read(words: &str) -> Option<f64> {
    let plain = words.trim().chars().map(|c| match c {
        ',' | '，' | '．' => '.',
        '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
        c => c,
    });
    plain
        .collect::<String>()
        .parse()
        .ok()
        .filter(|v: &f64| v.is_finite())
}

/// With the digits of its step, or more where the player typed more.
fn shown(v: f64, step: f64) -> String {
    let fits =
        |places: i32| (v * 10f64.powi(places) - (v * 10f64.powi(places)).round()).abs() < 1e-6;
    let usual = (0..4)
        .find(|p| (step * 10f64.powi(*p)).fract().abs() < 1e-6)
        .unwrap_or(3);
    let places = (usual..3).find(|p| fits(*p)).unwrap_or(3.max(usual));
    format!("{v:.*}", places as usize)
}

fn on_step(v: f64, step: f64, range: &RangeInclusive<f64>) -> f64 {
    let lo = *range.start();
    let v = lo + ((v - lo) / step).round() * step;
    // The sum of steps carries dust: 0.1 * 3 is not 0.3.
    ((v * 1e6).round() / 1e6).clamp(lo, *range.end())
}

/// Left and Right step, with Shift ten steps. Home and End go to the ends.
fn nudged(ui: &mut Ui, v: f64, step: f64, range: &RangeInclusive<f64>) -> f64 {
    let mut to = v;
    ui.take_key(|k| {
        let d = if k.shift() { step * 10.0 } else { step };
        to = match () {
            () if k.is(NamedKey::ArrowLeft) => on_step(v - d, step, range),
            () if k.is(NamedKey::ArrowRight) => on_step(v + d, step, range),
            () if k.is(NamedKey::Home) => *range.start(),
            () if k.is(NamedKey::End) => *range.end(),
            () => return false,
        };
        true
    });
    if to != v {
        ui.cue(Cue::Move);
    }
    to
}

/// A slider that stands up, for the volume of one sound. Returns true when it changed.
#[track_caller]
pub fn fader(ui: &mut Ui, el: El, value: &mut f64, range: RangeInclusive<f64>, step: f64) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let (lo, hi) = (*range.start(), *range.end());
    let state = ui.peek(id);
    let before = *value;
    if let Some(d) = state.drag {
        let up = 1.0 - (d.pos.y / state.rect.h.max(1.0)).clamp(0.0, 1.0);
        *value = on_step(lo + f64::from(up) * (hi - lo), step, &range);
    }
    if ui.has_keys(id) {
        *value = nudged(ui, *value, step, &range);
    }
    let at = ((*value - lo) / (hi - lo).max(1e-9)) as f32;
    ui.canvas(el.id(id).width(24.0).draggable().focusable(), |p, size| {
        let y = (1.0 - at) * size.y;
        p.fill(rect(11.0, 0.0, 2.0, size.y), theme::ink_400());
        p.fill(rect(11.0, y, 2.0, size.y - y), theme::signal());
        p.fill(rect(3.0, y - 3.0, 18.0, 6.0), theme::signal());
    });
    ui.again |= *value != before;
    *value != before
}

/// Draws the picture of an option, by its place.
type Drawing<'a> = &'a mut dyn FnMut(&mut Ui, usize);

/// One of a few between two chevrons; Enter or a press on the name opens all of them.
pub struct Chooser<'a, T> {
    el: El,
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    dim: bool,
    lead: Option<Icon>,
    /// The name is never narrower.
    name: f32,
    pictures: Option<Drawing<'a>>,
}

/// `chooser(&mut game, &games).show(ui)`
pub fn chooser<'a, T>(value: &'a mut T, options: &'a [(T, &'a str)]) -> Chooser<'a, T> {
    let el = row()
        .gap(8.0)
        .height(SMALL_H)
        .pad_x(5.0)
        .fill(theme::row())
        .yields();
    Chooser {
        el,
        value,
        options,
        dim: false,
        lead: None,
        name: 64.0,
        pictures: None,
    }
}

impl<T> Widget for Chooser<'_, T> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<'a, T: PartialEq + Copy> Chooser<'a, T> {
    /// The value is what something else says, not a choice.
    pub fn dim(mut self, yes: bool) -> Self {
        self.dim = yes;
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.lead = Some(i);
        self
    }
    /// All of them are shown as pictures: `draw` fills the box it is called in with the one of the
    /// choice at that place.
    pub fn pictures(mut self, draw: &'a mut dyn FnMut(&mut Ui, usize)) -> Self {
        self.pictures = Some(draw);
        self
    }
    /// `wide` in all, however little that is.
    pub fn narrow(mut self, wide: f32) -> Self {
        self.el = self.el.width(wide).gap(2.0).pad_x(2.0);
        self.name = wide - 36.0;
        self
    }
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> bool {
        self.show_with(ui, |_| {})
    }
    /// With something drawn before the name, such as a small picture of it.
    #[track_caller]
    pub fn show_with(self, ui: &mut Ui, lead: impl FnOnce(&mut Ui)) -> bool {
        let Chooser {
            el,
            value,
            options,
            dim,
            lead: before,
            name: least,
            pictures,
        } = self;
        let id = el.resolve_id(ui, Location::caller());
        let at = options.iter().position(|o| o.0 == *value);
        let mut to = at.map(|i| step_by_keys(ui, id, i, options.len()));
        let mut open = ui.takes_enter_at(id);
        el.id(id).focusable().show(ui, |ui| {
            let side = |ui: &mut Ui, i: Icon, key: &str, there: bool| {
                let el = row().key(key).size(14.0, SMALL_H).center().rigid();
                let el = if there { el.clickable_only() } else { el };
                let ink = if there {
                    theme::fg_faint()
                } else {
                    theme::fg_off().fade(0.5)
                };
                el.show(ui, |ui| _ = icon(i, 13.0).color(ink).show(ui))
                    .clicked
            };
            let i = at.unwrap_or(0);
            if side(ui, icons::LEFT, "less", at.is_some() && i > 0) {
                to = Some(i - 1);
            }
            let name = row()
                .key("name")
                .gap(7.0)
                .height(SMALL_H)
                .min_width(least)
                .max_width(200.0)
                .center();
            let pressed = name.clickable_only().show(ui, |ui| {
                lead(ui);
                if let Some(i) = before {
                    icon(i, 12.0).color(theme::fg_dim()).show(ui);
                }
                let word = at.map_or("–", |i| options[i].1);
                let (style, ink) = if dim {
                    (theme::LABEL, theme::fg_dim())
                } else {
                    (theme::LABEL_BOLD, theme::fg())
                };
                line(word, style).color(ink).show(ui);
            });
            open |= pressed.clicked;
            if side(ui, icons::RIGHT, "more", i + 1 < options.len()) {
                to = Some(at.map_or(0, |i| i + 1));
            }
        });
        let chosen = match pictures {
            Some(draw) => all_pictures(ui, id, at, options, open, draw),
            None => all_options(ui, id, at, options, open),
        };
        to = chosen.or(to);
        if to == at {
            return false;
        }
        let Some(i) = to else { return false };
        *value = options[i].0;
        ui.cue(Cue::Tab);
        ui.again = true;
        true
    }
}

/// On or off, for a row. Returns true when it changed.
#[track_caller]
pub fn small_toggle(ui: &mut Ui, on: &mut bool) -> bool {
    toggle_at(ui, on, true, 0.84)
}

#[derive(Default)]
struct Picking(bool);

/// Colours that are ready, over the picker. A press takes one, resting on it shows it.
pub const READY: [u32; 10] = [
    0xFFFFFF, 0xEFF3F7, 0x83888F, 0x0A0C0F, 0x39FF6A, 0x22D3EE, 0xFFE14D, 0xFF9F1C, 0xFF3B5C,
    0xFF5CB8,
];

fn ready_colours(ui: &mut Ui, id: Id, now: Option<Color>) -> Option<Color> {
    let mut taken = None;
    row().justify(Justify::Between).show(ui, |ui| {
        for (i, hex) in READY.into_iter().enumerate() {
            let (id, colour) = (id.child(("ready", i)), Color::hex(hex));
            let el = block().id(id).size(22.0, 22.0).rigid().fill(colour);
            let edge = if now == Some(colour) {
                (2.0, theme::signal())
            } else {
                (theme::line(), theme::seam_strong())
            };
            let r = el.border(edge.0, edge.1).clickable().leaf(ui);
            if r.clicked {
                taken = Some(colour);
            }
            ui.rest_on(id, i);
        }
    });
    taken
}

/// A colour with its code; a press opens the picker. With `none`, a word for it, the colour can
/// also be taken away. Returns true when it changed.
#[track_caller]
pub fn swatch(ui: &mut Ui, el: El, value: &mut Option<Color>, none: &str, code: bool) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let before = *value;
    let mut open = ui.memory::<Picking>(id).0;
    let door = el
        .id(id)
        .align(Align::Center)
        .height(SMALL_H)
        .gap(10.0)
        .rigid()
        .clickable();
    let r = door.show(ui, |ui| {
        match before {
            Some(c) if code => {
                let hex = format!("{:06X}", c.to_hex());
                number(hex, theme::CELL_SMALL)
                    .color(theme::fg_dim())
                    .show(ui);
            }
            None => {
                _ = line(none, theme::LABEL.size(13.0))
                    .color(theme::fg_faint())
                    .show(ui)
            }
            _ => {}
        }
        let edge = crate::draw::Border {
            width: theme::line(),
            color: theme::seam_strong(),
        };
        ui.canvas(block().size(34.0, 20.0).rigid(), |p, size| {
            let fill = before.map_or(crate::draw::Fill::None, Into::into);
            p.shape(
                size.to_rect(),
                crate::geom::Corners::SQUARE,
                fill,
                Some(edge),
            );
            if before.is_none() {
                p.line(
                    vec2(1.0, size.y - 1.0),
                    vec2(size.x - 1.0, 1.0),
                    1.4,
                    theme::fg_faint(),
                );
            }
        });
    });
    if r.clicked {
        open = !open;
        ui.cue(Cue::Select);
    }
    popover(ui, &mut open, id, Side::Below, |ui| {
        col().pad(8.0).gap(12.0).show(ui, |ui| {
            if let Some(ready) = ready_colours(ui, id, before) {
                *value = Some(ready);
                ui.cue(Cue::Select);
            }
            let mut picked = before.unwrap_or(theme::fg());
            if color_picker(ui, &mut picked) {
                *value = Some(picked);
            }
            if !none.is_empty() && before.is_some() {
                let b = super::button::button(none).key("none").height(theme::SEG_H);
                if b.show(ui).clicked {
                    *value = None;
                    ui.close();
                }
            }
        });
    });
    ui.memory::<Picking>(id).0 = open;
    ui.again |= *value != before;
    *value != before
}

/// The nine points of a screen, from the top left to the bottom right, one of them chosen.
/// Returns true when it changed.
#[track_caller]
pub fn nine_points(ui: &mut Ui, at: &mut usize) -> bool {
    let el = col().gap(3.0).rigid();
    let id = el.resolve_id(ui, Location::caller());
    let before = *at;
    *at = step_by_keys(ui, id, before, 9);
    el.id(id).show(ui, |ui| {
        for down in 0..3 {
            row().key(down).gap(3.0).show(ui, |ui| {
                for across in 0..3 {
                    let i = down * 3 + across;
                    let (fill, hover) = match i == *at {
                        true => (theme::signal(), theme::signal()),
                        false => (theme::row_on(), theme::fg_off()),
                    };
                    let cell = block()
                        .key(across)
                        .size(13.0, 9.0)
                        .fill(fill)
                        .hover_fill(hover)
                        .clickable_only();
                    if cell.leaf(ui).clicked {
                        *at = i;
                    }
                }
            });
        }
    });
    if *at != before {
        ui.cue(Cue::Select);
        ui.again = true;
    }
    *at != before
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_shows_what_was_typed_and_no_dust() {
        assert_eq!(
            (shown(37.0, 0.1), shown(34.55, 0.1)),
            ("37.0".into(), "34.55".into())
        );
        assert_eq!(
            (shown(103.0, 1.0), shown(103.5, 1.0)),
            ("103".into(), "103.5".into())
        );
        assert_eq!(
            (shown(0.4412, 0.001), shown(1.0 / 3.0, 1.0)),
            ("0.441".into(), "0.333".into())
        );
    }

    #[test]
    fn steps_stay_on_the_grid_and_in_the_range() {
        let r = 1.0..=500.0;
        assert_eq!(on_step(30.1 + 0.1 + 0.1, 0.1, &r), 30.3);
        assert_eq!(
            (on_step(0.2, 0.1, &r), on_step(900.0, 0.1, &r)),
            (1.0, 500.0)
        );
    }

    #[test]
    fn numbers_are_read_as_people_type_them() {
        assert_eq!(
            (read("0,4"), read("３４．５"), read("-3"), read("-")),
            (Some(0.4), Some(34.5), Some(-3.0), None)
        );
    }
}
