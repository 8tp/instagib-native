//! Buttons.

use super::basic::{icon, keycap_on, spring, sweep_line};
use super::float::hint;
use super::text::{line, text};
use crate::color::Color;
use crate::draw::Icon;
use crate::geom::Corners;
use crate::input::{Cue, Cursor};
use crate::pad;
use crate::theme;
use crate::ui::Ui;
use crate::ui::layout::{Justify, Layoutable, Len};
use crate::ui::node::{El, Widget, block, row};
use crate::ui::respond::Response;
use std::panic::Location;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    Primary,
    Hot,
    Quiet,
}

/// `button("Start").primary().big().keycap("Enter").show(ui).clicked`
pub struct Button<'a> {
    el: El,
    label: &'a str,
    icon: Option<Icon>,
    after: Option<Icon>,
    /// A square, filled or hollow, and a word after the label.
    counts: Option<(bool, &'a str)>,
    spread: bool,
    keycap: Option<&'a str>,
    look: Look,
    big: bool,
    selected: bool,
    disabled: bool,
    why: &'a str,
    loading: bool,
    cue: Cue,
}

pub fn button(label: &str) -> Button<'_> {
    Button {
        el: row().center().rigid(),
        label,
        icon: None,
        after: None,
        counts: None,
        spread: false,
        keycap: None,
        look: Look::Plain,
        big: false,
        selected: false,
        disabled: false,
        why: "",
        loading: false,
        cue: Cue::Select,
    }
}

/// A square button that shows only an icon. `name` appears as its tooltip.
pub fn icon_button(icon: Icon, name: &str) -> Button<'_> {
    let mut b = button("").icon(icon).quiet();
    b.why = name;
    b
}

impl Widget for Button<'_> {
    fn el_mut(&mut self) -> &mut El {
        &mut self.el
    }
}

impl<'a> Button<'a> {
    /// White and cut. One per screen.
    pub fn primary(mut self) -> Self {
        self.look = Look::Primary;
        self
    }
    /// For the button that really deletes something.
    pub fn hot(mut self) -> Self {
        self.look = Look::Hot;
        self
    }
    /// Only the word.
    pub fn quiet(mut self) -> Self {
        self.look = Look::Quiet;
        self
    }
    pub fn big(mut self) -> Self {
        self.big = true;
        self
    }
    pub fn icon(mut self, i: Icon) -> Self {
        self.icon = Some(i);
        self
    }
    /// An icon after the words, such as a chevron.
    pub fn after(mut self, i: Icon) -> Self {
        self.after = Some(i);
        self
    }
    /// A small word after the label with a square before it, filled for yes: whether a run counts.
    pub fn counts(mut self, yes: bool, word: &'a str) -> Self {
        self.counts = Some((yes, word));
        self
    }
    /// The words at the left end, what follows them at the right: a wide button in a menu.
    pub fn spread(mut self) -> Self {
        self.spread = true;
        self
    }
    /// Shows the key that does the same. Handling the key is up to the screen.
    pub fn keycap(mut self, key: &'a str) -> Self {
        self.keycap = Some(key).filter(|k| !k.is_empty());
        self
    }
    pub fn selected(mut self, yes: bool) -> Self {
        self.selected = yes;
        self
    }
    /// Stays in place but does nothing. `why` tells the player, in one line.
    pub fn disabled(mut self, yes: bool, why: &'a str) -> Self {
        if yes {
            (self.disabled, self.why) = (true, why);
        }
        self
    }
    pub fn loading(mut self, yes: bool) -> Self {
        self.loading = yes;
        self
    }
    pub fn cue(mut self, c: Cue) -> Self {
        self.cue = c;
        self
    }

    fn ink(&self, hovered: bool) -> Color {
        match self.look {
            Look::Primary if self.disabled => theme::ink_600(),
            _ if self.disabled => theme::fg_off(),
            Look::Primary => theme::on_signal(),
            Look::Hot => theme::ON_HOT,
            Look::Quiet if !hovered && !self.selected => theme::fg_dim(),
            _ => theme::fg(),
        }
    }

