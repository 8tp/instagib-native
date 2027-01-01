//! Things above the screen: tooltips, popovers, dialogs and toasts.

use super::basic::{icon, plate};
use super::text::text;
use crate::draw::{Icon, Shadow};
use crate::geom::vec2;
use crate::input::{Cue, NamedKey};
use crate::motion::{Motion, Transition};
use crate::theme;
use crate::ui::id::Id;
use crate::ui::layout::{Align, Justify, Layoutable};
use crate::ui::node::{El, Widget, block, col, row};
use crate::ui::respond::Response;
use crate::ui::{Level, Place, Side, Ui};
use std::hash::Hash;

/// The pointer rests this long before a tooltip shows.
const HINT_DELAY: f64 = 0.45;

#[derive(Default)]
struct HintState {
    since: Option<f64>,
}

/// A line of help for a control, shown when the pointer rests on it or the focus reaches it.
pub fn hint(ui: &mut Ui, on: &Response, words: &str) {
    hint_beside(ui, on, Side::Above, words);
}

/// The same on another side: over a control in the top bar it would cover the control.
pub fn hint_beside(ui: &mut Ui, on: &Response, side: Side, words: &str) {
    let wanted = (on.hovered || on.focus_visible) && !on.pressed;
    let now = ui.now();
    let state = ui.memory::<HintState>(on.id);
    if !wanted {
        state.since = None;
        return;
    }
    let since = *state.since.get_or_insert(now);
    if now - since < HINT_DELAY {
        ui.wake_at(since + HINT_DELAY);
        return;
    }
    let place = Place::Beside {
        anchor: on.id,
        side,
        align: 0.5,
        gap: 8.0,
    };
    ui.float((on.id, "hint"), Level::Tooltip, place, false, |ui| {
        let t = Transition::fade(80.0);
        block()
            .max_width(320.0)
            .pads(10.0, 6.0, 10.0, 6.0)
            .fill(theme::raise_3())
            .enter(t)
            .exit(t)
            .show(ui, |ui| {
                text(words, theme::LABEL).show(ui);
            });
    });
}

/// A plate that opens next to a control. Pressing elsewhere, Escape or `ui.close()` closes it.
pub fn popover(ui: &mut Ui, open: &mut bool, anchor: Id, side: Side, body: impl FnOnce(&mut Ui)) {
    popover_along(ui, open, anchor, side, 0.0, body);
}

/// The same, 0 to 1 along the control: at 1 their ends are in line, for one near the right edge.
pub fn popover_along(
    ui: &mut Ui,
    open: &mut bool,
    anchor: Id,
    side: Side,
    align: f32,
    body: impl FnOnce(&mut Ui),
) {
    if !*open {
        return;
    }
    let from = match side {
        Side::Above => vec2(0.0, 6.0),
        Side::Below => vec2(0.0, -6.0),
        Side::Left => vec2(6.0, 0.0),
        Side::Right => vec2(-6.0, 0.0),
    };
    let place = Place::Beside {
        anchor,
        side,
        align,
        gap: 4.0,
    };
    ui.float((anchor, "popover"), Level::Popover, place, true, |ui| {
        let leave = ui.take_key(|k| k.is(NamedKey::Escape)) || ui.pressed_outside();
        if leave {
            *open = false;
            ui.again = true;
            return;
        }
        let t = Transition {
            offset: from,
            ..Transition::fade(100.0)
        };
        popover_box()
            .enter(t)
            .exit(Transition::fade(80.0))
            .show(ui, body);
    });
    ui.take_close(open);
}

fn popover_box() -> El {
    col()
        .fill(theme::raise_1())
        .edge_top(theme::line(), theme::plate_edge())
        .shadow(Shadow::drop(18.0, 48.0, 0.55))
        .pad(6.0)
        .block_pointer()
}

/// Where a dialog slides in from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Bottom,
    /// A plate in the middle: pause, and nothing else.
    Center,
}

