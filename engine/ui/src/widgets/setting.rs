//! One row of a settings page. The row has the focus, and the control in it gets the keys.

use super::text::{line, text};
use crate::color::Color;
use crate::draw::Border;
use crate::geom::{Corners, Rect, rect, vec2};
use crate::theme;
use crate::ui::Ui;
use crate::ui::layout::{Justify, Layoutable};
use crate::ui::node::{El, Widget, block, col, row};
use crate::ui::respond::Response;
use std::panic::Location;

/// `setting("Aim between frames").note("Every report moves the aim.").show(ui, |ui| { toggle(ui, &mut on); })`
pub struct Setting<'a> {
    el: El,
    name: &'a str,
    note: &'a str,
    disabled: bool,
}

/// A name on the left, a control on the right. Up and Down go from row to row; Left, Right and
/// Enter work the control.
pub fn setting(name: &str) -> Setting<'_> {
    let el = row()
        .min_height(theme::row_desk_h())
        .pad_x(14.0)
        .gap(24.0)
        .justify(Justify::Between);
    Setting {
        el,
        name,
        note: "",
        disabled: false,
    }
}

impl Widget for Setting<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<'a> Setting<'a> {
    /// What it does, or why it is off, when the name does not say.
    pub fn note(mut self, words: &'a str) -> Self {
        self.note = words;
        self
    }
    /// Greys the row out and keeps input from its control.
    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }

    #[track_caller]
    pub fn show<R>(self, ui: &mut Ui, control: impl FnOnce(&mut Ui) -> R) -> Response {
        let id = self.el.resolve_id(ui, Location::caller());
        let on = ui.peek(id).focused && !self.disabled;
        let mut el = self
            .el
            .id(id)
            .edge_top(theme::line(), theme::seam())
            .inner_ring();
        if !self.disabled {
            let rest = if on {
                theme::row_hover()
            } else {
                theme::row_hover().alpha(0.0)
            };
            el = el.fill(rest).hover_fill(theme::row_hover()).focusable();
        }
        el.show(ui, |ui| {
            let ink = if self.disabled {
                theme::ink_500()
            } else {
                theme::fg()
            };
            col().gap(2.0).pad_y(4.0).show(ui, |ui| {
                line(self.name, theme::BODY.size(16.5)).color(ink).show(ui);
                if !self.note.is_empty() {
                    let style = theme::LABEL.size(13.5).line_height(1.35);
                    text(self.note, style)
                        .color(theme::fg_faint())
                        .max_width(420.0)
                        .show(ui);
                }
            });
            let mut side = row().gap(16.0).rigid();
            if self.disabled {
                side = side.opacity(0.45).inert();
            }
            side.show(ui, |ui| ui.with_keys_of(id, on, control));
        })
    }
}

/// A mark around the box it is built in, `gap` outside of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    /// Chosen.
    Solid,
    /// Tried on, not kept.
    Dashed,
    /// The part of the card under the pointer.
    Corners,
}

#[track_caller]
pub fn outline(ui: &mut Ui, kind: Outline, gap: f32) {
    outline_in(
        ui,
        kind,
        gap,
        if kind == Outline::Dashed {
            theme::fg()
        } else {
            theme::signal()
        },
    );
}

/// The same on something that has colours of its own, whatever the theme is.
#[track_caller]
pub fn outline_in(ui: &mut Ui, kind: Outline, gap: f32, ink: Color) {
    let out = -(gap + 2.0);
    let el = block().inset(out, out, out, out);
    ui.canvas(el, |p, size| match kind {
        Outline::Solid => {
            let edge = Border {
                width: 2.0,
                color: ink,
            };
            p.shape(
                size.to_rect(),
                Corners::SQUARE,
                crate::draw::Fill::None,
                Some(edge),
            );
        }
        Outline::Dashed => dashed_box(size.to_rect(), |r| p.fill(r, ink)),
        Outline::Corners => corner_marks(size.to_rect(), |r| p.fill(r, ink)),
    });
}

fn dashed_box(r: Rect, mut draw: impl FnMut(Rect)) {
    let (dash, w) = (6.0, 2.0);
    for (from, along, length) in [
        (vec2(r.x, r.y), vec2(1.0, 0.0), r.w),
        (vec2(r.x, r.bottom() - w), vec2(1.0, 0.0), r.w),
        (vec2(r.x, r.y), vec2(0.0, 1.0), r.h),
        (vec2(r.right() - w, r.y), vec2(0.0, 1.0), r.h),
    ] {
        // An odd number of steps, so that both ends carry a dash and corners stay whole.
        let n = ((length / dash).round() as i32 | 1).max(1);
        let step = length / n as f32;
        for i in (0..n).step_by(2) {
            let at = from + along * (i as f32 * step);
            draw(rect(
                at.x,
                at.y,
                along.x * step + along.y * w,
                along.y * step + along.x * w,
            ));
        }
    }
}

fn corner_marks(r: Rect, mut draw: impl FnMut(Rect)) {
    let (arm, w) = (16.0, 2.0);
    for x in [r.x, r.right() - arm] {
        draw(rect(x, r.y, arm, w));
        draw(rect(x, r.bottom() - w, arm, w));
    }
    for y in [r.y, r.bottom() - arm] {
        draw(rect(r.x, y, w, arm));
        draw(rect(r.right() - w, y, w, arm));
    }
}
