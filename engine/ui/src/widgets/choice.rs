//! Picking one of a few things, and on or off.

use super::basic::icon;
use super::button::icon_button;
use super::text::{line, number, text};
use crate::color::Color;
use crate::draw::Icon;
use crate::geom::{Corners, rect};
use crate::icons;
use crate::input::{Cue, NamedKey};
use crate::theme;
use crate::ui::Ui;
use crate::ui::id::Id;
use crate::ui::layout::{Align, Layoutable, Len};
use crate::ui::node::{El, Widget, block, col, row};
use std::panic::Location;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Words,
    Nav,
    Segments,
}

/// A row of words of which one is chosen. Left and Right move the choice while one of them
/// has the focus; Tab goes past the group.
pub struct Tabs<'a, T> {
    el: El,
    value: &'a mut T,
    options: &'a [(T, &'a str)],
    counts: &'a [u32],
    icons: &'a [Icon],
    look: Look,
    small: bool,
    wide: bool,
    disabled: bool,
    off: &'a [bool],
}

/// Tabs inside a screen: `tabs(&mut filter, &[(All, "All"), (Mine, "Mine")]).show(ui)`.
pub fn tabs<'a, T>(value: &'a mut T, options: &'a [(T, &'a str)]) -> Tabs<'a, T> {
    Tabs {
        el: row().gap(22.0).rigid(),
        value,
        options,
        counts: &[],
        icons: &[],
        look: Look::Words,
        small: false,
        wide: false,
        disabled: false,
        off: &[],
    }
}

/// The screens in the top bar: buttons that touch, inside one cut outline.
pub fn nav_tabs<'a, T>(value: &'a mut T, options: &'a [(T, &'a str)]) -> Tabs<'a, T> {
    let el = row()
        .gap(2.0)
        .height(theme::NAV_H)
        .align(Align::Stretch)
        .cut(theme::cut_button())
        .clip()
        .rigid();
    Tabs {
        el,
        look: Look::Nav,
        ..tabs(value, options)
    }
}

/// A switch with a few cells: values of one setting.
pub fn segmented<'a, T>(value: &'a mut T, options: &'a [(T, &'a str)]) -> Tabs<'a, T> {
    let el = row()
        .fill(theme::row())
        .height(theme::SEG_H)
        .align(Align::Stretch)
        .rigid();
    Tabs {
        el,
        look: Look::Segments,
        ..tabs(value, options)
    }
}

impl<T> Widget for Tabs<'_, T> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<'a, T: PartialEq + Copy> Tabs<'a, T> {
    /// A small number after each word. In the navigation 0 is none.
    pub fn counts(mut self, counts: &'a [u32]) -> Self {
        self.counts = counts;
        self
    }
    /// One before each word.
    pub fn icons(mut self, icons: &'a [Icon]) -> Self {
        self.icons = icons;
        self
    }
    /// Segments for a row of the settings desk.
    pub fn small(mut self) -> Self {
        self.small = true;
        self.el = self.el.height(super::desk::SMALL_H);
        self
    }
    /// Cells of one width across the whole group, each with its icon over its word: a long
    /// word has the cell to itself.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self.el = self.el.height(theme::WIDE_H);
        self
    }
    pub fn disabled(mut self, yes: bool) -> Self {
        self.disabled = yes;
        self
    }

    /// Which cells cannot be chosen now, by their place.
    pub fn off(mut self, off: &'a [bool]) -> Self {
        self.off = off;
        self
    }

    /// Returns true when the choice changed.
    #[track_caller]
    pub fn show(self, ui: &mut Ui) -> bool {
        let Tabs {
            el,
            value,
            options,
            counts,
            icons,
            look,
            small,
            wide,
            disabled,
            off,
        } = self;
        let group = el.resolve_id(ui, Location::caller());
        let at = options.iter().position(|o| o.0 == *value);
        let mut next = at;
        el.id(group).show(ui, |ui| {
            let cell_id = |i: usize| group.child(i);
            if let Some(i) = at.filter(|_| !disabled) {
                let to = step_by_keys(ui, cell_id(i), i, options.len());
                next = Some(if off.get(to) == Some(&true) { i } else { to });
            }
            for (i, (_, word)) in options.iter().enumerate() {
                let (count, icon) = (counts.get(i).copied(), icons.get(i).copied());
                let state = CellState {
                    on: at == Some(i),
                    disabled: disabled || (at != Some(i) && off.get(i) == Some(&true)),
                    small,
                    wide,
                    count,
                    icon,
                };
                if cell(ui, look, group, cell_id(i), word, state) {
                    next = Some(i);
                }
                if look == Look::Segments && ui.peek(cell_id(i)).hovered {
                    ui.rest_on(cell_id(i), i);
                }
            }
            if next != at
                && let Some(i) = next
            {
                ui.cue(Cue::Tab);
                ui.set_focus_quietly(Some(cell_id(i)));
            }
        });
        if next == at {
            return false;
        }
        if let Some(i) = next {
            *value = options[i].0;
        }
        ui.again = true;
        true
    }
}

