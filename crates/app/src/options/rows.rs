//! What a row of the settings is made of: a name, "Reset" once it was changed, a few quiet words, and the
//! control at the right. `src/kit/fields.tsx` of the web game. The kit's own rows know neither "Reset" nor
//! being switched off, and these are as large and as coloured as those.

use aim_ui::prelude::*;
use ig_pads::place::{self, Here, Press};

use super::typing;
use crate::kit::{self, Tone, slab, symbols};

/// What the kit keeps to itself of its slabs: face, under the pointer, lip.
pub struct Cloths {
    pub plum: [Color; 3],
    pub paper: [Color; 3],
    /// Words on something bright, and the dark round words on a picture.
    pub ink: Color,
    pub cream: Color,
    /// Laid over a page for a question.
    pub shade: Color,
    /// Under what floats over a page.
    pub panel: Color,
}

static MENU: Cloths = Cloths {
    plum: [Color::hex(0x432D57), Color::hex(0x5F447A), Color::hex(0x23142F)],
    paper: [kit::CREAM, Color::hex(0xFFFAF0), Color::hex(0xC3A184)],
    ink: Color::hex(0x241630),
    cream: kit::CREAM,
    shade: kit::SHADE,
    panel: Color::hex(0x2A1A36),
};

static MATCH: Cloths = Cloths {
    plum: [Color::hex(0x2D2C2D), Color::hex(0x464545), Color::hex(0x131213)],
    paper: [kit::BRIGHT, Color::hex(0xF9F7F1), Color::hex(0x989590)],
    ink: kit::NIGHT,
    cream: kit::BRIGHT,
    shade: kit::NIGHT,
    panel: kit::NIGHT,
};

/// The page lies over a match: its host has put on what the kit wears there.
pub fn over_match() -> bool {
    std::ptr::eq(kit::palette(), &kit::MATCH)
}

/// Over a match everything is grey and white, as the kit is then.
pub fn cloths() -> &'static Cloths {
    if over_match() { &MATCH } else { &MENU }
}

/// A switch that is on: of what fills the sliders.
fn filled() -> [Color; 3] {
    let fill = kit::palette().fill;
    [fill, fill.mix(Color::hex(0xFFFFFF), 0.18), fill.mix(Color::hex(0x241630), 0.4)]
}
/// As much of a row is left that does nothing now.
const OFF: f32 = 0.45;

#[derive(Clone, Copy, Debug)]
pub struct Row<'a> {
    pub name: &'a str,
    pub note: Option<&'a str>,
    /// It does nothing as long as something else is as it is.
    pub off: bool,
    /// It is not as the game comes.
    pub changed: bool,
    pub height: f32,
}

pub fn named(name: &str) -> Row<'_> {
    Row { name, note: None, off: false, changed: false, height: 51.0 }
}

impl<'a> Row<'a> {
    pub fn note(mut self, words: &'a str) -> Self {
        self.note = Some(words).filter(|w| !w.is_empty());
        self
    }
    pub fn off(mut self, yes: bool) -> Self {
        self.off = yes;
        self
    }
    pub fn changed(mut self, yes: bool) -> Self {
        self.changed = yes;
        self
    }
    /// For keys and buttons, which stand closer together.
    pub fn low(mut self) -> Self {
        self.height = 43.5;
        self
    }

    /// Name, "Reset" and note, in what room there is. True: "Reset".
    fn head(&self, ui: &mut Ui, size: TextStyle) -> bool {
        let mut reset = false;
        row().expand(1.0).min_width(0.0).gap(14.0).align(Align::Center).show(ui, |ui| {
            kit::on_picture(self.name, size).show(ui);
            if self.changed && !self.off {
                let one = slab("").key("reset").small().pad(9.0).min_height(23.0);
                reset = one
                    .holding(ui, |ui, cloth| {
                        row().gap(7.0).align(Align::Center).show(ui, |ui| {
                            icon(symbols::UNDO.0[0], 13.0).color(cloth.ink).show(ui);
                            line("Reset", kit::TINY).color(cloth.ink).show(ui);
                        });
                    })
                    .clicked;
            }
            if let Some(note) = self.note {
                spring(ui);
                let quiet = kit::palette().cream.alpha(0.8);
                kit::on_picture(note, kit::TEXT).color(quiet).show(ui);
            }
        });
        reset
    }

