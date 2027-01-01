//! A colour picker: saturation and value in a square, hue on a bar, and the hex code.

use super::field::field;
use crate::color::Color;
use crate::draw::{Border, Fill, Painter};
use crate::geom::{Corners, Rect, Vec2, rect, vec2};
use crate::input::NamedKey;
use crate::theme;
use crate::ui::Ui;
use crate::ui::id::Id;
use crate::ui::layout::Layoutable;
use crate::ui::node::{Widget, block, col, row};
use std::panic::Location;

/// Hue, saturation and value of the last colour. Greys and black have no hue of their own,
/// so without this the hue bar would jump to red.
#[derive(Default, Clone, Copy)]
struct Hsv([f32; 3], Option<Color>);

#[derive(Default)]
struct HexText(Option<String>);

/// Returns true when the colour changed. About 260 x 250.
#[track_caller]
pub fn color_picker(ui: &mut Ui, color: &mut Color) -> bool {
    let shell = col().gap(12.0).width(260.0).rigid();
    let id = shell.resolve_id(ui, Location::caller());
    let mut hsv = *ui.memory::<Hsv>(id);
    if hsv.1 != Some(*color) {
        hsv.0 = to_hsv(*color);
    }
    let before = *color;
    let old = hsv.0;
    shell.id(id).show(ui, |ui| {
        square(ui, id.child("square"), &mut hsv.0);
        hue_bar(ui, id.child("hue"), &mut hsv.0);
        if hsv.0 != old {
            *color = from_hsv(hsv.0);
        }
        row().gap(10.0).show(ui, |ui| {
            block()
                .size(theme::SEG_H, theme::SEG_H)
                .rigid()
                .fill(*color)
                .leaf(ui);
            if let Some(c) = hex_field(ui, id.child("hex"), *color) {
                *color = c;
                hsv.0 = to_hsv(c);
            }
        });
    });
    *ui.memory::<Hsv>(id) = Hsv(hsv.0, Some(*color));
    ui.again |= *color != before;
    *color != before
}

/// Hue from 0 to 1 here, because that is how far along the bar it is.
fn from_hsv([h, s, v]: [f32; 3]) -> Color {
    Color::from_hsv(h * 360.0, s, v)
}
fn to_hsv(c: Color) -> [f32; 3] {
    let (h, s, v) = c.to_hsv();
    [h / 360.0, s, v]
}

fn square(ui: &mut Ui, id: Id, hsv: &mut [f32; 3]) {
    let state = ui.peek(id);
    if let Some(d) = state.drag {
        hsv[1] = (d.pos.x / state.rect.w).clamp(0.0, 1.0);
        hsv[2] = 1.0 - (d.pos.y / state.rect.h).clamp(0.0, 1.0);
    }
    if state.focused {
        let step = arrows(ui, true) * 0.02;
        hsv[1] = (hsv[1] + step.x).clamp(0.0, 1.0);
        hsv[2] = (hsv[2] - step.y).clamp(0.0, 1.0);
    }
    let [h, s, v] = *hsv;
    ui.canvas(
        block().id(id).height(160.0).draggable().focusable(),
        |p, size| {
            let r = size.to_rect();
            p.fill(r, Fill::horizontal(Color::WHITE, from_hsv([h, 1.0, 1.0])));
            p.fill(r, Fill::vertical(Color::BLACK.alpha(0.0), Color::BLACK));
            p.clipped(r, Corners::SQUARE, |p| {
                knob(p, vec2(s * size.x, (1.0 - v) * size.y))
            });
        },
    );
}

fn knob(p: &mut Painter, at: Vec2) {
    let r = rect(at.x - 6.0, at.y - 6.0, 12.0, 12.0);
    p.shape(
        r.inset(-1.0),
        Corners::SQUARE,
        Fill::None,
        Some(Border {
            width: 4.0,
            color: Color::BLACK.alpha(0.6),
        }),
    );
    p.shape(
        r,
        Corners::SQUARE,
        Fill::None,
        Some(Border {
            width: 2.0,
            color: Color::WHITE,
        }),
    );
}

fn hue_bar(ui: &mut Ui, id: Id, hsv: &mut [f32; 3]) {
    let state = ui.peek(id);
    if let Some(d) = state.drag {
        hsv[0] = (d.pos.x / state.rect.w).clamp(0.0, 0.9999);
    }
    if state.focused {
        hsv[0] = (hsv[0] + arrows(ui, false).x / 120.0).clamp(0.0, 0.9999);
    }
    let h = hsv[0];
    ui.canvas(
        block().id(id).height(16.0).draggable().focusable(),
        |p, size| {
            let w = size.x / 6.0;
            for i in 0..6 {
                let at = |n: i32| from_hsv([(n as f32 / 6.0).fract(), 1.0, 1.0]);
                p.fill(
                    rect(i as f32 * w, 0.0, w, size.y),
                    Fill::horizontal(at(i), at(i + 1)),
                );
            }
            let x = (h * size.x).clamp(3.0, size.x - 3.0);
            let mark = Rect::from_edges(x - 3.0, -2.0, x + 3.0, size.y + 2.0);
            p.fill(mark.inset(-1.0), Color::BLACK.alpha(0.6));
            p.fill(mark, Color::WHITE);
        },
    );
}

fn arrows(ui: &mut Ui, both: bool) -> Vec2 {
    let mut step = Vec2::ZERO;
    ui.take_key(|k| {
        step = match () {
            () if k.is(NamedKey::ArrowLeft) => vec2(-1.0, 0.0),
            () if k.is(NamedKey::ArrowRight) => vec2(1.0, 0.0),
            () if both && k.is(NamedKey::ArrowUp) => vec2(0.0, -1.0),
            () if both && k.is(NamedKey::ArrowDown) => vec2(0.0, 1.0),
            () => return false,
        };
        if k.shift() {
            step = step * 5.0;
        }
        true
    });
    step
}

fn hex_field(ui: &mut Ui, id: Id, color: Color) -> Option<Color> {
    let typing = ui
        .memory::<HexText>(id)
        .0
        .take()
        .filter(|_| ui.focus == Some(id));
    let mut words = typing.unwrap_or_else(|| format!("#{:06X}", color.to_hex()));
    let f = field(&mut words)
        .id(id)
        .style(theme::CELL)
        .accept(|c| c.is_ascii_hexdigit() || c == '#')
        .max_chars(7)
        .plain()
        .height(theme::SEG_H)
        .grow(1.0)
        .show(ui);
    let typed = f.changed.then(|| Color::parse(&words)).flatten();
    if f.focused {
        ui.memory::<HexText>(id).0 = Some(words);
    }
    typed.filter(|c| *c != color)
}
