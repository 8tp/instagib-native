//! What stands at the right edge whatever we are doing: a friend asks for a duel, or we wait for one.
//! While the mouse is caught it can't be pressed, and says so. And the line for right now, along the
//! top. `src/screens/Called.tsx`, `found.css`, `NowLine.tsx`.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, GOLD, LABEL, NIGHT, SHADE, TEXT, Tone, YELLOW, slab, symbols, words};
use ig_shell::{Cx, Page};

use crate::duel::{Duel, Question};
use crate::parts::INK;

const WIDE: f32 = 320.0;
/// One of two slabs side by side in it.
const HALF: f32 = (WIDE - 28.0 - 8.0) / 2.0;

/// What is pressed on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    Yes,
    No,
}

/// How it stands: a panel, or one line where there is room for no more.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Panel,
    /// In the pause, under the scores.
    Foot,
    /// On the results, under the coins.
    Head,
}

pub fn view(ui: &mut Ui, cx: &mut Cx, page: Page, duel: &mut Duel) {
    if let Some(q) = duel.asked.first().cloned() {
        match panel(ui, cx, page, &q, true) {
            Some(Said::Yes) => {
                cx.sound("go");
                duel.reply(cx, &q.id, true);
            }
            Some(Said::No) => {
                ui.cue(Cue::Back);
                duel.reply(cx, &q.id, false);
            }
            None => {}
        }
        return;
    }
    // On the page of the friends the slab on their row says it.
    if let Some(q) = duel.waiting.clone().filter(|_| page != Page::Friends)
        && panel(ui, cx, page, &q, false).is_some()
    {
        ui.cue(Cue::Back);
        duel.cancel(cx);
    }
}

fn panel(ui: &mut Ui, cx: &Cx, page: Page, q: &Question, asked: bool) -> Option<Said> {
    let at = kit::room(ui);
    let caught = matches!(page, Page::Match | Page::Plaza);
    let over = caught || page == Page::Pause;
    let (gold, fill) = if over { (GOLD, NIGHT.alpha(0.86)) } else { (YELLOW, SHADE.alpha(0.95)) };
    let shape = match page {
        Page::Pause => Shape::Foot,
        Page::Results => Shape::Head,
        _ => Shape::Panel,
    };
    let foot = if asked { 20.0 } else { 14.0 };
    let el = match shape {
        Shape::Panel => col().inset(Len::Auto, at.h * 0.21, 36.0, Len::Auto).width(WIDE).pads(14.0, 14.0, 14.0, foot),
        Shape::Foot => row().inset(Len::Auto, Len::Auto, 36.0, 32.0).gap(18.0).pads(14.0, 9.0, 14.0, 12.0),
        Shape::Head => row().inset(Len::Auto, 98.0, 36.0, Len::Auto).gap(18.0).pads(14.0, 9.0, 14.0, 12.0),
    };
    let mut said = None;
    let el = el.key(&q.id).corners(kit::ROUND).fill(fill).clip().enter(Transition::fade(160.0));
    el.show(ui, |ui| {
        let head = row().gap(9.5).align(Align::Center);
        head.show(ui, |ui| {
            icon(symbols::DUEL.0[1], LABEL.size * 1.3).color(gold).show(ui);
            // A long name ends in dots, the seconds stay.
            let name = row().max_width(WIDE - 160.0).clip();
            name.show(ui, |ui| _ = line(&q.name, LABEL).color(CREAM).show(ui));
            let what = if asked { "Duel?" } else { "Waiting" };
            line(what, TextStyle { weight: 500.0, ..LABEL }).color(CREAM.alpha(0.7)).show(ui);
            spring(ui);
            line(&q.seconds(cx.clock).to_string(), kit::big(34.0)).color(CREAM).show(ui);
        });
        if !caught {
            let gap = if shape == Shape::Panel { 12.0 } else { 0.0 };
            row().margin_top(gap).gap(8.0).show(ui, |ui| {
                let one = |word: &'static str| {
                    let one = slab(word).key(word).center();
                    if shape == Shape::Panel { one.width(if asked { HALF } else { WIDE - 28.0 }) } else { one }
                };
                if asked && one("Play").tone(Tone::Yellow).show(ui).clicked {
                    said = Some(Said::Yes);
                }
                if one(if asked { "Decline" } else { "Cancel" }).show(ui).clicked {
                    said = Some(Said::No);
                }
            });
        } else if asked {
            row().margin_top(10.0).gap(8.0).align(Align::Center).show(ui, |ui| {
                kit::cap(ui, "Esc", 27.0);
                line("to answer", TextStyle { weight: 500.0, ..words(16.0) }).color(CREAM).show(ui);
            });
        }
        if asked {
            let share = ((q.until - cx.clock) / q.whole).clamp(0.0, 1.0) as f32;
            let bar = block().inset(0.0, Len::Auto, 0.0, 0.0).height(5.0);
            ui.canvas(bar, |p, size| p.fill(rect(0.0, 0.0, size.x * share, size.y), gold));
        }
    });
    // The bar runs; without one only the seconds change.
    if asked && !cx.calm {
        ui.keep_animating();
    } else {
        ui.wake_at(ui.now() + 0.2);
    }
    said
}

/// From us to everybody who is here. Never over the arena.
pub fn now_line(ui: &mut Ui, page: Page, says: Option<&str>) {
    let Some(says) = says.filter(|_| !matches!(page, Page::Match | Page::Plaza | Page::Machine | Page::Training))
    else {
        return;
    };
    let edge = kit::room(ui).edge;
    let strip = row().key(says).inset(0.0, 0.0, 0.0, Len::Auto).pads(edge, 1.0, edge, 3.0).fill(YELLOW).center();
    strip.enter(Transition::slide(0.0, -26.0, 240.0)).show(ui, |ui| {
        text(says, TEXT).color(INK).center().show(ui);
    });
}
