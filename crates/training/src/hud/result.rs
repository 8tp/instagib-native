//! After a drill: the score with the limits of its medals, where the shots went or what each part of the
//! course took, and what one can do now.

use aim_ui::prelude::*;
use ig_shell::kit::{self, Does, What, big};

use super::{OLD_GAME, TOO_LONG, against, art, cap, cap_of, miss, panel, take, text_of};
use crate::range::{Outcome, Range};
use crate::runs::WeekNews;
use crate::tables::{Drill, tables};
use crate::words::{Nth, Score, Signed, words};

const SIDE: f32 = 270.0;
const GAP: f32 = 34.0;

pub fn view(ui: &mut Ui, range: &Range, r: &Outcome) {
    panel(ui, ("result", r.n), col().pads(34.0, 26.0, 34.0, 20.0), |ui| {
        row().gap(GAP).align(Align::Start).show(ui, |ui| {
            if r.drill == Drill::Course {
                splits(ui, r)
            } else {
                miss::view(ui, r)
            }
            facts(ui, range, r);
        });
        if let Some(tip) = r.tip {
            sensitivity(ui, tip, r.tried);
        }
        foot(ui, range, r);
    });
}

/// A name, and what it is at the far end.
fn fact(ui: &mut Ui, name: &str, value: std::fmt::Arguments, color: (Color, Color)) {
    let style = text_of(20.0);
    row().key(name).justify(Justify::Between).show(ui, |ui| {
        kit::on_panel(name, style, color.0).show(ui);
        kit::count_on_panel(value, style, color.1).show(ui);
    });
}

fn facts(ui: &mut Ui, range: &Range, r: &Outcome) {
    let o = kit::over();
    let (timed, duel) = (r.drill == Drill::Course, r.level);
    let week = range.week();
    let news = range.week_news().filter(|_| week.is_some());
    // Otherwise it didn't count.
    let is_best = r.is_best && (week.is_none() || matches!(news, Some(WeekNews::Saving | WeekNews::Saved(_))));
    let plain = (o.dim, o.text);
    col().width(SIDE).gap(7.0).show(ui, |ui| {
        row().gap(11.7).align(Align::Center).show(ui, |ui| {
            let style = text_of(26.0);
            art::symbol(ui, r.drill, 32.5, o.text);
            let name = week.map_or(&r.drill.info().name, |w| &words().challenge(w.id()).name);
            kit::on_panel(name, style, o.text).show(ui);
            if let Some((level, _)) = duel {
                kit::count_on_panel(level, style, o.text).margin_left(-5.0).show(ui);
            }
        });
        let large = big(104.0).tracking(-0.02);
        if duel.is_some() {
            against(ui, [r.score as u32, r.against], large);
        } else {
            kit::count_on_panel(Score(r.score, timed), large, o.text).show(ui);
        }
        if let Some((_, next)) = duel {
            let won = r.score > r.against.into();
            fact(ui, "Level", format_args!("{next}"), if won { (o.good, o.good) } else { (o.dim, o.bad) });
        } else if is_best {
            kit::on_panel("New best", big(30.0), o.gold).show(ui);
        } else if let Some(best) = r.best {
            fact(ui, "Best", format_args!("{}", Score(best, timed)), plain);
        }
        medals(ui, r);
        if let Some(news) = news {
            standing(ui, news, r.medal);
        }
        if !timed && r.shots > 0 {
            let share = (100.0 * f64::from(r.landed) / f64::from(r.shots)).round();
            fact(ui, "Accuracy", format_args!("{share}%"), plain);
        }
        let cover = r.marks.iter().filter(|m| m.wall).count();
        if cover > 0 {
            fact(ui, "Hit cover", format_args!("{cover}"), plain);
        }
        if let Some(took) = r.per_hit {
            fact(ui, "Per hit", format_args!("{took:.2} s"), plain);
        }
        if timed && r.falls > 0 {
            fact(ui, "Falls", format_args!("{}", r.falls), plain);
        }
    });
}

fn medals(ui: &mut Ui, r: &Outcome) {
    let o = kit::over();
    row().justify(Justify::Between).margin_top(10.0).margin_bottom(10.0).show(ui, |ui| {
        for (m, limit) in (1u8..).zip(r.limits) {
            col().key(m).align(Align::Center).gap(5.0).show(ui, |ui| {
                art::medal(ui, m, r.medal >= m, 42.0);
                kit::count_on_panel(limit, text_of(16.667), o.dim).show(ui);
            });
        }
    });
}

