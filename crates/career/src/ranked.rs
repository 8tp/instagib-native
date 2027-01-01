//! Ranked: our rating and what the next rank needs, Find match, duels going on now, and the ladder.
//! `src/screens/Ranked.tsx` and its live page.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_items::count;
use ig_shell::kit::{self, CREAM, LABEL, MID, TEXT, Tone, big, slab, symbols};
use ig_shell::{Ask, Cx, Page};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::You;
use crate::art::RANK;
use crate::board::{List, RANKED_HEADS, duelists};
use crate::known::{Rank, known, paint, slab_color};
use crate::line::RankedLine;
use crate::parts::{INK, ROW, backdrop, bar, count_on_picture, scroller, stand, waiting};
use crate::progress::same;
use crate::rows::{self, Cols, GO_WIDE};
use crate::weekly::ordinal;
use crate::wire::{Duelist, LADDER, Ladder, Season};

/// So often we ask who plays, in seconds.
const DUELS: f64 = 3.0;
/// With fewer players than this the ranks to climb fill the page.
const FEW: usize = 4;

/// Two who play ranked just now.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Live {
    id: String,
    map_id: String,
    players: Vec<Player>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
struct Player {
    name: String,
    #[serde(default)]
    frags: i32,
}

#[derive(Default)]
pub struct Ranked {
    duels: Vec<Live>,
    asked: f64,
    shown: Option<Shown>,
}

struct Shown {
    from: Arc<Ladder>,
    turn: u32,
    list: List,
    me: Option<Me>,
    /// What is said of the season.
    season: Vec<String>,
}

/// Our rating in words.
#[derive(Debug, PartialEq)]
struct Me {
    /// None: still placing.
    rank: Option<&'static Rank>,
    number: String,
    next: String,
    at: f32,
    words: Vec<String>,
}

impl Ranked {
    pub fn opened(&mut self, cx: &mut Cx) {
        *self = Ranked { asked: f64::MIN, ..Ranked::default() };
        cx.desk.refresh(LADDER);
    }

    pub fn heard(&mut self, kind: &str, message: &Value) -> bool {
        if kind != "ranked-rooms" {
            return false;
        }
        let rooms = message.get("rooms").map(Vec::<Live>::deserialize);
        self.duels = rooms.and_then(Result::ok).unwrap_or_default();
        self.duels.retain(|d| d.players.len() == 2);
        self.duels.truncate(3);
        true
    }

    fn look(&mut self, cx: &mut Cx, you: &You) -> Option<Trouble> {
        let seen = cx.desk.get::<Ladder>(LADDER);
        let kept = self.shown.as_ref().filter(|s| s.turn == you.turn).map(|s| &s.from);
        if !matches!(kept, Some(a) if same(Some(a), &seen.now)) {
            self.shown = seen.now.map(|from| Shown {
                turn: you.turn,
                list: duelists(&from, you),
                me: you.signed.then(|| of(from.me.as_ref())),
                season: from.season.as_ref().filter(|_| you.signed).map(season).unwrap_or_default(),
                from,
            });
        }
        seen.trouble
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, you: &You, line: &mut RankedLine) {
        let kit::Room { w, h, edge } = kit::room(ui);
        backdrop(ui);
        let trouble = self.look(cx, you);
        if cx.online && cx.now - self.asked > DUELS {
            self.asked = cx.now;
            cx.ask(Ask::Say(json!({ "type": "ranked-rooms" })));
        }
        stand(ui, cx, &you.name, &you.looks, vec2(edge + 190.0, h - 158.0), 326.0);
        if kit::top_bar(ui, "Ranked") {
            cx.ask(Ask::Back);
        }
        if let Some(me) = self.shown.as_ref().and_then(|s| s.me.as_ref()) {
            me.view(ui, edge);
        }
        find(ui, cx, you, line);

        let left = edge + 440.0;
        let wide = w - left - edge;
        col().at(left, 104.0).size(wide, h - 104.0).show(ui, |ui| {
            let mut room = h - 104.0 - 14.0;
            if line.searching.is_some_and(|s| s.alone(cx.clock)) {
                row().height(46.0).gap(16.0).margin_bottom(18.0).rigid().show(ui, |ui| {
                    kit::on_picture("Nobody else is looking right now", MID).show(ui);
                    spring(ui);
                    if slab("Play meanwhile").tone(Tone::Paper).sym(symbols::PLAY).show(ui).clicked {
                        cx.sound("go");
                        cx.ask(Ask::Online(None));
                    }
                });
                room -= 64.0;
            }
            if let Some(s) = self.shown.as_ref().filter(|s| !s.season.is_empty()) {
                season_line(ui, s);
                room -= 28.0;
            }
            for d in &self.duels {
                if live(ui, d) {
                    cx.ask(Ask::Watch(d.id.clone()));
                }
            }
            room -= 58.0 * self.duels.len() as f32;
            block().height(14.0).rigid().leaf(ui);
            let Some(s) = &self.shown else {
                if waiting(ui, trouble.as_ref()) {
                    cx.desk.refresh(LADDER);
                }
                return;
            };
            s.list(ui, Cols { heads: &RANKED_HEADS, act: 0.0, wide }, room, you);
        });
    }
}

