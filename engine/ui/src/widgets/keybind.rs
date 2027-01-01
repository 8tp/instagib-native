//! Catching a key or mouse button for a bind.

use super::basic::{icon, keycap};
use super::text::line;
use crate::icons;
use crate::input::{Code, Cue, MouseButton, NamedKey};
use crate::theme;
use crate::ui::Ui;
use crate::ui::id::Id;
use crate::ui::layout::Layoutable;
use crate::ui::node::{El, Widget, row};
use std::panic::Location;

/// What an action is bound to. Keys go by their place on the keyboard, not by their letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bind {
    Key(Code),
    Mouse(MouseButton),
}

impl Bind {
    /// The name on the cap, for a US keyboard.
    pub fn name(self) -> String {
        match self {
            Bind::Mouse(MouseButton::Left) => "Mouse 1".into(),
            Bind::Mouse(MouseButton::Right) => "Mouse 2".into(),
            Bind::Mouse(MouseButton::Middle) => "Mouse 3".into(),
            Bind::Mouse(MouseButton::Other(n)) => format!("Mouse {}", n.max(4)),
            Bind::Key(code) => key_name(code),
        }
    }
}

fn key_name(code: Code) -> String {
    let word = code.to_string();
    let fixed = match word.as_str() {
        "Escape" => "Esc",
        "Backquote" => "`",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "ShiftLeft" => "L Shift",
        "ShiftRight" => "R Shift",
        "ControlLeft" => "L Ctrl",
        "ControlRight" => "R Ctrl",
        "AltLeft" => "L Alt",
        "AltRight" => "R Alt",
        "CapsLock" => "Caps",
        w => w
            .trim_start_matches("Key")
            .trim_start_matches("Digit")
            .trim_start_matches("Arrow"),
    };
    fixed.to_owned()
}

#[derive(Default)]
struct Listening(bool);

/// Shows a bind and, once pressed, waits for the next key or button. Escape keeps the old
/// bind, Delete clears it. `taken` may name what else uses it. Returns true when it changed.
#[track_caller]
pub fn key_field(ui: &mut Ui, el: El, bind: &mut Option<Bind>, taken: Option<&str>) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let (still, heard) = listen(ui, id);
    let mut shell = row()
        .height(theme::SEG_H)
        .min_width(150.0)
        .pad_x(10.0)
        .gap(10.0)
        .rigid();
    shell.style.merge_size(&el.style);
    let (fill, edge) = if still {
        (theme::field_focus(), theme::signal())
    } else {
        (theme::field(), theme::seam_strong())
    };
    let mut shell = shell
        .id(id)
        .fill(fill)
        .hover_fill(theme::field_focus())
        .edge_bottom(if still { 2.0 } else { 1.0 }, edge);
    shell = shell.clickable();
    if still {
        // Every key belongs to the field now, Enter and Space too.
        shell = shell.typing().quiet_focus();
        shell.flags.click = false;
    }
    let (press, none) = (
        ui.either("Press a key", "キーを押してください"),
        ui.either("Not set", "未設定"),
    );
    let r = shell.show(ui, |ui| match (still, *bind) {
        (true, _) => _ = line(press, theme::LABEL).color(theme::fg_dim()).show(ui),
        (_, None) => _ = line(none, theme::LABEL).color(theme::fg_off()).show(ui),
        (_, Some(b)) => {
            keycap(ui, &b.name());
            if let Some(other) = taken {
                line(other, theme::LABEL).color(theme::hot()).show(ui);
            }
        }
    });
    settle(ui, id, r.clicked, still, heard, bind)
}

/// The same for a row of the settings desk: a cap, and a plus where nothing is set.
#[track_caller]
pub fn key_cap(ui: &mut Ui, el: El, bind: &mut Option<Bind>) -> bool {
    let id = el.resolve_id(ui, Location::caller());
    let (still, heard) = listen(ui, id);
    let mut shell = el
        .id(id)
        .height(26.0)
        .min_width(38.0)
        .pad_x(10.0)
        .center()
        .rigid();
    shell = shell
        .fill(if still {
            theme::field_focus()
        } else {
            theme::keycap()
        })
        .hover_fill(theme::row_pressed());
    if still {
        shell = shell
            .edge_bottom(2.0, theme::signal())
            .typing()
            .quiet_focus();
    } else {
        shell = shell.clickable();
    }
    let press = ui.either("Press a key", "キーを押す");
    let r = shell.show(ui, |ui| match (still, *bind) {
        (true, _) => {
            _ = line(press, theme::LABEL.size(13.0))
                .color(theme::fg_dim())
                .show(ui)
        }
        (_, None) => _ = icon(icons::PLUS, 12.0).color(theme::fg_faint()).show(ui),
        (_, Some(b)) => _ = line(&b.name().to_uppercase(), theme::KEYCAP_TEXT.size(12.0)).show(ui),
    });
    settle(ui, id, r.clicked, still, heard, bind)
}

/// Whether the field still waits, and what it heard. For a cap of one's own, with `settle` after it.
pub fn listen(ui: &mut Ui, id: Id) -> (bool, Option<Heard>) {
    if !ui.memory::<Listening>(id).0 || ui.focus != Some(id) {
        return (false, None);
    }
    let heard = hear(ui);
    (heard.is_none(), heard)
}

pub fn settle(
    ui: &mut Ui,
    id: Id,
    clicked: bool,
    still: bool,
    heard: Option<Heard>,
    bind: &mut Option<Bind>,
) -> bool {
    if clicked && heard.is_none() && !still {
        ui.memory::<Listening>(id).0 = true;
        ui.set_focus_quietly(Some(id));
        ui.cue(Cue::Select);
        ui.again = true;
        return false;
    }
    ui.memory::<Listening>(id).0 = still;
    let Some(new) = heard else { return false };
    ui.key_was_used = true;
    ui.again = true;
    match new {
        Heard::Keep => false,
        Heard::Clear => bind.take().is_some(),
        Heard::Set(b) => {
            ui.cue(Cue::Saved);
            bind.replace(b) != Some(b)
        }
    }
}

pub enum Heard {
    Set(Bind),
    Clear,
    Keep,
}

fn hear(ui: &mut Ui) -> Option<Heard> {
    if let Some(k) = ui.moment.key.take() {
        return Some(match () {
            () if k.is(NamedKey::Escape) => Heard::Keep,
            () if k.is(NamedKey::Delete) || k.is(NamedKey::Backspace) => Heard::Clear,
            () => Heard::Set(Bind::Key(k.code)),
        });
    }
    ui.moment.text = None;
    let button = ui.moment.pressed_button.take()?;
    // The release of this press must not count as a click on whatever is under it.
    ui.pointer.press = None;
    Some(Heard::Set(Bind::Mouse(button)))
}
