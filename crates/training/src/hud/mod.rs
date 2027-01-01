//! `src/ui/training/TrainingHud.tsx`: clock and score while a drill runs, a stroke for the side a miss went
//! by, the list of drills, the week's board, and the page after a drill. It lies over the match, and a
//! match has no mouse to click with: everything here is done with keys.

mod art;
mod list;
mod miss;
mod result;

use aim_ui::geom::Corner;
use aim_ui::prelude::*;
use aim_ui::widgets::Bind;
use ig_shell::kit::{self, BRIGHT, Does, GOLD, Tone, What, big, key_name, on_match, signs};

use crate::range::Range;
use crate::runs::{Next, WeekNews, Who};
use crate::session::{LIVES, Phase};
use crate::tables::Drill;
use crate::weekly::Weekly;
use crate::words::{RunTime, Signed, words};

pub use list::page;

/// Seconds the stroke for a miss stays, and how much of that in full.
const STROKE: f64 = 0.62;
const STAYS: f64 = 0.6;
/// How a panel comes, in milliseconds.
const COMES: f32 = 140.0;
/// On the yellow of something that can be taken.
const DARK: Color = Color::hex(0x14151A);

/// The face of everything but the large figures.
fn text_of(size: f32) -> TextStyle {
    kit::words(size).line_height(1.2)
}

/// What one sees while it goes on.
#[derive(Debug, Default)]
pub struct Hud {
    /// The last miss: its run, its number, and when it was seen first.
    miss: Option<(u32, u32, f64)>,
}

impl Hud {
    pub fn view(&mut self, ui: &mut Ui, range: &Range) {
        kit::wear_match();
        ui.scope("training", |ui| {
            block().cover().inert().show(ui, |ui| self.parts(ui, range));
        });
    }

    fn parts(&mut self, ui: &mut Ui, range: &Range) {
        let drill = range.drill().filter(|_| range.phase() != Phase::Done);
        if let Some(drill) = drill {
            now(ui, range, drill);
            if let Some(week) = range.week() {
                goal(ui, range, week);
            }
            self.stroke(ui, range);
        }
        if range.list_is_open() {
            match range.week() {
                Some(week) => list::board(ui, range, week),
                None => list::list(ui, range),
            }
        } else if let Some(result) = range.result() {
            result::view(ui, range, result);
        } else if range.drill().is_none() {
            hint(ui, range);
        }
    }

    /// Short, off the crosshair, to the side the last miss went by.
    fn stroke(&mut self, ui: &mut Ui, range: &Range) {
        let Some(miss) = range.last_miss() else { return };
        let (run, now) = (range.number(), ui.now());
        if self.miss.is_none_or(|m| (m.0, m.1) != (run, miss.n)) {
            self.miss = Some((run, miss.n, now));
        }
        let age = self.miss.map_or(STROKE, |m| now - m.2) / STROKE;
        if age >= 1.0 {
            return;
        }
        ui.keep_animating();
        let alpha = ((1.0 - age) / (1.0 - STAYS)).min(1.0) as f32;
        let turn = (-miss.up).atan2(miss.side) as f32;
        ui.canvas(block().cover().inert(), |p, size| {
            let to = Affine::translate(size.x / 2.0, size.y / 2.0) * Affine::rotate(turn);
            p.transformed(to, |p| {
                let edge = rect(56.5, -12.5, 8.0, 25.0);
                p.shape(edge, Corners::round(2.5), Color::hex(0x0C0C0E).alpha(0.6 * alpha), None);
                p.shape(rect(58.0, -11.0, 5.0, 22.0), Corners::round(1.0), Color::hex(0xFF6A4D).alpha(alpha), None);
            });
        });
    }
}

/// Top middle, out of the way.
fn now(ui: &mut Ui, range: &Range, drill: Drill) {
    let o = kit::over();
    let (style, large) = (text_of(24.0), big(42.0));
    let plate = row().gap(16.8).pads(21.6, 8.4, 21.6, 8.4).align(Align::Center).fill(o.panel);
    let plate = plate.corners(Corners([Corner::Square, Corner::Square, Corner::Round(5.0), Corner::Round(5.0)]));
    row().inset(0.0, 0.0, 0.0, Len::Auto).justify(Justify::Center).show(ui, |ui| {
        plate.show(ui, |ui| {
            art::symbol(ui, drill, 30.0, o.text);
            let duel = range.against();
            if let Some((theirs, _)) = duel {
                against(ui, [range.score() as u32, theirs], large);
            } else if drill == Drill::Course {
                kit::count_on_panel(format_args!("{:.1}", (range.score() * 10.0).floor() / 10.0), large, o.text)
                    .show(ui);
            } else {
                kit::count_on_panel(range.score(), large, o.text).show(ui);
            }
            let side = |n: &mut Ui, value: std::fmt::Arguments, color| {
                kit::count_on_panel(value, style, color).right().min_width(38.4).show(n);
            };
            if let Some(left) = range.left() {
                side(ui, format_args!("{}", left.ceil()), o.dim);
            }
            if let Some((_, level)) = duel {
                side(ui, format_args!("{level}"), o.dim);
            }
            if let Some(lives) = range.lives() {
                art::strikes(ui, LIVES - lives, 24.0);
            }
            if let Some(split) = range.behind() {
                side(ui, format_args!("{}", Signed(split, 2)), if split <= 0.0 { o.good } else { o.bad });
            }
        });
    });
}

