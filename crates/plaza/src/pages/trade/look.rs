//! What the pointer or the focus is on, large: between the two of them, so it is always in the same
//! place. Also where something that was just taken out is said out loud, and what is wrong with the
//! offer. `screens/plaza/Look.tsx`, and `Warns` of `Sure.tsx`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, symbols};

use crate::pages::bits::{coins, crossed, eased, heap, light, since, struck};
use crate::pages::data::facts;
use crate::pages::goods::{Good, lesser};
use crate::pages::known::{INK, PAPER_LIP, RED, lip, tier_word};
use crate::pages::stand::art;
use crate::wire::{Trade, Warning};
use crate::words::number as written;

/// Seconds on it before the server is asked.
const ASK: f64 = 0.09;
const WIDE: f32 = 250.0;
/// Over the window's upper edge.
const ABOVE: f32 = 318.0;

fn box_(scale: f32) -> El {
    // The middle of the window, its foot a little over the counters.
    let middle = row().inset(0.0, Len::Auto, 0.0, ABOVE).justify(Justify::Center);
    middle.pivot(0.5, 1.0).scale(scale)
}

pub fn look(ui: &mut Ui, cx: &mut Cx, good: &Good, since: f64, you: &str, small: bool) {
    let t = (cx.now - since) as f32;
    let up = eased(ui, t, 140.0, Curve::Bezier(0.2, 0.8, 0.3, 1.0));
    let known = if cx.now - since >= ASK {
        facts(cx.desk, &good.uid)
    } else {
        ui.wake_at(since + ASK);
        None
    };
    let under = lip(good.tier).unwrap_or(PAPER_LIP);
    let glow = good.glow.unwrap_or(under);
    box_(if small { 0.78 } else { 1.0 }).offset(0.0, 12.0 * (1.0 - up)).opacity(up).show(ui, |ui| {
        col().width(WIDE).show(ui, |ui| {
            block().height(146.0).margin_bottom(-6.0).show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    let r = rect(size.x / 2.0 - 150.0, size.y + 26.0 - 230.0, 300.0, 230.0);
                    light(p, r, &[(0.0, glow.alpha(0.78)), (1.0, glow.alpha(0.0))]);
                });
                art(ui, block().cover(), good, you);
            });
            let plate = col().pads(16.0, 13.0, 16.0, 17.0).gap(8.0);
            plate.show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    let r = size.to_rect();
                    p.shape(r, kit::ROUND, INK.alpha(0.93), None);
                    p.clipped(rect(0.0, r.h - 6.0, r.w, 6.0), Corners::SQUARE, |p| p.shape(r, kit::ROUND, under, None));
                });
                text(&good.name, kit::GROUP.line_height(1.05)).color(kit::CREAM).show(ui);
                let style = kit::CONTROL.line_height(1.1);
                row().gap(0.7 * style.size).show(ui, |ui| {
                    line(tier_word(good.tier), style).color(under.mix(Color::WHITE, 0.34)).show(ui);
                    if let Some(note) = &good.note {
                        line(note, style).color(glow.mix(Color::WHITE, 0.5)).min_width(0.0).show(ui);
                    }
                });
                row().height(22.0).gap(16.0).align(Align::Center).show(ui, |ui| {
                    let style = kit::CONTROL.line_height(1.0);
                    line(&format!("#{}", good.mint), style).color(kit::CREAM).show(ui);
                    let Some(facts) = known else { return };
                    row().gap(6.6).align(Align::Center).show(ui, |ui| {
                        kit::sym(ui, symbols::TRADES, 24.0, kit::cloth(kit::Tone::Plum));
                        number(facts.trades, style).color(kit::CREAM).show(ui);
                    });
                    if let Some(last) = facts.last {
                        row().gap(6.6).align(Align::Center).show(ui, |ui| {
                            kit::sym(ui, symbols::TAG, 24.0, kit::cloth(kit::Tone::Plum));
                            coins(ui, last.price, style, kit::CREAM, false);
                        });
                    }
                });
            });
        });
    });
}

