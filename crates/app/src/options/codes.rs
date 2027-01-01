//! Copy a code, or take one. The buttons say how it went. `Codes` in `settings-parts.tsx`.

use aim_ui::prelude::*;

use crate::kit::{self, Symbol, slab, symbols};

/// Seconds a button says how it went.
const SAYS: f64 = 1.8;

#[derive(Default)]
struct Codes {
    /// Whether it is where it can be pasted from.
    copied: Option<bool>,
    took: Option<bool>,
    until: f64,
    /// Nothing was copied before: paste it here.
    slot: Option<String>,
}

/// `take`: true when that was one.
pub fn codes(ui: &mut Ui, above: f32, code: impl FnOnce() -> String, take: impl FnOnce(&str) -> bool) {
    let id = ui.id("codes");
    let mut c = std::mem::take(ui.memory::<Codes>(id));
    if c.until > 0.0 && ui.now() >= c.until {
        (c.copied, c.took, c.until) = (None, None, 0.0);
    }
    let mut came = None;
    let button = |ui: &mut Ui, sym: Symbol, words: &str| {
        let one = slab(words).key(sym.0[0].name).sym(sym).small().style(kit::CONTROL);
        one.pad(13.0).min_height(38.0).min_width(200.0).show(ui).clicked
    };
    col().gap(16.0).margin_top(above).show(ui, |ui| {
        row().gap(14.0).show(ui, |ui| {
            let (sign, words) = match c.copied {
                None => (symbols::COPY, "Copy code"),
                Some(true) => (symbols::CHECK, "Copied"),
                Some(false) => (symbols::COPY, "Not copied"),
            };
            if button(ui, sign, words) {
                let took = ui.clipboard.set(code());
                (c.copied, c.took, c.until) = (Some(took), None, ui.now() + SAYS);
            }
            let (sign, words) = match c.took {
                None => (symbols::PASTE, "Paste code"),
                Some(true) => (symbols::CHECK, "Done"),
                Some(false) => (symbols::PASTE, "Not a code"),
            };
            if button(ui, sign, words) {
                match ui.clipboard.get().filter(|t| !t.trim().is_empty()) {
                    Some(text) => came = Some(text),
                    None => c.slot = c.slot.take().or_else(|| Some(String::new())),
                }
            }
        });
        if let Some(slot) = &mut c.slot {
            row().height(46.0).round(5.0).fill(kit::palette().slot).show(ui, |ui| {
                let f = field(slot).placeholder("Paste it here").style(kit::LABEL).plain();
                let f = f.with(|e| e.expand(1.0).height(46.0).pad_x(14.0)).show(ui);
                if f.changed && slot.trim().len() > 12 || f.submitted {
                    came = Some(slot.clone());
                }
            });
        }
    });
    if let Some(text) = came {
        let fine = take(&text);
        if fine {
            c.slot = None;
        }
        (c.took, c.copied, c.until) = (Some(fine), None, ui.now() + SAYS);
        ui.cue(if fine { Cue::Saved } else { Cue::Deny });
    }
    if c.until > 0.0 {
        ui.wake_at(c.until);
    }
    *ui.memory::<Codes>(id) = c;
}
