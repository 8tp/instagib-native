//! The list of drills with what we did in each, and the board of the week in its place.

use aim_ui::prelude::*;
use ig_shell::kit::{self, What, signs};
use ig_shell::{Ask, Cx};

use super::{art, cap, panel, text_of};
use crate::bests::Store;
use crate::range::Range;
use crate::tables::Drill;
use crate::weekly::Weekly;
use crate::words::Score;

const EDGE: f32 = 26.0;

/// `pad`: above and below. The line on top has its own place.
fn ruled(nth: usize, pad: f32) -> El {
    let o = kit::over();
    let el = row().key(nth).align(Align::Center).pads(0.0, pad, 0.0, pad);
    if nth > 0 { el.pads(0.0, pad + 1.0, 0.0, pad).edge_top(1.0, o.text.alpha(0.14)) } else { el }
}

pub fn list(ui: &mut Ui, range: &Range) {
    panel(ui, "list", col().width(440.0).pads(EDGE, 10.0, EDGE, 16.0), |ui| {
        for (i, drill) in Drill::ALL.into_iter().enumerate() {
            line_of(ui, &range.store, i, drill, range.line(), |el| el);
        }
    });
}

/// One drill. `at`: the line a controller is on, which has no digits.
fn line_of(
    ui: &mut Ui,
    store: &Store,
    i: usize,
    drill: Drill,
    at: Option<usize>,
    more: impl FnOnce(El) -> El,
) -> Response {
    let o = kit::over();
    let first = drill == Drill::Warmup;
    let (size, color, gap, pad) = if first { (36.0, o.gold, 19.8, 16.0) } else { (24.0, o.text, 19.2, 9.0) };
    let style = text_of(size);
    more(ruled(i, pad).gap(gap)).show(ui, |ui| {
        if at == Some(i) {
            let ring = block().inset(-14.0, 0.0, -14.0, 0.0).round(5.0).fill(o.text.alpha(0.18)).border(3.0, o.text);
            ring.leaf(ui);
        }
        if at.is_none() {
            cap(ui, DIGITS[i], if first { 21.0 / 0.86 } else { size });
        } else if at == Some(i) {
            signs::sign(ui, What::Yes, kit::SIGN * if first { 21.0 } else { 0.86 * size });
        }
        art::symbol(ui, drill, 1.25 * size, color);
        kit::on_panel(&drill.info().name, style, color).expand(1.0).show(ui);
        if let Some(best) = store.best.get(&drill) {
            kit::count_on_panel(Score(best.score, drill.is_timed()), style, o.dim).show(ui);
            art::medal(ui, drill.medal(best.score), true, 1.15 * size);
        }
    })
}

const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// On the key that shows the scores in a match.
pub fn board(ui: &mut Ui, range: &Range, week: &Weekly) {
    let o = kit::over();
    let lines = range.week_lines();
    let style = text_of(24.0);
    panel(ui, "board", col().width(440.0).pads(EDGE, 10.0, EDGE, 16.0), |ui| {
        for (i, l) in lines.iter().enumerate() {
            let (color, side) = if l.me { (o.gold, o.gold) } else { (o.text, o.dim) };
            ruled(i, 9.0).gap(19.2).show(ui, |ui| {
                kit::count_on_panel(l.place, style, side).min_width(38.4).show(ui);
                kit::on_panel(&l.name, style, color).expand(1.0).show(ui);
                kit::count_on_panel(Score(l.score, week.is_timed()), style, side).show(ui);
            });
        }
        if lines.is_empty() {
            ruled(0, 9.0).show(ui, |ui| _ = kit::on_panel("Nobody yet", style, o.text).show(ui));
        }
    });
}

/// The page that leads here: the same list, and a mouse to choose from it. Says which drill, and the
/// range itself for `None`.
pub fn page(ui: &mut Ui, cx: &mut Cx, store: &Store) -> Option<Option<Drill>> {
    let o = kit::over();
    kit::wear(&kit::MENU);
    kit::room_behind(ui);
    if kit::top_bar(ui, "Training") {
        cx.ask(Ask::Back);
    }
    let mut chosen = None;
    kit::wear_match();
    let plate = col().key("drills").width(440.0).pads(EDGE, 10.0, EDGE, 16.0).fill(o.panel).round(6.0).rigid();
    // In the middle, unless the slab at the bottom left needs the room.
    let beside = 2.0 * (kit::room(ui).edge + 380.0 + EDGE) + 440.0;
    row().inset((beside - ui.window().x).max(0.0), 78.0, 0.0, 0.0).center().show(ui, |ui| {
        plate.show(ui, |ui| {
            for (i, drill) in Drill::ALL.into_iter().enumerate() {
                let lights = |el: El| el.clickable().hover_fill(o.text.alpha(0.1)).inner_ring();
                if line_of(ui, store, i, drill, None, lights).clicked {
                    chosen = Some(Some(drill));
                }
            }
        });
    });
    kit::wear(&kit::MENU);
    let go = kit::Go { word: "Play", height: kit::Go::PAGE, map: None, over: None, name: "", right: "", busy: false };
    if go.show(ui) {
        chosen = Some(None);
    }
    ui.take_key(|k| {
        let digit = k.code.to_string().strip_prefix("Digit").and_then(|d| d.parse::<usize>().ok());
        let Some(n) = digit.filter(|_| k.down && !k.repeat) else { return false };
        chosen = Some(n.checked_sub(1).and_then(|i| Drill::ALL.get(i)).copied());
        true
    });
    chosen
}