/// Left and Right, while the chosen cell has the focus.
pub(super) fn step_by_keys(ui: &mut Ui, id: Id, at: usize, count: usize) -> usize {
    if !ui.has_keys(id) {
        return at;
    }
    let mut to = at;
    ui.take_key(|k| {
        to = match () {
            () if k.is(NamedKey::ArrowLeft) && at > 0 => at - 1,
            () if k.is(NamedKey::ArrowRight) && at + 1 < count => at + 1,
            () => return false,
        };
        true
    });
    to
}

struct CellState {
    on: bool,
    disabled: bool,
    small: bool,
    wide: bool,
    count: Option<u32>,
    icon: Option<Icon>,
}

fn cell(ui: &mut Ui, look: Look, group: Id, id: Id, word: &str, s: CellState) -> bool {
    let r = ui.peek(id);
    let ink = match (look, s.on) {
        _ if s.disabled => theme::fg_off(),
        (Look::Segments, true) => theme::on_signal(),
        (_, true) => theme::signal(),
        _ if r.pressed => theme::fg_dim(),
        _ if r.hovered => theme::fg(),
        (Look::Words, _) => theme::fg_faint(),
        _ => theme::fg_dim(),
    };
    let ink = ui.animate_color(id.child("ink"), ink, theme::HOVER);
    let mut el = if s.wide { col() } else { row() }.id(id).center().gap(8.0);
    el = match look {
        Look::Words => el.pads(0.0, 6.0, 0.0, 6.0).gap(6.0),
        Look::Nav => {
            let rest = if s.on {
                theme::row_hover()
            } else {
                theme::row()
            };
            el.pads(17.0, 0.0, 20.0, 0.0)
                .gap(10.0)
                .fill(rest)
                .hover_fill(theme::row_hover())
                .inner_ring()
        }
        Look::Segments if s.on || s.disabled => el.pad_x(if s.small { 10.0 } else { 14.0 }),
        Look::Segments => el
            .pad_x(if s.small { 10.0 } else { 14.0 })
            .hover_fill(theme::row_hover()),
    };
    // Only the chosen cell can have the focus: the group is one stop for Tab.
    el = match (s.disabled, s.on) {
        (true, _) => el,
        (_, true) => el.clickable(),
        _ => el.clickable_only(),
    };
    if s.wide {
        el = el.pad_x(4.0).gap(4.0).expand(1.0);
    }
    let mark = |ui: &mut Ui| match look {
        _ if !s.on || s.disabled => {}
        Look::Words => bar(ui, group, 0.0, 0.0),
        Look::Nav => bar(ui, group, 0.0, 0.0),
        Look::Segments => {
            block()
                .cover()
                .fill(theme::signal())
                .shared(group, theme::SLIDE)
                .leaf(ui);
        }
    };
    let style = match look {
        Look::Nav => theme::TAB,
        Look::Words => theme::BUTTON,
        Look::Segments => theme::BUTTON.size(if s.wide || s.small { 13.5 } else { 14.5 }),
    };
    el.show(ui, |ui| {
        mark(ui);
        if let Some(i) = s.icon {
            icon(i, 18.0)
                .color(if s.on || r.hovered {
                    ink
                } else {
                    theme::fg_faint()
                })
                .show(ui);
        }
        line(word, style).color(ink).show(ui);
        match (look, s.count) {
            (_, None) | (Look::Nav, Some(0)) => {}
            (Look::Nav, Some(n)) => count_plate(ui, n, s.wide),
            (_, Some(n)) => {
                _ = number(n, theme::CELL_SMALL)
                    .color(theme::fg_faint())
                    .show(ui)
            }
        }
    })
    .clicked
}

/// So many new things behind a word of the navigation. In a wide cell it stands in the corner.
fn count_plate(ui: &mut Ui, n: u32, wide: bool) {
    let el = if wide {
        row().inset(Len::Auto, 6.0, 6.0, Len::Auto)
    } else {
        row()
    };
    el.height(17.0)
        .min_width(17.0)
        .pad_x(4.0)
        .center()
        .rigid()
        .fill(theme::signal())
        .show(ui, |ui| {
            number(n.min(99), theme::CELL_SMALL.size(11.5).weight(600.0))
                .color(theme::on_signal())
                .show(ui);
        });
}