/// They took something back just now: a thing, some of the coins, or both.
pub fn out(ui: &mut Ui, good: Option<&Good>, sums: Option<(i64, i64)>, you: &str) {
    let id = Id::global(("taken out", good.map(|g| &g.uid), sums));
    let t = since(ui, id, true).unwrap_or(0.0);
    let hit = eased(ui, t, 240.0, Curve::Bezier(0.3, 1.6, 0.5, 1.0));
    let up = eased(ui, t, 140.0, Curve::Bezier(0.2, 0.8, 0.3, 1.0));
    box_(1.0).offset(0.0, 12.0 * (1.0 - up)).opacity(up).show(ui, |ui| {
        col().width(WIDE).show(ui, |ui| {
            block().height(146.0).margin_bottom(-6.0).show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    let r = rect(size.x / 2.0 - 150.0, size.y + 26.0 - 230.0, 300.0, 230.0);
                    light(p, r, &[(0.0, RED.alpha(0.78)), (1.0, RED.alpha(0.0))]);
                });
                match good {
                    Some(good) => art(ui, block().cover().opacity(0.45), good, you),
                    None => {
                        let coins = sums.map_or(0, |s| s.0);
                        let el = block().inset(0.0, 0.0, 0.0, 14.0).opacity(0.55);
                        _ = ui.canvas(el, |p, size| heap(p, size, coins, 2.0));
                    }
                }
                ui.canvas(block().cover(), |p, size| {
                    let k = 2.0 - hit;
                    p.faded(hit.clamp(0.0, 1.0), |p| crossed(p, vec2(size.x / 2.0, size.y / 2.0), 150.0 * k));
                });
            });
            let plate = col().pads(16.0, 13.0, 16.0, 17.0).gap(8.0).align(Align::Center).corners(kit::ROUND).fill(RED);
            plate.show(ui, |ui| {
                let what = if good.is_some() { "Taken out" } else { "Fewer coins" };
                line(what, kit::MID.line_height(1.1)).color(Color::WHITE).show(ui);
                if let Some(good) = good {
                    text(&good.name, kit::GROUP.line_height(1.05)).color(Color::WHITE).center().show(ui);
                }
                if let Some((was, now)) = sums {
                    fall(ui, was, now, kit::GROUP);
                }
            });
        });
    });
}

/// From so many coins to so few.
fn fall(ui: &mut Ui, was: i64, now: i64, style: TextStyle) {
    row().gap(0.4 * style.size).align(Align::Center).show(ui, |ui| {
        struck(ui, &written(was), style, Color::WHITE);
        icon(symbols::NEXT.0[3], 0.7 * style.size).color(Color::WHITE).show(ui);
        coins(ui, now, style, Color::WHITE, false);
    });
}

/// Where the warnings stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warned {
    /// At the right, while things are still put in.
    Beside,
    /// In the middle, on the last page.
    Middle,
}

pub fn warns(ui: &mut Ui, all: &[&Warning], trade: &Trade, you: &str, at: Warned) {
    let side = if at == Warned::Beside { Justify::End } else { Justify::Center };
    row().inset(0.0, Len::Auto, 0.0, 317.0).justify(side).show(ui, |ui| {
        col().gap(8.0).show(ui, |ui| {
            for (i, w) in all.iter().enumerate() {
                let el =
                    row().key(i).pads(18.0, 10.0, 18.0, 10.0).gap(22.0).align(Align::Center).justify(Justify::Between);
                el.corners(kit::ROUND).fill(RED).show(ui, |ui| warn(ui, w, trade, you));
            }
        });
    });
}

fn warn(ui: &mut Ui, w: &Warning, trade: &Trade, you: &str) {
    let style = kit::MID.line_height(1.1);
    let say = |ui: &mut Ui, s: &str| _ = line(s, style).color(Color::WHITE).show(ui);
    let to = |ui: &mut Ui| _ = icon(symbols::NEXT.0[3], 0.8 * style.size).color(Color::WHITE).show(ui);
    match w {
        Warning::Nothing => say(ui, "You get nothing for it"),
        Warning::MuchMore { give, get } => {
            say(ui, "Worth far less");
            row().gap(12.0).align(Align::Center).show(ui, |ui| {
                coins(ui, *give as i64, style, Color::WHITE, false);
                to(ui);
                coins(ui, *get as i64, style, Color::WHITE, false);
            });
        }
        Warning::CoinsDown { was, now } => {
            say(ui, "Fewer coins");
            fall(ui, *was, *now, style);
        }
        Warning::Swapped { uid, .. } => {
            say(ui, "Not the same");
            let was = lesser(trade).remove(uid);
            let now = trade.they.items.iter().find(|i| i.uid == *uid).map(Good::of);
            let (Some(was), Some(now)) = (was, now) else { return };
            row().gap(12.0).align(Align::Center).show(ui, |ui| {
                for (i, good) in [&was, &now].into_iter().enumerate() {
                    if i == 1 {
                        to(ui);
                    }
                    row().key(i).gap(6.0).align(Align::Center).show(ui, |ui| {
                        block().size(52.0, 32.0).show(ui, |ui| {
                            art(ui, block().inset(0.0, -8.0, 0.0, -8.0), good, you);
                        });
                        line(good.special(), kit::CONTROL).color(Color::WHITE).show(ui);
                    });
                }
            });
        }
    }
}
