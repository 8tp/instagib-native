//! A slider with its value beside it, which can be typed too.

use super::field::field;
use super::text::text;
use crate::geom::rect;
use crate::input::{Cue, Cursor, NamedKey};
use crate::theme;
use crate::ui::Ui;
use crate::ui::id::Id;
use crate::ui::layout::{Layoutable, Len};
use crate::ui::node::{El, Widget, block, row};
use std::ops::RangeInclusive;
use std::panic::Location;

/// `slider(&mut volume, 0.0..=100.0).step(1.0).unit("%").show(ui)`
pub struct Slider<'a> {
    el: El,
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    step: f32,
    decimals: usize,
    unit: &'a str,
    typed: bool,
    disabled: bool,
}

pub fn slider(value: &mut f32, range: RangeInclusive<f32>) -> Slider<'_> {
    let el = row().gap(14.0).height(theme::SEG_H);
    Slider {
        el,
        value,
        range,
        step: 1.0,
        decimals: 0,
        unit: "",
        typed: true,
        disabled: false,
    }
}

impl Widget for Slider<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

/// Where on the track the pointer holds the knob, from 0 to 1.
pub fn dragged(ui: &mut Ui, id: Id) -> Option<f32> {
    let state = ui.peek(id);
    Some((state.drag?.pos.x / state.rect.w.max(1.0)).clamp(0.0, 1.0))
}

/// The line, the part of it that is filled and the knob, without the value.
pub(super) fn rail(ui: &mut Ui, el: El, id: Id, at: f32, enabled: bool) {
    let state = ui.peek(id);
    let big = ui.animate(
        id.child("big"),
        f32::from(state.hovered || state.pressed),
        theme::HOVER,
    );
    let (ink, rest) = if enabled {
        (theme::signal(), theme::ink_400())
    } else {
        (theme::fg_off(), theme::raise_3())
    };
    let mut el = el.height(24.0);
    if enabled {
        el = el.draggable().focusable().cursor(Cursor::ResizeX);
    }
    ui.canvas(el, |p, size| {
        let x = at * size.x;
        p.fill(rect(0.0, 11.0, size.x, 2.0), rest);
        p.fill(rect(0.0, 11.0, x, 2.0), ink);
        let (w, h) = (6.0 + 2.0 * big, 16.0 + 4.0 * big);
        p.fill(rect(x - w * 0.5, 12.0 - h * 0.5, w, h), ink);
    });
}

/// The text while the player types a value.
#[derive(Default)]
struct Typing(Option<String>);

impl<'a> Slider<'a> {
    pub fn step(mut self, s: f32) -> Self {
        self.step = s;
        self.decimals = (0..4)
            .find(|d| ((s * 10f32.powi(*d)).fract()).abs() < 1e-3)
            .unwrap_or(4) as usize;
        self
    }
    pub fn unit(mut self, u: &'a str) -> Self {
        self.unit = u;
        self
    }
    /// Only the track, for places where the exact value does not matter.
    pub fn bare(mut self) -> Self {
        self.typed = false;
        self
    }
    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }

    fn snap(&self, v: f32) -> f32 {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let steps = ((v - lo) / self.step).round();
        (lo + steps * self.step).clamp(lo, hi)
    }

    /// Returns true when the value changed.
    #[track_caller]
    pub fn show(mut self, ui: &mut Ui) -> bool {
        let before = *self.value;
        let el = std::mem::replace(&mut self.el, row());
        let id = el.resolve_id(ui, Location::caller());
        el.id(id).show(ui, |ui| {
            let typing = self.typed && ui.focus == Some(id.child("value"));
            self.track(ui, id.child("track"), typing);
            if self.typed {
                self.typed_value(ui, id.child("value"));
            }
        });
        let changed = *self.value != before;
        ui.again |= changed;
        changed
    }

    fn track(&mut self, ui: &mut Ui, id: Id, typing: bool) {
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let span = (hi - lo).max(1e-9);
        if !self.disabled {
            if let Some(share) = dragged(ui, id) {
                *self.value = self.snap(lo + share * span);
            }
            if ui.has_keys(id) && !typing {
                self.keys(ui);
            }
        }
        rail(
            ui,
            block().id(id).grow(1.0),
            id,
            (*self.value - lo) / span,
            !self.disabled,
        );
    }

    /// Left and Right step, with Shift ten steps. Home and End go to the ends.
    fn keys(&mut self, ui: &mut Ui) {
        let mut to = *self.value;
        ui.take_key(|k| {
            let d = if k.shift() {
                self.step * 10.0
            } else {
                self.step
            };
            to = match () {
                () if k.is(NamedKey::ArrowLeft) => self.snap(to - d),
                () if k.is(NamedKey::ArrowRight) => self.snap(to + d),
                () if k.is(NamedKey::Home) => *self.range.start(),
                () if k.is(NamedKey::End) => *self.range.end(),
                () => return false,
            };
            true
        });
        if to != *self.value {
            *self.value = to;
            ui.cue(Cue::Move);
        }
    }

    fn typed_value(&mut self, ui: &mut Ui, id: Id) {
        let typing = ui.memory::<Typing>(id).0.take();
        let focused = ui.focus == Some(id);
        let mut words = match typing.filter(|_| focused) {
            Some(t) => t,
            None => format!("{:.*}", self.decimals, self.value),
        };
        let f = field(&mut words)
            .id(id)
            .style(theme::CELL)
            .accept(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
            .max_chars(8)
            .disabled(self.disabled)
            .plain()
            .right()
            .size(84.0, theme::SEG_H)
            .with(|e| e.pad_x(12.0).rigid())
            .show(ui);
        if f.changed || f.submitted {
            // A half-typed number such as "-" just waits for the rest.
            if let Ok(v) = words.replace(',', ".").parse::<f32>() {
                *self.value = v.clamp(*self.range.start(), *self.range.end());
            }
        }
        if f.submitted {
            ui.cue(Cue::Saved);
        } else if f.focused {
            ui.memory::<Typing>(id).0 = Some(words);
        }
        if !self.unit.is_empty() {
            let ink = if self.disabled {
                theme::fg_off()
            } else {
                theme::fg_faint()
            };
            text(self.unit, theme::LABEL)
                .color(ink)
                .with(|e| e.min_width(Len::Px(20.0)).rigid())
                .show(ui);
        }
    }
}