/// What became of the run on the server.
fn standing(ui: &mut Ui, news: &WeekNews, medal: u8) {
    let o = kit::over();
    let bad = |ui: &mut Ui, s: &str| _ = text(s, text_of(22.0)).color(o.bad).show(ui);
    let style = text_of(26.0);
    let stands = match news {
        WeekNews::Saving => {
            row().gap(10.0).align(Align::Center).justify(Justify::Between).show(ui, |ui| {
                kit::on_panel("Saving", style, o.text).show(ui);
                busy(ui, style.size);
            });
            return;
        }
        WeekNews::OldGame => return bad(ui, OLD_GAME),
        WeekNews::TooLong => return bad(ui, TOO_LONG),
        WeekNews::Away => return bad(ui, "No connection, not saved"),
        WeekNews::SignedOut => return bad(ui, "You were signed out, not saved"),
        WeekNews::Refused => return bad(ui, "This run didn’t count"),
        WeekNews::Saved(stands) | WeekNews::Kept(stands) => stands,
    };
    row().align(Align::Center).justify(Justify::Between).show(ui, |ui| {
        let place = Nth(stands.place);
        let before = match stands {
            s if s.over => "Last week: ",
            s if s.guest => "You’d be ",
            _ => "",
        };
        row().show(ui, |ui| {
            if !before.is_empty() {
                kit::on_panel(before, style, o.text).show(ui);
            }
            kit::count_on_panel(place, style, o.text).show(ui);
        });
        let coins = if stands.guest { words().coins[usize::from(medal)] } else { stands.paid };
        if coins > 0 {
            row().gap(7.8).align(Align::Center).show(ui, |ui| {
                kit::count_on_panel(format_args!("+{}", Grouped(coins)), style, o.text).show(ui);
                icon(kit::COIN, 1.3 * style.size).show(ui);
            });
        }
    });
}

/// "1,250".
struct Grouped(u64);

impl std::fmt::Display for Grouped {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.0 < 1000 { write!(f, "{}", self.0) } else { write!(f, "{},{:03}", self.0 / 1000, self.0 % 1000) }
    }
}

/// The three squares that hop while something is on its way.
fn busy(ui: &mut Ui, size: f32) {
    let o = kit::over();
    let side = 0.42 * size;
    let (calm, now) = (ui.reduced_motion(), ui.now());
    if !calm {
        ui.keep_animating();
    }
    ui.canvas(block().size(3.0 * side + 0.6 * size, 1.2 * size), |p, room| {
        for i in 0..3 {
            let t = ((now - f64::from(i) * 0.12) / 0.9).rem_euclid(1.0) as f32;
            // Up in the first third of its time, down in the second.
            let up = if calm { 0.0 } else { (1.0 - (t / 0.3 - 1.0).abs()).max(0.0) };
            let up = up * up * (3.0 - 2.0 * up) * 0.45 * size;
            p.fill(rect(i as f32 * (side + 0.3 * size), (room.y - side) / 2.0 - up, side, side), o.text);
        }
    });
}

fn sensitivity(ui: &mut Ui, tip: f64, tried: bool) {
    let o = kit::over();
    let style = text_of(24.0);
    let el = row().margin_top(14.0).pads(0.0, 14.0, 0.0, 0.0).edge_top(1.0, o.text.alpha(0.14));
    el.gap(14.4).align(Align::Center).show(ui, |ui| {
        kit::on_panel("Sensitivity", style, o.text).show(ui);
        kit::count_on_panel(format_args!("{}%", Signed((tip * 100.0).round(), 0)), style, o.gold).show(ui);
        spring(ui);
        cap(ui, "Enter", 24.0);
        kit::on_panel(if tried { "Undo" } else { "Try" }, style, o.text).margin_left(-2.4).show(ui);
    });
}

fn foot(ui: &mut Ui, range: &Range, r: &Outcome) {
    let o = kit::over();
    let style = text_of(20.0);
    let guest = range.week_news().is_some_and(WeekNews::is_guest) && range.week().is_some();
    row().margin_top(18.0).min_height(42.0).gap(32.0).align(Align::Center).show(ui, |ui| {
        if r.drill == Drill::Warmup {
            take(ui, "Play", 30.0);
        }
        let list = if range.week().is_some() { "Leaderboard" } else { "Drills" };
        let again = (What::Letter(Does::Chat), "Again", range.keys().restart);
        for (what, word, bind) in [again, (What::Do(Does::Scores), list, range.keys().list)] {
            row().key(word).gap(10.0).align(Align::Center).show(ui, |ui| {
                cap_of(ui, what, bind, 20.0);
                kit::on_panel(word, style, o.text).show(ui);
            });
        }
        if guest {
            spring(ui);
            take(ui, "Register", 26.0);
        }
    });
}

/// The course: what each part took, and a stroke where that was in our best run.
fn splits(ui: &mut Ui, r: &Outcome) {
    let o = kit::over();
    let style = text_of(24.0);
    let most = r.splits.iter().fold(1.0, |m: f64, s| m.max(s.time).max(s.best.unwrap_or(0.0)));
    col().size(miss::SIZE.x, miss::SIZE.y).justify(Justify::Center).gap(14.0).show(ui, |ui| {
        for s in &r.splits {
            row().key(s.part).gap(16.8).align(Align::Center).show(ui, |ui| {
                let name = tables().parts.get(s.part).map_or(s.part, String::as_str);
                kit::on_panel(name, style, o.text).width(86.4).rigid().show(ui);
                let color = match s.best {
                    None => o.text,
                    Some(best) if s.time <= best => o.good,
                    Some(_) => o.bad,
                };
                ui.canvas(block().expand(1.0).height(20.0), |p, size| {
                    let at = |t: f64| (t / most) as f32 * size.x;
                    p.fill(rect(0.0, 0.0, at(s.time), size.y), color);
                    if let Some(best) = s.best {
                        p.fill(rect(at(best), -4.0, 2.0, size.y + 8.0), o.text);
                    }
                });
                kit::count_on_panel(format_args!("{:.2}", s.time), style, o.text).right().width(72.0).rigid().show(ui);
            });
        }
    });
}