/// The one button: look for a match, stop looking, or wait after two that were found and not taken.
fn find(ui: &mut Ui, cx: &mut Cx, you: &You, ranked: &mut RankedLine) {
    let wait = ranked.again.map_or(0.0, |a| ((a - cx.clock) / 1000.0).ceil().max(0.0)) as u32;
    let since = ranked.searching.map(|s| minutes(cx.clock - s.since));
    if wait > 0 || since.is_some() {
        ui.wake_at(ui.now() + 0.2);
    }
    let tone = if since.is_some() { Tone::Plum } else { Tone::Yellow };
    let r = rows::go(ui, tone, 112.0).off(wait > 0 && since.is_none()).holding(ui, |ui, cloth| {
        let word = if since.is_some() { "Cancel" } else { "Find match" };
        line(word, big(65.4)).color(cloth.ink).at(18.0, 27.0).show(ui);
        let (beside, top) = match &since {
            Some(since) => (since.clone(), 47.0),
            None if wait > 0 => (wait.to_string(), 34.0),
            None => return,
        };
        let el = block().inset(Len::Auto, top, 18.0, Len::Auto);
        el.show(ui, |ui| number(beside, big(42.0)).color(cloth.ink).show(ui));
    });
    if !r.clicked {
        return;
    }
    if since.is_some() {
        cx.sound("back");
        return ranked.cancel(cx);
    }
    cx.sound("go");
    if !you.signed {
        return cx.open(Page::Account);
    }
    ranked.join(cx);
}