    /// True: "Reset" was pressed.
    #[track_caller]
    pub fn show(self, ui: &mut Ui, control: impl FnOnce(&mut Ui)) -> bool {
        let mut reset = false;
        let gap = if self.height < 50.0 { 8.0 } else { 18.0 };
        let mut el = row().key(self.name).min_height(self.height).gap(gap).align(Align::Center);
        if self.off {
            el = el.opacity(OFF).inert();
        }
        el.show(ui, |ui| {
            reset = self.head(ui, kit::LABEL);
            control(ui);
        });
        reset
    }
}

/// Lip and face of something small that can be pulled or flipped.
pub fn knob(p: &mut Painter, r: Rect, [face, hover, lip]: [Color; 3], hot: bool) {
    p.shape(r.translate(vec2(0.0, 5.0)), kit::ROUND, lip, None);
    p.shape(r, kit::ROUND, if hot { hover } else { face }, None);
}

/// What a controller is told about the control that has the focus.
pub fn says(press: Press) {
    place::here(Here { press, ..Here::default() });
}

/// Around a box that has the keyboard. A controller has a frame of its own.
pub fn ring(p: &mut Painter, r: Rect) {
    if ig_pads::signs::now().on {
        return;
    }
    let edge = Border { width: 4.0, color: cloths().cream };
    p.shape(r.inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
}

/// The switch alone, 88 by 38.
pub fn flip(ui: &mut Ui, id: Id, on: &mut bool, off: bool) -> bool {
    let shown = *on && !off;
    let state = ui.peek(id);
    if state.focused {
        says(Press::Switch);
    }
    let at = ui.animate(id.child("at"), f32::from(u8::from(shown)), Motion::curve(100.0, Curve::OUT));
    let mut el = row().id(id).size(88.0, 38.0).rigid().quiet_focus().round(5.0).fill(kit::palette().slot);
    if !off {
        el = el.clickable();
        place::control(id);
    }
    let r = el.show(ui, |ui| {
        let x = 3.0 + at * 38.0;
        ui.canvas(block().cover().inert(), |p, size| {
            knob(p, rect(x, 2.0, 44.0, 29.0), if shown { filled() } else { cloths().plum }, state.hovered && !off);
            if state.focus_visible {
                ring(p, size.to_rect());
            }
        });
        row().at(x, 2.0).size(44.0, 29.0).center().inert().show(ui, |ui| {
            let ink = if shown { cloths().ink } else { cloths().cream };
            line(if shown { "On" } else { "Off" }, kit::words(17.0)).color(ink).show(ui);
        });
    });
    if r.clicked {
        *on = !*on;
        ui.cue(if *on { Cue::Select } else { Cue::Off });
        ui.again();
    }
    r.clicked
}

/// `first`: how the game comes.
pub fn switch(ui: &mut Ui, name: &str, note: &str, on: &mut bool, first: bool, off: bool) {
    switch_in(ui, named(name).note(note).off(off), on, first);
}

pub fn switch_in(ui: &mut Ui, row: Row, on: &mut bool, first: bool) {
    let id = ui.id(("switch", row.name));
    let off = row.off;
    if row.changed(*on != first && !off).show(ui, |ui| _ = flip(ui, id, on, off)) {
        *on = first;
        ui.again();
    }
}

/// How far a number goes and in which steps.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub least: f64,
    pub most: f64,
    pub step: f64,
}

