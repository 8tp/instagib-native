//! The first things to do, and the goals of the day and of the week.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, GROUP, LABEL, MID, Symbol, TEXT, Tone, slab, symbols};

use crate::known::known;
use crate::parts::{INK, ROW, bar, coins_in, hopping};
use crate::when::time_left;
use crate::wire::{Goal, Goals, GoalsSaid};

/// How many rewards wait to be taken.
pub fn ready(g: &Goals) -> usize {
    g.daily.iter().chain(&g.weekly).filter(|g| g.complete && !g.claimed).count()
}

fn sym_of(what: &str) -> Symbol {
    match what {
        "kills" | "frag" | "frags10" => symbols::CROSS,
        "wins" | "podium" => symbols::CROWN,
        "games" | "match" => symbols::PLAY,
        "streak" => symbols::FLAME,
        "accuracy" => symbols::EYE,
        "boost" => symbols::BOLT,
        _ => symbols::TARGET,
    }
}

/// One row: what to do, how far we are, what it pays.
struct Line<'a> {
    id: &'a str,
    name: &'a str,
    sym: Symbol,
    have: f64,
    of: f64,
    coins: u64,
    xp: u64,
    ready: bool,
}

/// A group of them, with the time it has left and the cases for all of it.
struct Set<'a> {
    name: &'a str,
    left: String,
    cases: u32,
    lines: Vec<Line<'a>>,
}

/// Of a day or a week, which ends in `left` milliseconds.
fn set<'a>(name: &'a str, left: f64, cases: u32, goals: &'a [Goal]) -> Set<'a> {
    let lines = goals.iter().map(|g| Line {
        id: &g.id,
        name: &g.title,
        sym: sym_of(&g.metric),
        have: g.progress.min(g.goal),
        of: g.goal,
        coins: g.reward_credits,
        xp: g.reward_xp,
        ready: g.complete && !g.claimed,
    });
    Set { name, left: time_left(left), cases, lines: lines.collect() }
}

/// Which reward is taken. `busy`: that one is on its way.
pub fn view(ui: &mut Ui, g: &GoalsSaid, now: f64, busy: Option<&str>) -> Option<String> {
    let steps = g.steps.iter().map(|s| {
        let sym = sym_of(&s.id);
        Line { id: &s.id, name: &s.label, sym, have: s.progress, of: s.goal, coins: 0, xp: s.xp, ready: false }
    });
    let steps = Set { name: "First steps", left: String::new(), cases: 0, lines: steps.collect() };
    let cases = &known().set_cases;
    let daily = set("Today", g.resets_at.daily - now, cases.daily, &g.challenges.daily);
    let weekly = set("This week", g.resets_at.weekly - now, cases.weekly, &g.challenges.weekly);
    let mut out = None;
    let id = Id::global("career-goals");
    crate::parts::scroller(ui, id, col().expand(1.0).margin_top(-16.0).gap(40.0).pads(0.0, 16.0, 0.0, 44.0), |ui| {
        for s in [steps, daily, weekly] {
            if !s.lines.is_empty()
                && let Some(id) = group(ui, &s, busy)
            {
                out = Some(id);
            }
        }
    });
    out
}

fn group(ui: &mut Ui, s: &Set, busy: Option<&str>) -> Option<String> {
    let done = s.lines.iter().filter(|l| l.have >= l.of).count();
    let mut out = None;
    col().key(s.name).rigid().show(ui, |ui| {
        row().height(31.0).gap(16.0).align(Align::End).margin_bottom(14.0).show(ui, |ui| {
            kit::on_picture(s.name, GROUP).show(ui);
            kit::on_picture(&s.left, LABEL).margin_bottom(1.5).show(ui);
            spring(ui);
            row().gap(9.5).height(23.0).margin_bottom(1.5).show(ui, |ui| {
                kit::on_picture(&format!("{done} of {}", s.lines.len()), LABEL).show(ui);
                if s.cases > 0 {
                    ui.canvas(block().size(44.0, 23.0), |p, _| {
                        let id = p.res.images.get("career/crate");
                        let (w, h) = p.res.images.size(id);
                        let wide = 44.0 * w as f32 / h.max(1) as f32;
                        p.image(id, rect((44.0 - wide) / 2.0, -15.0, wide, 44.0), Corners::SQUARE, 1.0);
                    });
                }
                if s.cases > 1 {
                    kit::on_picture(&format!("x{}", s.cases), LABEL).show(ui);
                }
            });
        });
        col().gap(8.0).show(ui, |ui| {
            for l in &s.lines {
                if goal(ui, l, busy == Some(l.id)) {
                    out = Some(l.id.to_owned());
                }
            }
        });
    });
    out
}

fn goal(ui: &mut Ui, l: &Line, busy: bool) -> bool {
    let full = l.have >= l.of;
    let faint = if full && !l.ready { 0.6 } else { 1.0 };
    let mut taken = false;
    let el = row().key(l.id).min_height(74.0).pads(18.0, 8.0, 18.0, 8.0).gap(20.0).round(4.0).fill(ROW);
    el.show(ui, |ui| {
        block().opacity(faint).show(ui, |ui| _ = icon(l.sym.0[0], 32.0).color(CREAM).show(ui));
        col().expand(1.0).gap(9.0).opacity(faint).show(ui, |ui| {
            line(l.name, MID).color(CREAM).show(ui);
            bar(ui, block().height(9.0), if l.of > 0.0 { (l.have / l.of) as f32 } else { 0.0 });
        });
        row().min_width(84.0).justify(Justify::End).show(ui, |ui| {
            if full {
                icon(symbols::CHECK.0[0], 27.0).color(kit::palette().fill).show(ui);
            } else {
                line(&format!("{} of {}", l.have as u64, l.of as u64), LABEL).color(CREAM).show(ui);
            }
        });
        if l.ready {
            let one = slab("").key("take").small().tone(Tone::Yellow).busy(busy).center().margin_top(-5.0);
            let r = one.holding(ui, |ui, cloth| {
                if busy {
                    hopping(ui, LABEL.size, cloth.ink);
                } else {
                    coins_in(ui, l.coins, LABEL, INK, false);
                }
            });
            taken = r.clicked;
            return;
        }
        col().min_width(92.0).gap(5.0).align(Align::End).opacity(faint).show(ui, |ui| {
            if l.coins > 0 {
                coins_in(ui, l.coins, LABEL, CREAM, false);
            }
            line(&format!("+{} XP", l.xp), TEXT).color(CREAM.alpha(0.85)).show(ui);
        });
    });
    taken
}