/// The white bar under the chosen word. It slides over from the last one.
fn bar(ui: &mut Ui, group: Id, side: f32, bottom: f32) {
    block()
        .inset(side, Len::Auto, side, bottom)
        .height(3.0)
        .fill(theme::signal())
        .shared(group, theme::SLIDE)
        .leaf(ui);
}

/// On or off. Returns true when it changed.
#[track_caller]
pub fn toggle(ui: &mut Ui, on: &mut bool) -> bool {
    toggle_if(ui, on, true)
}

#[track_caller]
pub fn toggle_if(ui: &mut Ui, on: &mut bool, enabled: bool) -> bool {
    toggle_at(ui, on, enabled, 1.0)
}

/// `k` times the usual size.
#[track_caller]
pub(super) fn toggle_at(ui: &mut Ui, on: &mut bool, enabled: bool, k: f32) -> bool {
    let el = block().size(44.0 * k, 24.0 * k).rigid().round(12.0 * k);
    let id = el.resolve_id(ui, Location::caller());
    let at = ui.animate_move(id.child("knob"), f32::from(*on), theme::FOCUS);
    let (track, knob) = match (enabled, *on) {
        (false, _) => (theme::raise_3(), theme::fg_off()),
        (_, true) => (theme::signal(), theme::on_signal()),
        _ => (theme::ink_400(), theme::ink_800()),
    };
    let track = ui.animate_color(id.child("track"), track, theme::FOCUS);
    let knob = ui.animate_color(id.child("knob ink"), knob, theme::FOCUS);
    let r = ui.canvas(el.id(id).clickable(), |p, size| {
        p.shape(size.to_rect(), Corners::round(12.0 * k), track, None);
        p.shape(
            rect((3.0 + 20.0 * at) * k, 3.0 * k, 18.0 * k, 18.0 * k),
            Corners::round(9.0 * k),
            knob,
            None,
        );
    });
    let to = ui.takes_sideways(r.id).filter(|to| to != on);
    if !r.clicked && to.is_none() {
        return false;
    }
    if !enabled {
        ui.cue(Cue::Deny);
        return false;
    }
    *on = !*on;
    ui.cue(if *on { Cue::Select } else { Cue::Off });
    true
}

/// One of a few options between two chevrons. Left and Right change it.
#[track_caller]
pub fn stepper<T: PartialEq + Copy>(
    ui: &mut Ui,
    el: El,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let at = options.iter().position(|o| o.0 == *value).unwrap_or(0);
    let mut to = step_by_keys(ui, id, at, options.len());
    let el = el
        .id(id)
        .height(theme::SEG_H)
        .fill(theme::row())
        .align(Align::Center)
        .focusable()
        .hoverable();
    el.show(ui, |ui| {
        let side = |ui: &mut Ui, i, key: &str, on: bool| {
            icon_button(i, "")
                .key(key)
                .size(32.0, theme::SEG_H)
                .disabled(!on, "")
                .with(|e| e.no_focus())
                .show(ui)
                .clicked
        };
        if side(ui, icons::LEFT, "less", at > 0) {
            to = at - 1;
        }
        let word = options.get(at).map_or("", |o| o.1);
        text(word, theme::BUTTON.size(14.5))
            .center()
            .grow(1.0)
            .show(ui);
        if side(ui, icons::RIGHT, "more", at + 1 < options.len()) {
            to = at + 1;
        }
    });
    if to == at {
        return false;
    }
    *value = options[to].0;
    ui.cue(Cue::Tab);
    ui.again = true;
    true
}

/// A box with a check, for picking several things from a list.
#[track_caller]
pub fn check_box(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    let el = row().gap(10.0).pad_y(6.0).clickable();
    let r = el.show(ui, |ui| {
        let (fill, ink) = if *on {
            (theme::signal(), theme::on_signal())
        } else {
            (theme::row_hover(), Color::TRANSPARENT)
        };
        row()
            .size(20.0, 20.0)
            .center()
            .rigid()
            .fill(fill)
            .show(ui, |ui| {
                icon(icons::CHECK, 14.0).color(ink).show(ui);
            });
        line(label, theme::BODY).show(ui);
    });
    if r.clicked {
        *on = !*on;
        ui.cue(if *on { Cue::Select } else { Cue::Off });
    }
    r.clicked
}