pub fn way(least: f64, most: f64, step: f64) -> Way {
    Way { least, most, step }
}

impl Way {
    /// By the web game's name of the setting.
    pub fn of(name: &str, step: f64) -> Way {
        let [least, most] = crate::settings::range(name);
        Way { least, most, step }
    }

    fn digits(self) -> usize {
        (0..3).find(|d| ((self.step * 10f64.powi(*d)).fract()).abs() < 1e-6).unwrap_or(3) as usize
    }

    /// The nearest step. Steps are counted from nothing where that is one, as 0.05, 0.1 … are.
    fn near(self, v: f64) -> f64 {
        let to = ((v - self.least) / self.step).round() * self.step + self.least;
        let round = 10f64.powi(self.digits() as i32);
        ((to * round).round() / round).clamp(self.least, self.most)
    }
}

/// Only the track, as wide as its box, 34 high.
pub fn track(ui: &mut Ui, id: Id, way: Way, value: &mut f64, off: bool) -> bool {
    pull(ui, id, way, value, off, true)
}

/// Its thumb alone, over a slot that somebody else has drawn.
pub fn thumb(ui: &mut Ui, id: Id, way: Way, value: &mut f64) -> bool {
    pull(ui, id, way, value, false, false)
}

fn pull(ui: &mut Ui, id: Id, way: Way, value: &mut f64, off: bool, slotted: bool) -> bool {
    let before = *value;
    let state = ui.peek(id);
    if let Some(share) = dragged(ui, id).filter(|_| !off) {
        // The thumb's middle goes from 10 inside one end to 10 inside the other.
        let w = f64::from(state.rect.w.max(21.0));
        let share = ((f64::from(share) * w - 10.0) / (w - 20.0)).clamp(0.0, 1.0);
        *value = way.near(way.least + (way.most - way.least) * share);
    }
    if state.focused && !off {
        says(Press::Change);
        let mut by = 0.0;
        ui.take_key(|k| {
            let far = if k.shift() { 10.0 } else { 1.0 };
            by = match () {
                () if place::by_stick() => return false,
                () if k.is(NamedKey::ArrowLeft) => -far,
                () if k.is(NamedKey::ArrowRight) => far,
                () => return false,
            };
            true
        });
        if by != 0.0 {
            *value = way.near(*value + by * way.step);
        }
    }
    let at = ((*value - way.least) / (way.most - way.least)).clamp(0.0, 1.0) as f32;
    let (slot, fill) = (kit::palette().slot, kit::palette().fill);
    let hot = (state.hovered || state.pressed) && !off;
    let mut el = block().id(id).height(34.0).expand(1.0).min_width(40.0).quiet_focus();
    if !off {
        el = el.draggable().cursor(Cursor::Hand);
        place::control(id);
    }
    ui.canvas(el, |p, size| {
        let x = 10.0 + at * (size.x - 20.0);
        if slotted {
            p.shape(rect(0.0, 12.0, size.x, 10.0), kit::ROUND, slot, None);
            p.shape(rect(0.0, 12.0, x, 10.0), kit::ROUND, fill, None);
        }
        let thumb = rect(x - 10.0, 1.0, 20.0, 28.0);
        knob(p, thumb, cloths().paper, hot);
        if state.focus_visible {
            ring(p, thumb);
        }
    });
    let changed = *value != before;
    if changed {
        ui.again();
    }
    changed
}

/// A name and a number, with the track under them, or between them in a row where there is less height.
pub struct Slide<'a> {
    pub row: Row<'a>,
    pub way: Way,
    /// None: the plain number.
    pub show: Option<fn(f64) -> String>,
    /// How the game comes.
    pub first: f64,
    pub one_line: bool,
    /// A narrow one, with others beside it.
    pub small: bool,
}

pub fn slide<'a>(name: &'a str, way: Way, first: f64) -> Slide<'a> {
    Slide { row: named(name), way, show: None, first, one_line: false, small: false }
}

