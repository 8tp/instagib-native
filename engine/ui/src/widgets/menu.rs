//! Dropdowns and the searchable picker.

use super::basic::{icon, note};
use super::field::field;
use super::float::popover;
use super::list::list;
use super::text::line;
use crate::icons;
use crate::input::{Cue, NamedKey};
use crate::theme;
use crate::ui::id::Id;
use crate::ui::layout::{Layoutable, Track};
use crate::ui::node::{El, Widget, block, col, grid, row};
use crate::ui::{Side, Ui};
use std::panic::Location;

#[derive(Default)]
struct Menu {
    open: bool,
    query: String,
    at: usize,
}

/// The closed control: the current value and a chevron.
fn door(ui: &mut Ui, el: El, id: Id, label: &str, open: bool) -> bool {
    let fill = if open {
        theme::field_focus()
    } else {
        theme::field()
    };
    let el = el
        .id(id)
        .fill(fill)
        .hover_fill(theme::field_focus())
        .press_fill(theme::row_on())
        .clickable();
    let r = el
        .edge_bottom(theme::line(), theme::seam_strong())
        .show(ui, |ui| {
            line(label, theme::BODY.size(15.5)).expand(1.0).show(ui);
            icon(icons::DOWN, 14.0).color(theme::fg_dim()).show(ui);
        });
    r.clicked
}

fn door_box() -> El {
    row()
        .height(theme::CONTROL_H)
        .pads(14.0, 0.0, 12.0, 0.0)
        .gap(10.0)
}

/// One of up to a dozen options, opened in a list. Returns true when the choice changed.
#[track_caller]
pub fn dropdown<T: PartialEq + Copy>(
    ui: &mut Ui,
    el: El,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let mut shell = door_box();
    shell.style.merge_size(&el.style);
    let mut open = ui.memory::<Menu>(id).open;
    let at = options.iter().position(|o| o.0 == *value);
    let label = at.map_or("", |i| options[i].1);
    if door(ui, shell, id, label, open) {
        open = !open;
        ui.cue(Cue::Select);
    }
    let was_open = ui.memory::<Menu>(id).open;
    let mut chosen = None;
    popover(ui, &mut open, id, Side::Below, |ui| {
        chosen = option_list(ui, id, at, options, !was_open)
    });
    if chosen.is_some() {
        open = false;
        ui.again = true;
    }
    ui.memory::<Menu>(id).open = open;
    let Some(i) = chosen.filter(|i| Some(*i) != at) else {
        return false;
    };
    *value = options[i].0;
    ui.cue(Cue::Select);
    true
}

fn option_list<T>(
    ui: &mut Ui,
    id: Id,
    at: Option<usize>,
    options: &[(T, &str)],
    opening: bool,
) -> Option<usize> {
    let choice = |i: usize| id.child(("choice", i));
    if opening {
        ui.set_focus_quietly(Some(choice(at.unwrap_or(0))));
    }
    let width = ui.peek(id).rect.w;
    let mut chosen = None;
    col()
        .min_width(width - 12.0)
        .max_height(360.0)
        .scroll_y()
        .show(ui, |ui| {
            for (i, (_, word)) in options.iter().enumerate() {
                if option_row(ui, choice(i), word, at == Some(i)) {
                    chosen = Some(i);
                }
                ui.rest_on(choice(i), i);
            }
        });
    chosen
}

/// More than this are searched, not looked through.
const LOOKED_THROUGH: usize = 12;

/// All the options of a control with the id `id`, below it, once `press` opened them; many can be
/// searched. The place of the one that was chosen.
pub fn all_options<T>(
    ui: &mut Ui,
    id: Id,
    at: Option<usize>,
    options: &[(T, &str)],
    press: bool,
) -> Option<usize> {
    let mut menu = std::mem::take(ui.memory::<Menu>(id));
    let opening = press && !menu.open;
    if press {
        menu.open = !menu.open;
        ui.cue(Cue::Select);
    }
    let (mut open, mut chosen) = (menu.open, None);
    popover(ui, &mut open, id, Side::Below, |ui| {
        if options.len() <= LOOKED_THROUGH {
            chosen = option_list(ui, id, at, options, opening);
            return;
        }
        let query = id.child("query");
        if opening {
            (menu.query, menu.at) = (String::new(), 0);
            ui.set_focus_quietly(Some(query));
        }
        let names: Vec<&str> = options.iter().map(|o| o.1).collect();
        chosen = search_list(ui, &mut menu, query, &names, at, 260.0);
    });
    menu.open = open && chosen.is_none();
    ui.again |= chosen.is_some();
    *ui.memory::<Menu>(id) = menu;
    chosen
}

/// How large the pictures of the choices are, and how many stand side by side.
const PICTURE: [f32; 2] = [132.0, 74.0];
const PICTURES: usize = 5;

/// The same with a picture for each: what they are is seen, not read.
pub(super) fn all_pictures<T>(
    ui: &mut Ui,
    id: Id,
    at: Option<usize>,
    options: &[(T, &str)],
    press: bool,
    draw: &mut dyn FnMut(&mut Ui, usize),
) -> Option<usize> {
    let mut open = ui.memory::<Menu>(id).open;
    let opening = press && !open;
    if press {
        open = !open;
        ui.cue(Cue::Select);
    }
    let choice = |i: usize| id.child(("choice", i));
    let mut chosen = None;
    popover(ui, &mut open, id, Side::Above, |ui| {
        if opening {
            ui.set_focus_quietly(Some(choice(at.unwrap_or(0))));
        }
        let el = grid(&[Track::Px(PICTURE[0]); PICTURES]).gaps(8.0, 8.0);
        el.pad(6.0).show(ui, |ui| {
            for (i, (_, word)) in options.iter().enumerate() {
                if picture_cell(ui, choice(i), word, at == Some(i), |ui| draw(ui, i)) {
                    chosen = Some(i);
                }
                ui.rest_on(choice(i), i);
            }
        });
    });
    ui.memory::<Menu>(id).open = open && chosen.is_none();
    ui.again |= chosen.is_some();
    chosen
}

