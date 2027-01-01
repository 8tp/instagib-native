//! A question on top of the page: shade, words, slabs. No box. And a field of its own for a number.

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_shell::kit;

/// Under a field that is wrong.
const WRONG: Color = Color::hex(0xFFB3A3);

/// False: it was closed, by what `body` says or with Escape or beside it.
pub fn dialog(ui: &mut Ui, key: &'static str, width: f32, body: impl FnOnce(&mut Ui, &mut bool)) -> bool {
    let mut close = false;
    ui.float(key, Level::Dialog, Place::Window, true, |ui| {
        let behind = block().cover().fill(kit::SHADE.alpha(0.95)).block_pointer().clickable_only();
        if behind.cursor(Cursor::Arrow).leaf(ui).clicked || ui.shortcut(NamedKey::Escape) {
            close = true;
            ui.again();
            return;
        }
        row().cover().center().show(ui, |ui| {
            col().width(width).gap(26.0).show(ui, |ui| body(ui, &mut close));
        });
    });
    !close
}

/// A whole number in a dark slot, `after` at its end. What is wrong with it stands under it.
pub fn number_field(
    ui: &mut Ui,
    id: Id,
    label: &str,
    text: &mut String,
    wrong: Option<&str>,
    after: impl FnOnce(&mut Ui),
) -> FieldResponse {
    let mut out = None;
    let typing = ui.focused() == Some(id);
    col().gap(8.0).show(ui, |ui| {
        line(label, kit::LABEL).color(kit::CREAM).show(ui);
        let el = row().height(46.0).pads(14.0, 0.0, 8.0, 0.0).gap(8.4).align(Align::Center);
        el.fill(kit::palette().slot).corners(kit::ROUND).show(ui, |ui| {
            block().height(46.0).expand(1.0).min_width(0.0).clip().show(ui, |ui| {
                let f = field(text).id(id).style(kit::LABEL).plain().whole().max_chars(7);
                let f = f.accept(|c: char| c.is_ascii_digit());
                out = Some(f.with(|e| e.at(0.0, -3.0).size(pct(100.0), 52.0).pad_x(0.0)).show(ui));
            });
            after(ui);
            ui.canvas(block().cover(), |p, size| {
                let r = size.to_rect();
                if wrong.is_some() {
                    let foot = rect(0.0, r.h - 4.0, r.w, 4.0);
                    let red = super::known::TOMATO;
                    p.clipped(foot, Corners::SQUARE, |p| p.shape(r, kit::ROUND, red, None));
                }
                if typing {
                    let edge = Border { width: 4.0, color: kit::CREAM };
                    p.shape(r.inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
                }
            });
        });
        if let Some(words) = wrong {
            line(words, kit::TEXT).color(WRONG).show(ui);
        }
    });
    kit::place::field(ui, id, "", kit::place::Takes::Numbers);
    // `show` builds its children before it returns.
    out.expect("the children were built")
}

/// Why something was refused: `reasonText` of `src/economy/api.ts`, as far as it can happen here.
pub fn reason(t: &Trouble) -> String {
    let need = t.more.get("need").and_then(serde_json::Value::as_i64);
    let n = |or: i64| crate::words::number(need.unwrap_or(or));
    match t.error.as_str() {
        "insufficient" | "insufficient_fee" => "Not enough coins".into(),
        "daily_credits" => format!("Over your {} a day. Things count, too", n(5000)),
        "not_active" | "not_owned" | "item_unavailable" | "offer_stale" => "It’s gone".into(),
        "own_listing" | "already_owned" => "It’s yours".into(),
        "below_floor" => format!("At least {} coins", n(0)),
        "above_max" => format!("At most {} coins", n(0)),
        "too_many_listings" => format!("At most {} on sale", n(0)),
        "bound" | "item_bound" => "This one stays with you".into(),
        "same_network" => "You two share a network".into(),
        "seller_daily_cap" => "Not today: they sold too much".into(),
        "level" | "gate_level" => format!("From level {}", n(5)),
        "matches" | "gate_matches" => format!("After {} matches", n(10)),
        "age" | "gate_age" => "One day after you signed up".into(),
        "gate_guest" => "Sign in to trade".into(),
        "guest" => "Sign in first".into(),
        "rate_limited" => "Slow down".into(),
        code if code.starts_with("partner_") => "They can’t trade yet".into(),
        _ => match t.status {
            0 => "No connection",
            429 => "Slow down",
            401 => "Sign in first",
            _ => "That didn’t work",
        }
        .into(),
    }
}