impl Slide<'_> {
    pub fn show(mut self, f: fn(f64) -> String) -> Self {
        self.show = Some(f);
        self
    }
    pub fn off(mut self, yes: bool) -> Self {
        self.row.off = yes;
        self
    }
}

impl<'a> Slide<'a> {
    pub fn note(mut self, words: &'a str) -> Self {
        self.row = self.row.note(words);
        self
    }

    pub fn draw(self, ui: &mut Ui, value: &mut f64) -> bool {
        let Slide { row: r, way, show, first, one_line, small } = self;
        let before = *value;
        let r = r.changed((*value - first).abs() > 1e-9);
        let id = ui.id(("slide", r.name));
        let shown = show.map_or_else(|| format!("{:.*}", way.digits(), *value), |f| f(*value));
        let mut reset = false;
        let range = way.least..=way.most;
        // What is typed is a plain number, whatever stands there otherwise.
        let typing = ui.focused() == Some(id.child("typed"));
        let plain = if typing { format!("{:.*}", way.digits(), *value) } else { shown };
        let (off, number) = (r.off, id.child("typed"));
        let mut el = if one_line {
            row().min_height(42.0).gap(18.0).align(Align::Center)
        } else {
            col().height(72.0).justify(Justify::Center)
        };
        if off {
            el = el.opacity(OFF).inert();
        }
        el.id(id).show(ui, |ui| {
            if one_line {
                reset = r.head(ui, kit::LABEL);
                row().width(pct(39.0)).rigid().show(ui, |ui| _ = track(ui, id.child("track"), way, value, off));
                typing::number(ui, number, (70.0, 36.0, false), value, &range, &plain);
            } else {
                let (style, wide) = if small { (kit::TEXT, 58.0) } else { (kit::LABEL, 109.0) };
                row().align(Align::Center).gap(if small { 0.0 } else { 18.0 }).height(36.0).show(ui, |ui| {
                    reset = r.head(ui, style);
                    typing::number(ui, number, (wide, 36.0, false), value, &range, &plain);
                });
                track(ui, id.child("track"), way, value, off);
            }
        });
        if ui.focused() == Some(id.child("track")) {
            place::here(Here { press: Press::Change, row: ui.rect_of(id), ..Here::default() });
        }
        if reset {
            *value = first;
            ui.again();
        }
        *value != before
    }
}

/// A few choices, all of them in one row.
pub fn pick<T: Copy + PartialEq>(ui: &mut Ui, row: Row, value: &mut T, first: T, choices: &[(T, &str)]) {
    let off = row.off;
    let reset = row.changed(*value != first).show(ui, |ui| {
        aim_ui::prelude::row().gap(10.0).rigid().show(ui, |ui| {
            for (i, (one, label)) in choices.iter().enumerate() {
                let on = *one == *value && !off;
                let s = slab(label).key(i).small().style(kit::CONTROL).chosen(on).off(off);
                if s.pad(13.0).min_height(38.0).show(ui).clicked {
                    *value = *one;
                }
            }
        });
    });
    if reset {
        *value = first;
    }
}

/// The list of a [`select`].
#[derive(Default)]
struct Opened {
    open: bool,
    /// Which one the pointer came to last.
    under: Option<usize>,
}

/// One of the list. It is lit where the arrows are; there is no room for a ring.
fn choice(ui: &mut Ui, nth: usize, name: &str) -> Response {
    let id = ui.id(("choice", nth));
    let lit = ui.focused() == Some(id);
    if lit {
        says(Press::Choose);
    }
    let el = row().id(id).min_height(36.0).rigid().pad_x(13.0).align(Align::Center).clickable().quiet_focus();
    el.show(ui, |ui| {
        ui.canvas(block().cover().inert(), |p, size| knob(p, size.to_rect(), cloths().plum, lit));
        line(name, kit::CONTROL).color(cloths().cream).show(ui);
    })
}