/// A plate that takes over: everything behind is dimmed and out of reach until it closes.
/// Escape, a press outside and `ui.close()` in `body` set `open` to false.
pub fn dialog(
    ui: &mut Ui,
    key: impl Hash,
    open: &mut bool,
    edge: Edge,
    width: f32,
    body: impl FnOnce(&mut Ui),
) {
    if !*open {
        return;
    }
    ui.float(key, Level::Dialog, Place::Window, true, |ui| {
        let scrim = block()
            .cover()
            .fill(theme::scrim().alpha(0.6))
            .block_pointer()
            .clickable_only();
        let fade = Transition::fade(160.0);
        let outside = scrim
            .cursor(Default::default())
            .enter(fade)
            .exit(fade)
            .leaf(ui)
            .clicked;
        if outside || ui.shortcut(NamedKey::Escape) {
            *open = false;
            ui.cue(Cue::Back);
            ui.again = true;
            return;
        }
        let (across, down, offset) = match edge {
            Edge::Left => (Justify::Start, Align::Stretch, vec2(-24.0, 0.0)),
            Edge::Right => (Justify::End, Align::Stretch, vec2(24.0, 0.0)),
            Edge::Bottom => (Justify::Center, Align::End, vec2(0.0, 24.0)),
            Edge::Center => (Justify::Center, Align::Center, vec2(0.0, 24.0)),
        };
        row().cover().justify(across).align(down).show(ui, |ui| {
            let t = Transition {
                offset,
                ..Transition::fade(160.0)
            };
            let out = Transition {
                motion: Motion::glide(120.0),
                ..t
            };
            plate()
                .fill(theme::plate_no_blur())
                .pad(28.0)
                .gap(theme::S4)
                .width(width)
                .enter(t)
                .exit(out)
                .show(ui, body);
        });
    });
    ui.take_close(open);
}

struct Toast {
    icon: Option<Icon>,
    words: String,
    until: f64,
    serial: u64,
}

#[derive(Default)]
struct Toasts {
    list: Vec<Toast>,
    made: u64,
}

const TOAST_SECONDS: f64 = 4.0;

/// Tells the player something that happened elsewhere. `toasts` shows it.
pub fn toast(ui: &mut Ui, icon: Option<Icon>, words: impl Into<String>) {
    let until = ui.now() + TOAST_SECONDS;
    let all = ui.memory::<Toasts>(Id::global("toasts"));
    all.made += 1;
    all.list.push(Toast {
        icon,
        words: words.into(),
        until,
        serial: all.made,
    });
    // More than three at once cannot be read anyway.
    if all.list.len() > 3 {
        all.list.remove(0);
    }
    ui.invalidate();
}

/// What the newest one says, for tests.
#[doc(hidden)]
pub fn last_toast(ui: &mut Ui) -> Option<String> {
    ui.memory::<Toasts>(Id::global("toasts"))
        .list
        .last()
        .map(|t| t.words.clone())
}

/// Draws the current toasts. Call it once, at the end of the root view.
pub fn toasts(ui: &mut Ui) {
    let now = ui.now();
    let id = Id::global("toasts");
    let all = std::mem::take(&mut ui.memory::<Toasts>(id).list);
    let left: Vec<Toast> = all.into_iter().filter(|t| t.until > now).collect();
    if let Some(first) = left.iter().map(|t| t.until).reduce(f64::min) {
        ui.wake_at(first);
        ui.float("toasts", Level::Toast, Place::Window, false, |ui| {
            col()
                .cover()
                .justify(Justify::End)
                .align(Align::Center)
                .gap(8.0)
                .pads(0.0, 0.0, 0.0, 60.0)
                .show(ui, |ui| {
                    for t in &left {
                        show_toast(ui, t);
                    }
                });
        });
    }
    let kept = &mut ui.memory::<Toasts>(id).list;
    // A toast made while these were drawn stays behind them.
    let newer = std::mem::replace(kept, left);
    kept.extend(newer);
}

fn show_toast(ui: &mut Ui, t: &Toast) {
    let rise = Transition::slide(0.0, 24.0, 160.0);
    let el = row()
        .gap(10.0)
        .pads(16.0, 12.0, 18.0, 12.0)
        .fill(theme::raise_2())
        .edge_top(theme::line(), theme::plate_edge());
    let el = el
        .key(t.serial)
        .glide(theme::SLIDE)
        .enter(rise)
        .exit(Transition::fade(120.0));
    el.show(ui, |ui| {
        if let Some(i) = t.icon {
            icon(i, 18.0).show(ui);
        }
        text(&t.words, theme::BODY).show(ui);
    });
}