/// Ours and the bot's.
fn against(ui: &mut Ui, [ours, theirs]: [u32; 2], style: TextStyle) {
    let o = kit::over();
    row().show(ui, |ui| {
        kit::count_on_panel(ours, style, o.text).show(ui);
        kit::on_panel(":", style, o.text.alpha(0.5)).margin_x(0.08 * style.size).show(ui);
        kit::count_on_panel(theirs, style, o.text).show(ui);
    });
}

/// A line under it: what the challenge is, and then what stands right above us and how far it is.
fn goal(ui: &mut Ui, range: &Range, week: &Weekly) {
    let style = text_of(22.0);
    let words = |ui: &mut Ui, s: &str| _ = on_match(s, style, BRIGHT).show(ui);
    let line = row().inset(0.0, 66.0, 0.0, Len::Auto).justify(Justify::Center).align(Align::Center).gap(7.7);
    line.show(ui, |ui| {
        if range.week_news() == Some(&WeekNews::OldGame) {
            words(ui, OLD_GAME);
        } else if range.week_news() == Some(&WeekNews::TooLong) {
            words(ui, TOO_LONG);
        } else if range.phase() == Phase::Ready {
            words(ui, &self::words().challenge(week.id()).how);
        } else if let Some(Next { who, score }) = range.next() {
            let gold = |ui: &mut Ui, n: std::fmt::Arguments| _ = kit::count_on_match(n, style, GOLD).show(ui);
            if week.is_timed() {
                gold(ui, format_args!("{}", RunTime(score)));
                if who == Who::You {
                    words(ui, "Your best");
                }
            } else {
                let more = if matches!(who, Who::Medal(_)) { 0.0 } else { 1.0 };
                gold(ui, format_args!("{}", score - range.score() + more));
                words(ui, if who == Who::You { "to your best" } else { "to" });
            }
            match &who {
                Who::You => {}
                Who::Medal(m) => {
                    art::medal(ui, *m, true, 25.3);
                    words(ui, &self::words().medals[usize::from(*m)]);
                }
                Who::Player(name) => _ = on_match(name, style, BRIGHT).max_width(264.0).show(ui),
            }
        }
    });
}

const OLD_GAME: &str = "New version, this run can’t count";
const TOO_LONG: &str = "Too long, this run can’t count";

/// A key and what it does, for somebody in free practice.
fn hint(ui: &mut Ui, range: &Range) {
    let style = text_of(22.0);
    row().inset(Len::Auto, 26.0, 36.0, Len::Auto).align(Align::Center).gap(11.0).show(ui, |ui| {
        let first = range.is_first_minute();
        // On the game itself: the same in every theme.
        kit::wear(&kit::MATCH);
        if first {
            cap(ui, "Enter", 22.0);
        } else {
            cap_of(ui, What::Do(Does::Scores), range.keys().list, 22.0);
        }
        kit::wear_match();
        on_match(if first { "Play" } else { "Drills" }, style, BRIGHT).show(ui);
    });
}

/// A key, beside words of this size.
fn cap(ui: &mut Ui, name: &str, size: f32) {
    let paper = kit::cloth(Tone::Paper);
    cap_on(ui, What::named(name), name, 0.86 * size, paper.face, paper.ink);
}

fn cap_of(ui: &mut Ui, what: What, bind: Option<Bind>, size: f32) {
    let paper = kit::cloth(Tone::Paper);
    cap_on(ui, Some(what), &bind.map_or("None".into(), key_name), 0.86 * size, paper.face, paper.ink);
}

fn cap_on(ui: &mut Ui, what: Option<What>, name: &str, size: f32, face: Color, ink: Color) {
    if signs::instead(ui, what, kit::SIGN * size) {
        return;
    }
    let el = row().min_width(1.7 * size).min_height(1.6 * size).pad_x(0.45 * size).center().rigid();
    el.round(5.0).fill(face).show(ui, |ui| {
        line(name, kit::words(size).line_height(1.0)).color(ink).show(ui);
    });
}

/// Something Enter takes, on yellow.
fn take(ui: &mut Ui, word: &str, size: f32) {
    let el = row().gap(0.5 * size).pads(0.5 * size, 0.3 * size, 0.9 * size, 0.3 * size).align(Align::Center).rigid();
    el.round(5.0).fill(GOLD).show(ui, |ui| {
        cap_on(ui, Some(What::Enter), "Enter", 0.86 * size, DARK, GOLD);
        line(word, text_of(size)).color(DARK).show(ui);
    });
}

/// In the middle of the picture.
fn panel(ui: &mut Ui, key: impl std::hash::Hash, el: El, inside: impl FnOnce(&mut Ui)) {
    let o = kit::over();
    let el = el.key(key).fill(o.panel).round(6.0).rigid();
    let el = if ui.reduced_motion() { el } else { el.enter(Transition::fade(COMES)) };
    row().cover().center().inert().show(ui, |ui| _ = el.show(ui, inside));
}