/// A slab with an arrow; the others come out under it. Like the kit's, but Escape closes the list and not the
/// page, and what is chosen already is not in it.
pub fn select<T: Copy + PartialEq>(ui: &mut Ui, id: Id, value: &mut T, all: &[(T, &str)]) -> bool {
    const WIDE: f32 = 210.0;
    let before = *value;
    let now = all.iter().find(|(v, _)| *v == before).map_or("", |(_, name)| *name);
    let r = slab("").id(id).small().width(WIDE).min_height(38.0).holding(ui, |ui, cloth| {
        line(now, kit::CONTROL).color(cloth.ink).show(ui);
        spring(ui);
        kit::sym(ui, symbols::DOWN, 13.0, cloth);
    });
    let mut open = ui.memory::<Opened>(id).open || r.clicked;
    if open {
        // Upwards only where there is hardly room below, and never further down than the window goes.
        let (at, high) = (r.rect, ui.window().y);
        let up = at.bottom() + 260.0 > high && at.y > high / 2.0;
        let (side, gap) = if up { (Side::Above, 11.0) } else { (Side::Below, 8.0) };
        let most = if up { 318.0 } else { (high - at.bottom() - gap).min(318.0) };
        let place = Place::Beside { anchor: id, side, align: 0.0, gap };
        ui.float(id.child("list"), Level::Popover, place, true, |ui| {
            if ui.take_key(|k| k.is(NamedKey::Escape) || k.is(NamedKey::Tab)) || ui.pressed_outside() {
                open = false;
                return;
            }
            let others = || all.iter().filter(|(v, _)| *v != before);
            // It opens on the one after the chosen one, and a letter goes to a name that begins with it.
            let next = all.iter().take_while(|(v, _)| *v != before).count();
            let mut to = r.clicked.then_some(if next < others().count() { next } else { 0 });
            for (i, (_, name)) in others().enumerate() {
                let first = &name[..name.chars().next().map_or(0, char::len_utf8)];
                if ui.take_key(|k| k.mods.is_empty() && k.letter(first)) {
                    to = Some(i);
                }
            }
            let el = col().width(WIDE).gap(6.0).max_height(most).scroll_y().pads(0.0, 0.0, 0.0, 6.0);
            el.show(ui, |ui| {
                for (i, (v, name)) in others().enumerate() {
                    let one = choice(ui, i, name);
                    // The pointer moves what the arrows move, but only when it moves itself.
                    let came = one.hovered && ui.memory::<Opened>(id).under != Some(i);
                    if Some(i) == to || came {
                        ui.focus_quietly(one.id);
                    }
                    if one.hovered {
                        ui.memory::<Opened>(id).under = Some(i);
                    }
                    if one.clicked {
                        (*value, open) = (*v, false);
                    }
                }
            });
        });
        if !open {
            ui.again();
        }
    }
    let kept = ui.memory::<Opened>(id);
    kept.open = open;
    kept.under = kept.under.filter(|_| open);
    *value != before
}

/// Many choices: a slab that opens a list.
pub fn list<T: Copy + PartialEq>(ui: &mut Ui, row: Row, value: &mut T, first: T, choices: &[(T, &str)]) {
    let id = ui.id(("list", row.name));
    if row.changed(*value != first).show(ui, |ui| _ = select(ui, id, value, choices)) {
        *value = first;
    }
}

/// A slab with a picture and a name under it, one of several. True: it was taken.
#[track_caller]
pub fn card(ui: &mut Ui, el: El, on: bool, more: impl FnOnce(&mut Ui, Color)) -> bool {
    let tone = if on { Tone::Paper } else { Tone::Plum };
    let one = slab("").pad(0.0).tone(tone).with(|_| el);
    let r = one.holding(ui, |ui, cloth| more(ui, cloth.ink));
    r.clicked && !on
}
