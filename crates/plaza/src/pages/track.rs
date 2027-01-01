//! A slot that fills up, pulled or set with the arrows: `Track` of `src/kit/fields.tsx`.

use aim_ui::prelude::*;
use ig_shell::kit::{
    self,
    place::{Here, Press},
};

use super::bits::ring;
use super::hold::{Feel, Plate, plate};

/// The value it was set to. `step`: whole steps from 0 to `top`.
#[track_caller]
pub fn track(ui: &mut Ui, id: Id, value: i64, top: i64, step: i64, off: bool) -> Option<i64> {
    let seen = ui.peek(id);
    let mut to = None;
    if let Some(d) = seen.drag.filter(|_| !off) {
        // The thumb's middle goes from 10 inside one end to 10 inside the other.
        let w = seen.rect.w.max(21.0);
        let share = f64::from(((d.pos.x - 10.0) / (w - 20.0)).clamp(0.0, 1.0));
        to = Some((share * top as f64 / step as f64).round() as i64 * step);
    }
    if seen.focused && !off {
        ui.take_key(|k| {
            let by = match () {
                () if k.is(NamedKey::ArrowLeft) || k.is(NamedKey::ArrowDown) => -step,
                () if k.is(NamedKey::ArrowRight) || k.is(NamedKey::ArrowUp) => step,
                () if k.is(NamedKey::PageDown) => -10 * step,
                () if k.is(NamedKey::PageUp) => 10 * step,
                () => return false,
            };
            to = Some((value + by).clamp(0, top));
            true
        });
    }
    let value = to.unwrap_or(value);
    let share = (value as f64 / top.max(1) as f64) as f32;
    let paper = Plate::of(kit::Tone::Paper);
    let p = kit::palette();
    let (slot, fill) = (p.slot, if off { p.slot } else { p.fill });
    let hot = (seen.hovered || seen.pressed) && !off;
    let el = block().id(id).height(34.0).quiet_focus();
    if seen.focused {
        kit::place::here(Here { press: Press::Change, row: ui.rect_of(id), ..Here::default() });
    }
    if !off && ui.reaches(id) {
        kit::place::control(id);
    }
    let el = if off { el } else { el.draggable().focusable().cursor(Cursor::Hand) };
    ui.canvas(el, |p, size| {
        let x = 10.0 + share * (size.x - 20.0);
        p.shape(rect(0.0, 12.0, size.x, 10.0), kit::ROUND, slot, None);
        p.shape(rect(0.0, 12.0, x, 10.0), kit::ROUND, fill, None);
        let feel = Feel { hovered: hot, ring: ring(&seen), lip: 5.0, ..Feel::default() };
        let cloth = if off { Plate::OFF } else { paper };
        p.transformed(Affine::translate(x - 10.0, 1.0), |p| plate(p, vec2(20.0, 28.0), cloth, feel));
    });
    to.filter(|v| *v != value || seen.drag.is_some() || to.is_some())
}