fn picture_cell(
    ui: &mut Ui,
    id: Id,
    word: &str,
    on: bool,
    picture: impl FnOnce(&mut Ui),
) -> bool {
    let (fill, ink) = if on {
        (theme::signal(), theme::on_signal())
    } else {
        (theme::row(), theme::fg_dim())
    };
    let hover = if on { fill } else { theme::row_hover() };
    let el = col().id(id).fill(fill).hover_fill(hover).clickable();
    let el = if on {
        el.border(2.0, theme::signal())
    } else {
        el
    };
    el.show(ui, |ui| {
        block().height(PICTURE[1]).show(ui, picture);
        row().height(26.0).pad_x(8.0).show(ui, |ui| {
            line(word, theme::LABEL_BOLD.size(13.0)).color(ink).show(ui);
        });
    })
    .clicked
}

fn option_row(ui: &mut Ui, id: Id, word: &str, on: bool) -> bool {
    let el = row()
        .id(id)
        .height(36.0)
        .rigid()
        .pads(10.0, 0.0, 12.0, 0.0)
        .gap(10.0);
    let el = el
        .hover_fill(theme::row_hover())
        .press_fill(theme::row_pressed())
        .clickable()
        .inner_ring();
    el.show(ui, |ui| {
        row().width(16.0).rigid().show(ui, |ui| {
            if on {
                icon(icons::CHECK, 16.0).show(ui);
            }
        });
        let (style, ink) = if on {
            (theme::BODY_BOLD, theme::signal())
        } else {
            (theme::BODY, theme::fg())
        };
        line(word, style).color(ink).show(ui);
    })
    .clicked
}

/// One of many things, found by typing: countries, scenarios, games. Shows any number of
/// options at the same cost. Returns true when the choice changed.
#[track_caller]
pub fn picker(
    ui: &mut Ui,
    el: El,
    value: &mut Option<usize>,
    names: &[&str],
    placeholder: &str,
) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let mut shell = door_box();
    shell.style.merge_size(&el.style);
    let mut menu = std::mem::take(ui.memory::<Menu>(id));
    let was_open = menu.open;
    let label = value
        .and_then(|i| names.get(i))
        .copied()
        .unwrap_or(placeholder);
    if door(ui, shell, id, label, menu.open) {
        menu.open = !menu.open;
        ui.cue(Cue::Select);
    }
    let width = ui.peek(id).rect.w.max(272.0) - 12.0;
    let mut chosen = None;
    let mut open = menu.open;
    popover(ui, &mut open, id, Side::Below, |ui| {
        let query = id.child("query");
        if !was_open {
            (menu.query, menu.at) = (String::new(), 0);
            ui.set_focus_quietly(Some(query));
        }
        chosen = search_list(ui, &mut menu, query, names, *value, width);
    });
    menu.open = open && chosen.is_none();
    ui.again |= chosen.is_some();
    *ui.memory::<Menu>(id) = menu;
    if chosen.is_none() || chosen == *value {
        return false;
    }
    *value = chosen;
    ui.cue(Cue::Select);
    true
}

fn search_list(
    ui: &mut Ui,
    menu: &mut Menu,
    query: Id,
    names: &[&str],
    now: Option<usize>,
    width: f32,
) -> Option<usize> {
    let shown = matches(names, &menu.query);
    let last = shown.len().saturating_sub(1);
    let mut moved = false;
    ui.take_key(|k| {
        let to = match () {
            () if k.is(NamedKey::ArrowDown) => (menu.at + 1).min(last),
            () if k.is(NamedKey::ArrowUp) => menu.at.saturating_sub(1),
            () => return false,
        };
        (menu.at, moved) = (to, true);
        true
    });
    let mut chosen = None;
    col().width(width).gap(6.0).show(ui, |ui| {
        let f = field(&mut menu.query)
            .id(query)
            .icon(icons::SEARCH)
            .height(40.0)
            .show(ui);
        if f.changed {
            menu.at = 0;
            moved = true;
        }
        if f.submitted {
            chosen = shown.get(menu.at).copied();
        }
        if shown.is_empty() {
            let none = ui.either("Nothing matches", "一致するものがありません");
            note(ui, none, None);
        }
        let rows = list(shown.len(), 36.0)
            .cursor(menu.at, moved)
            .max_height(324.0)
            .show(ui, |ui, i| {
                let on = now == Some(shown[i]);
                let ink = if on { theme::signal() } else { theme::fg() };
                line(
                    names[shown[i]],
                    if on { theme::BODY_BOLD } else { theme::BODY },
                )
                .color(ink)
                .show(ui);
            });
        if let Some(i) = rows.clicked {
            chosen = Some(shown[i]);
        }
    });
    chosen
}

/// Names that contain the query, ignoring case; those that start with it come first.
fn matches(names: &[&str], query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    let mut out: Vec<(bool, usize)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let n = n.to_lowercase();
            n.contains(&q).then(|| (!n.starts_with(&q), i))
        })
        .collect();
    out.sort();
    out.into_iter().map(|m| m.1).collect()
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn a_search_puts_names_that_start_with_it_first() {
        let names = ["Microflex", "Flex", "Tile Frenzy", "flextrack"];
        assert_eq!(matches(&names, "flex"), [1, 3, 0]);
        assert_eq!(matches(&names, "").len(), 4);
    }
}