/// "1:05".
pub fn minutes(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

fn live(ui: &mut Ui, d: &Live) -> bool {
    let one = slab("").key(&d.id).sym(symbols::EYE).small().min_height(44.0).margin_bottom(14.0);
    let r = one.holding(ui, |ui, cloth| {
        let [a, b] = &d.players[..] else { return };
        let name = |ui: &mut Ui, name: &str| _ = line(name, LABEL).color(cloth.ink).show(ui);
        name(ui, &a.name);
        number(a.frags, LABEL).color(cloth.ink).show(ui);
        name(ui, "–");
        number(b.frags, LABEL).color(cloth.ink).margin_left(10.0).show(ui);
        name(ui, &b.name);
        spring(ui);
        line(known().map(&d.map_id), TEXT).color(cloth.ink.fade(0.85)).show(ui);
    });
    r.clicked
}

fn season_line(ui: &mut Ui, s: &Shown) {
    row().height(24.0).gap(26.0).margin_bottom(4.0).rigid().show(ui, |ui| {
        for words in &s.season {
            kit::on_picture(words, LABEL).show(ui);
        }
    });
}

fn season(s: &Season) -> Vec<String> {
    let title = if s.games < s.title_at {
        format!("{} title: {} of {} {}", s.name, s.games, s.title_at, if s.title_at == 1 { "match" } else { "matches" })
    } else {
        format!("{} title earned", s.name)
    };
    let last = s.last.as_ref().map(|l| format!("{}: {}", l.name, l.tier));
    [title].into_iter().chain(last).collect()
}

/// None: with an account, and not a match played.
fn of(d: Option<&Duelist>) -> Me {
    let none = Duelist { provisional: true, ..Duelist::default() };
    let d = d.unwrap_or(&none);
    let several = |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let mut words = vec![several(d.wins, "win", "wins"), several(d.losses, "loss", "losses")];
    if d.streak.abs() > 1 {
        let what = if d.streak > 0 { "wins" } else { "losses" };
        words.push(format!("{} {what} in a row", d.streak.abs()));
    }
    let placement = known().career.placement;
    let rating = d.rating.filter(|_| !d.provisional);
    let Some(rating) = rating else {
        let at = d.games as f32 / placement.max(1) as f32;
        return Me { rank: None, number: format!("{} of {placement}", d.games), next: String::new(), at, words };
    };
    if d.rank > 0 {
        words.insert(0, format!("{}{}", d.rank, ordinal(d.rank)));
    }
    let (rank, next) = (known().rank(rating), known().next_rank(rating));
    Me {
        rank: Some(rank),
        number: count(rating.max(0.0) as u64),
        next: next.map_or(String::new(), |n| format!("{} {}", n.name, count(n.min as u64))),
        at: next.map_or(1.0, |n| ((rating - rank.min) / (n.min - rank.min)) as f32),
        words,
    }
}

impl Me {
    fn view(&self, ui: &mut Ui, edge: f32) {
        col().at(edge, 104.0).width(GO_WIDE).gap(10.0).show(ui, |ui| {
            row().gap(15.6).height(52.0).show(ui, |ui| {
                let color = self.rank.map_or(CREAM, Rank::color);
                icon(RANK, 49.0).color(color).show(ui);
                let name = self.rank.map_or("Placement", |r| &r.name);
                kit::on_picture(name, big(52.0)).show(ui);
            });
            row().height(42.0).align(Align::End).show(ui, |ui| {
                count_on_picture(&self.number, big(42.0)).show(ui);
                spring(ui);
                kit::on_picture(&self.next, LABEL).margin_bottom(1.0).show(ui);
            });
            bar(ui, block().height(12.0), self.at);
            row().gap(16.0).height(24.0).show(ui, |ui| {
                for words in &self.words {
                    kit::on_picture(words, LABEL).show(ui);
                }
            });
        });
    }
}

impl Shown {
    fn list(&self, ui: &mut Ui, cols: Cols, room: f32, you: &You) {
        let id = Id::global("career-ranked");
        if self.list.rows.len() >= FEW {
            rows::heads(ui, cols);
            let foot = if self.list.mine.is_some() { rows::MINE } else { 0.0 };
            rows::rows(ui, id, &self.list.rows, cols, room - 28.0 - foot);
            if let Some(mine) = &self.list.mine {
                rows::mine(ui, mine, cols, |_| ());
            }
            return;
        }
        let some = !self.list.rows.is_empty();
        let ours = self.me.as_ref().and_then(|me| me.rank);
        scroller(ui, Id::global("career-ranks"), col().size(cols.wide + 16.0, room).pads(0.0, 0.0, 16.0, 24.0), |ui| {
            if some {
                rows::heads(ui, cols);
                rows::rows(ui, id, &self.list.rows, cols, 4.0 * 58.0);
                if let Some(mine) = &self.list.mine {
                    rows::mine(ui, mine, cols, |_| ());
                }
            }
            if ours.is_none() {
                let words = format!("Your rank after {} matches", known().career.placement);
                let above = if some { 16.0 } else { 0.0 };
                kit::on_picture(&words, LABEL).margin_top(above).margin_bottom(10.0).show(ui);
            }
            // Smaller under a table.
            let (high, sym, size) = if some { (41.0, 28.0, 26.0) } else { (70.0, 40.0, 34.4) };
            let above = if some && ours.is_some() { 18.0 } else { 0.0 };
            col().gap(if some { 4.0 } else { 6.0 }).pads(0.0, 5.0 + above, 0.0, 0.0).rigid().show(ui, |ui| {
                for r in &known().career.ranks {
                    let here = ours.is_some_and(|o| o.name == r.name);
                    let (ground, ink) =
                        if here { (slab_color(paint(&you.name, &you.looks)), INK) } else { (ROW, CREAM) };
                    let el = row().key(&r.name).height(high).round(4.0).fill(ground).pads(0.0, 0.0, 24.0, 0.0);
                    el.show(ui, |ui| {
                        row().width(64.0).rigid().justify(Justify::Center).show(ui, |ui| {
                            icon(RANK, sym).color(r.color()).show(ui);
                        });
                        line(&r.name, big(size)).color(ink).show(ui);
                        spring(ui);
                        if r.min > 0.0 {
                            let least = count(r.min as u64);
                            number(least, big(if some { 26.0 } else { 32.0 })).color(ink).show(ui);
                        }
                    });
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rating_is_said_with_what_the_next_rank_needs() {
        let d = Duelist {
            rank: 48,
            rating: Some(1284.0),
            games: 50,
            wins: 32,
            losses: 18,
            streak: 3,
            ..Default::default()
        };
        let me = of(Some(&d));
        assert_eq!(
            (me.rank.unwrap().name.as_str(), me.number.as_str(), me.next.as_str()),
            ("Gold", "1,284", "Platinum 1,400")
        );
        assert_eq!(me.words, ["48th", "32 wins", "18 losses", "3 wins in a row"]);
        assert!((me.at - 0.42).abs() < 1e-4);
    }

    #[test]
    fn nobody_is_told_a_rating_before_the_first_matches_are_played() {
        let d =
            Duelist { rating: None, games: 2, wins: 1, losses: 1, streak: -1, provisional: true, ..Default::default() };
        let me = of(Some(&d));
        assert_eq!((me.rank, me.number.as_str(), me.words.len()), (None, "2 of 5", 2));
        assert_eq!(of(None).number, "0 of 5");
    }
}