    /// The box: size, fill for each state, corners.
    fn dress(&mut self) {
        let only_icon = self.label.is_empty();
        let height = if self.big {
            theme::BUTTON_BIG_H
        } else {
            theme::CONTROL_H
        };
        let pads = match (self.big, self.look, only_icon) {
            (_, _, true) => (0.0, 0.0),
            (_, Look::Quiet, _) => (6.0, 6.0),
            (true, ..) => (34.0, 30.0),
            _ => (18.0, 18.0),
        };
        let (rest, hover, press) = match self.look {
            Look::Primary if self.disabled => {
                (theme::ink_400(), theme::ink_400(), theme::ink_400())
            }
            Look::Quiet if self.disabled => {
                (Color::TRANSPARENT, Color::TRANSPARENT, Color::TRANSPARENT)
            }
            _ if self.disabled => (theme::disabled(), theme::disabled(), theme::disabled()),
            Look::Primary => (
                theme::signal(),
                theme::signal_hover(),
                theme::signal_pressed(),
            ),
            Look::Hot => (theme::HOT, theme::HOT.fade(0.88), theme::HOT.fade(0.8)),
            Look::Quiet => (theme::row().alpha(0.0), theme::row(), theme::row_hover()),
            Look::Plain if self.selected => {
                (theme::row_on(), theme::row_pressed(), theme::row_pressed())
            }
            Look::Plain => (theme::row_hover(), theme::row_on(), theme::row_pressed()),
        };
        let corners = match self.look {
            Look::Primary if self.big => Corners::cut_tl(theme::cut_button_big()),
            Look::Primary => Corners::cut_tl(theme::cut_button()),
            _ => Corners::SQUARE,
        };
        let side = if only_icon { 36.0 } else { height };
        self.style_with(|e| {
            let e = e
                .fill(rest)
                .hover_fill(hover)
                .press_fill(press)
                .corners(corners)
                .min_width(36.0);
            let e = if e.style.size[1] == Len::Auto {
                e.height(side)
            } else {
                e
            };
            // Set through `with`, they stand: three buttons in a narrow row need less.
            let e = if e.style.pad == [0.0; 4] {
                e.pads(pads.0, 0.0, pads.1, 0.0)
            } else {
                e
            };
            e.clickable()
        });
        if matches!(self.look, Look::Primary | Look::Hot) && !self.disabled {
            self.style_with(El::inner_ring);
        }
        if self.disabled {
            self.style_with(|e| e.cursor(Cursor::Forbidden));
        }
    }

    fn style_with(&mut self, f: impl FnOnce(El) -> El) {
        let e = &mut self.el;
        *e = f(std::mem::replace(e, row()));
    }

    #[track_caller]
    pub fn show(mut self, ui: &mut Ui) -> Response {
        self.dress();
        let el = std::mem::replace(&mut self.el, row());
        let id = el.resolve_id(ui, Location::caller());
        let state = ui.peek(id);
        let ink = self.ink(state.hovered);
        let sunk = if state.pressed && !self.disabled {
            1.0
        } else {
            0.0
        };
        let mut r = el.id(id).show(ui, |ui| self.contents(ui, ink, sunk));
        if r.clicked {
            ui.cue(if self.disabled { Cue::Deny } else { self.cue });
        }
        if self.disabled || self.loading {
            r.clicked = false;
        }
        if !self.why.is_empty() {
            hint(ui, &r, self.why);
        }
        r
    }

    fn contents(&self, ui: &mut Ui, ink: Color, sunk: f32) {
        let (gap, justify) = match (self.spread, self.big) {
            (true, _) => (12.0, Justify::Start),
            (_, big) => (
                if big { 18.0 } else { 10.0 },
                if self.keycap.is_some() {
                    Justify::Between
                } else {
                    Justify::Center
                },
            ),
        };
        // In a menu the word is what is read; the icons beside it are fainter.
        let soft = self.spread && matches!(self.look, Look::Plain | Look::Quiet) && !self.disabled;
        let mark = if soft { theme::fg_faint() } else { ink };
        row()
            .gap(gap)
            .expand(1.0)
            .justify(justify)
            .offset(0.0, sunk)
            .show(ui, |ui| {
                if let Some(i) = self.icon {
                    icon(i, 18.0).color(mark).show(ui);
                }
                if !self.label.is_empty() {
                    let style = if self.big {
                        theme::BUTTON_BIG
                    } else {
                        theme::BUTTON
                    };
                    line(self.label, style).color(ink).show(ui);
                }
                if let Some((yes, word)) = self.counts {
                    counted(ui, yes, word, ink.fade(0.72));
                }
                if self.spread {
                    spring(ui);
                }
                if let Some(i) = self.after {
                    icon(i, 16.0).color(mark).show(ui);
                }
                if let Some(k) = self.keycap {
                    let bright = matches!(self.look, Look::Primary | Look::Hot);
                    let fill = if bright {
                        ink.fade(0.14)
                    } else {
                        theme::keycap()
                    };
                    // The gamepad confirms as Enter and goes back as Escape.
                    let k = if ui.pad().is_some() {
                        pad::for_key(k)
                    } else {
                        k
                    };
                    keycap_on(ui, k, fill, ink);
                }
            });
        if self.loading {
            sweep_line(
                ui,
                if self.look == Look::Primary {
                    theme::on_signal()
                } else {
                    theme::signal()
                },
            );
        }
    }
}

fn counted(ui: &mut Ui, yes: bool, word: &str, ink: Color) {
    row().gap(6.0).rigid().show(ui, |ui| {
        let square = block().size(7.0, 7.0).rigid();
        if yes {
            square.fill(ink)
        } else {
            square.border(1.5, ink)
        }
        .leaf(ui);
        text(word, theme::CELL_SMALL.size(12.5).weight(600.0))
            .color(ink)
            .show(ui);
    });
}
