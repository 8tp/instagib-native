//! The four slabs along the bottom: cases, the Locker, this week's challenge with its podium, and
//! friends.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, LABEL, MID, Room, Tone, slab, symbols};
use ig_shell::{Cx, Page};

use super::data::{self, Known, Week};
use super::life::Life;
use super::{Around, Door};
use crate::known::{head, known, skin};
use crate::parts::{hard, high_of, of, there};
use ig_shell::when;

/// How wide the podium stands.
const WIDE: f32 = 352.0;
/// Where the winners stand on its picture: how far across, and how far up. The first in the middle.
const STEPS: [(f32, f32); 3] = [(0.5, 0.322), (0.19, 0.232), (0.81, 0.163)];

/// `known`, what is around Home, and how much the Locker has not shown yet.
type Of<'a> = (&'a Known, &'a Around<'a>, u32);

pub fn along(ui: &mut Ui, cx: &mut Cx, at: Room, of_us: Of, life: &mut Life, door: &mut Option<Door>) {
    let (us, around, fresh) = of_us;
    let el = row().inset(at.edge + 400.0, Len::Auto, at.edge, 44.0).gap(18.0).align(Align::End);
    el.show(ui, |ui| {
        // As wide as drawn at 16:9; a wider window shares the rest out in the same proportions.
        let one = |name: &'static str, word: &'static str, symbol, wide: f32| {
            slab(word).id(id(name)).sym(symbol).width(wide).grow(wide)
        };
        cases(ui, cx, us, life, door, |word| one("case", word, symbols::CRATE, 202.0));
        let new = (fresh > 0).then(|| format!("{fresh} new"));
        if one("locker", "Locker", symbols::LOCKER, 186.0).two(new.as_deref()).show(ui).clicked {
            *door = Some(Door::Page(Page::Locker));
        }
        let week = us.week.as_deref();
        let says = week.map(|w| format!("{}, {}", known().weekly(&w.id), when::left(w.ends - cx.clock)));
        let weekly = one("weekly", "Weekly challenge", symbols::WATCH, 322.0).two(says.as_deref());
        let r = weekly.holding(ui, |ui, _| {
            if let Some(week) = week {
                podium(ui, week);
            }
        });
        if r.clicked {
            *door = Some(Door::Page(Page::Weekly));
        }
        friends(ui, cx, around, life, door, one("friends", "Friends", symbols::PEOPLE, 188.0));
    });
}

fn id(name: &str) -> Id {
    Id::global(("home-door", name))
}

fn cases<'a>(
    ui: &mut Ui,
    cx: &mut Cx,
    us: &Known,
    life: &mut Life,
    door: &mut Option<Door>,
    one: impl FnOnce(&'static str) -> kit::Slab<'a>,
) {
    let free = us.cases.as_ref().map_or(0, |c| c.free());
    let sub = match us.cases.as_ref().and_then(|c| c.until()) {
        _ if free > 0 => Some(format!("{free} ready")),
        Some(n) => Some(format!("Free in {n} match{}", if n == 1 { "" } else { "es" })),
        None => None,
    };
    let tone = if free > 0 { Tone::Paper } else { Tone::Plum };
    let hovered = ui.peek(id("case")).hovered;
    let word = if free > 0 { "Free case" } else { "Cases" };
    let r = one(word).tone(tone).two(sub.as_deref()).holding(ui, |ui, _| {
        if there(ui, "ui/crate") {
            life.case(ui, cx, hovered, free > 0);
        }
    });
    if r.clicked {
        *door = Some(Door::Cases);
    }
}

fn friends(ui: &mut Ui, cx: &mut Cx, around: &Around, life: &mut Life, door: &mut Option<Door>, one: kit::Slab) {
    let asks = around.friends.map_or(0, |l| l.incoming.len());
    let here = match around.friends {
        Some(list) => list.online().count() as u32,
        None => around.line.online().unwrap_or(0),
    };
    let sub = match (asks, here) {
        (1.., _) => Some(of(asks, "request")),
        (_, 1..) => Some(format!("{here} online")),
        _ => None,
    };
    let tone = if asks > 0 { Tone::Paper } else { Tone::Plum };
    let hovered = ui.peek(id("friends")).hovered;
    let online = around.friends.into_iter().flat_map(|l| l.online().take(2));
    let heads: Vec<String> = online.map(|f| head(skin(&f.name, &f.looks))).collect();
    let r = one.tone(tone).two(sub.as_deref()).holding(ui, |ui, _| life.friends(ui, cx, hovered, &heads));
    if r.clicked {
        *door = Some(Door::Page(Page::Friends));
    }
}

/// Three players on the podium, with their name and number over their heads.
fn podium(ui: &mut Ui, week: &Week) {
    if !there(ui, "ui/podium-empty") {
        return;
    }
    let (top, challenge, past) = week.top();
    let under = if past { 22.0 } else { -2.0 };
    let high = high_of(ui, "ui/podium-empty", WIDE);
    row().cover().justify(Justify::Center).show(ui, |ui| {
        let el = block().inset(Len::Auto, Len::Auto, Len::Auto, pct(100.0)).size(WIDE, WIDE).margin_bottom(under);
        el.show(ui, |ui| {
            crate::parts::flat(ui, block().inset(0.0, Len::Auto, 0.0, 0.0).height(high), "ui/podium-empty");
            for (i, (run, (x, y))) in top.iter().zip(STEPS).enumerate() {
                let (w, h) = (74.0, high_of(ui, "head-ff6b4e", 74.0));
                let who = col().key(i).at(x * WIDE - 48.0, Len::Auto).width(96.0).align(Align::Center);
                who.inset(x * WIDE - 48.0, Len::Auto, Len::Auto, y * WIDE).show(ui, |ui| {
                    for (words, style) in [(run.name.as_str(), LABEL), (&data::score(challenge, run.score), MID)] {
                        hard(words, style).key(style.size as u32).center().max_width(96.0).show(ui);
                    }
                    kit::image(ui, block().size(w, h), &head(skin(&run.name, &run.looks)));
                });
            }
            if past && !top.is_empty() {
                let step = row().inset(WIDE * 0.046, pct(100.0), WIDE * 0.046, Len::Auto).height(25.0).center();
                step.fill(Color::hex(0x5F447A)).show(ui, |ui| line("Last week", LABEL).color(CREAM).show(ui));
            }
        });
    });
}
