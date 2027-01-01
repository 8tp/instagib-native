//! The leaderboard: the best three on the podium, everybody in the list, and we at the bottom when we
//! are further down. `src/screens/Leaderboard.tsx` and its live page.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_items::count;
use ig_shell::kit::{self, Symbol, symbols};
use ig_shell::podium::Podium;
use ig_shell::{Ask, Cx};

use crate::You;
use crate::known::known;
use crate::parts::{backdrop, nothing, tab, waiting};
use crate::progress::same;
use crate::rows::{self, Cols, Head, Line, Row, head};
use crate::wire::{Board, Duelist, Entry, LADDER, Ladder};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum When {
    #[default]
    All,
    Week,
    Day,
    Ranked,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Sort {
    #[default]
    Kills,
    Wins,
    Kd,
    Accuracy,
}

const SORTS: [(Sort, &str, &str, f32); 4] = [
    (Sort::Kills, "kills", "Kills", 112.0),
    (Sort::Wins, "wins", "Wins", 104.0),
    (Sort::Kd, "kd", "K/D", 96.0),
    (Sort::Accuracy, "accuracy", "Accuracy", 124.0),
];

pub const RANKED_HEADS: [Head; 3] = [head("Rating", 110.0), head("Wins", 90.0), head("Losses", 90.0)];

#[derive(Default)]
pub struct Boards {
    when: When,
    sort: Sort,
    shown: Option<Shown>,
}

/// An answer, as it is shown.
struct Shown {
    from: From,
    turn: u32,
    list: List,
}

enum From {
    Board(Arc<Board>, Sort),
    Ladder(Arc<Ladder>),
}

/// Rows, whoever stands on the podium, and our own row when it is not among them.
#[derive(Default)]
pub struct List {
    pub rows: Vec<Row>,
    top: Podium,
    pub mine: Option<Line>,
}

impl Boards {
    pub fn opened(&mut self, cx: &mut Cx) {
        *self = Boards::default();
        cx.desk.refresh("/leaderboard?");
        cx.desk.refresh(LADDER);
    }

    fn path(&self) -> String {
        let window = match self.when {
            When::All => "all",
            When::Week => "weekly",
            When::Day => "daily",
            When::Ranked => return LADDER.into(),
        };
        let sort = SORTS.iter().find(|s| s.0 == self.sort).map_or("kills", |s| s.1);
        format!("/leaderboard?sort={sort}&window={window}&limit=25&for=career")
    }

    fn look(&mut self, cx: &mut Cx, you: &You) -> Option<Trouble> {
        let (path, sort) = (self.path(), self.sort);
        let kept = self.shown.as_ref().filter(|s| s.turn == you.turn).map(|s| &s.from);
        if self.when == When::Ranked {
            let seen = cx.desk.get::<Ladder>(&path);
            if !matches!(kept, Some(From::Ladder(a)) if same(Some(a), &seen.now)) {
                let shown = |l: Arc<Ladder>| Shown { turn: you.turn, list: duelists(&l, you), from: From::Ladder(l) };
                self.shown = seen.now.map(shown);
            }
            return seen.trouble;
        }
        let seen = cx.desk.get::<Board>(&path);
        if !matches!(kept, Some(From::Board(a, s)) if *s == sort && same(Some(a), &seen.now)) {
            let shown =
                |b: Arc<Board>| Shown { turn: you.turn, list: players(&b, sort, you), from: From::Board(b, sort) };
            self.shown = seen.now.map(shown);
        }
        seen.trouble
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, you: &You) {
        let kit::Room { w, h, edge } = kit::room(ui);
        backdrop(ui);
        let trouble = self.look(cx, you);
        let floor = vec2(edge - 8.0, h - 30.0);
        match &self.shown {
            Some(s) => rows::podium(ui, floor, 404.0, &s.list.top),
            None => rows::podium(ui, floor, 404.0, &Podium::default()),
        }
        if kit::top_bar(ui, "Leaderboard") {
            cx.ask(Ask::Back);
        }
        let left = edge + 440.0;
        let wide = w - left - edge;
        let list = Id::global("career-board");
        let before = (self.when, self.sort);
        col().at(left, 104.0).size(wide, h - 104.0).show(ui, |ui| {
            row().gap(10.0).height(42.0).rigid().show(ui, |ui| {
                let tabs: [(When, Option<Symbol>, &str); 4] = [
                    (When::All, None, "All time"),
                    (When::Week, None, "This week"),
                    (When::Day, None, "Today"),
                    (When::Ranked, Some(symbols::RANKED), "Ranked"),
                ];
                let mut shoulders = kit::Shoulders::default();
                for (i, (when, sym, label)) in tabs.into_iter().enumerate() {
                    let r = tab(ui, i, when == before.0, sym, label, 0);
                    if r.clicked {
                        self.when = when;
                    }
                    shoulders.one(r.id, when == before.0);
                }
                if let Some(to) = shoulders.lead(ui, false) {
                    self.when = tabs[to].0;
                }
            });
            block().height(14.0).rigid().leaf(ui);
            let sorted = SORTS.map(|(s, _, label, wide)| Head { sort: Some(s == self.sort), ..head(label, wide) });
            let ranked = self.when == When::Ranked;
            let heads: &[Head] = if ranked { &RANKED_HEADS } else { &sorted };
            let cols = Cols { heads, act: 0.0, wide };
            if let Some(i) = rows::heads(ui, cols)
                && !ranked
            {
                self.sort = SORTS[i].0;
            }
            let Some(s) = &self.shown else {
                if waiting(ui, trouble.as_ref()) {
                    cx.desk.refresh(&self.path());
                }
                return;
            };
            let foot = if s.list.mine.is_some() { rows::MINE } else { 0.0 };
            if s.list.rows.is_empty() {
                nothing(ui, "Nobody yet", |_| ());
            } else {
                let head = if ranked { 28.0 } else { 50.0 };
                rows::rows(ui, list, &s.list.rows, cols, h - 160.0 - head - foot);
            }
            if let Some(mine) = &s.list.mine {
                rows::mine(ui, mine, cols, |_| ());
            }
        });
        if before != (self.when, self.sort) {
            ui.scroll_to(list, Vec2::ZERO, false);
            ui.again();
        }
    }
}

fn players(b: &Board, sort: Sort, you: &You) -> List {
    let cells = |e: &Entry| {
        // None of any match with enough shots is a dash, not 0%.
        let accuracy = e.best_accuracy.unwrap_or(0.0).round();
        let accuracy = if accuracy > 0.0 { format!("{accuracy}%") } else { "–".into() };
        let kd = e.total_kills as f64 / e.total_deaths.max(1) as f64;
        vec![count(e.total_kills), count(e.total_wins), format!("{kd:.2}"), accuracy]
    };
    let at = SORTS.iter().position(|s| s.0 == sort).unwrap_or(0);
    // Who has played too little has no place by these two, and is told how little.
    let floor = |e: &Entry| {
        let (has, what) = match sort {
            Sort::Kd => (e.total_kills, "kills"),
            Sort::Accuracy => (e.total_games, "matches"),
            _ => return None,
        };
        let least = known().card.floor.get(SORTS[at].1)?.least;
        (has < u64::from(least)).then(|| format!("{has} / {least} {what}"))
    };
    let one = |place: usize, e: &Entry| {
        let line = Line::new(place, &e.user_name, &e.looks, you, you.is(&e.user_name));
        let mut line = line.marked(e.admin, e.verified).cells(cells(e));
        line.note = if place == 0 { floor(e) } else { None };
        line
    };
    let all = &b.leaderboard;
    let listed = all.iter().any(|e| you.is(&e.user_name));
    List {
        rows: all.iter().zip(1..).map(|(e, n)| Row::One(one(n, e))).collect(),
        top: winners(all.iter().map(|e| (e.user_name.as_str(), &e.looks, cells(e).swap_remove(at))), you),
        mine: b.you.as_ref().filter(|_| !listed).map(|y| one(y.rank, &y.entry)),
    }
}

fn winners<'a>(all: impl Iterator<Item = (&'a str, &'a ig_items::Loadout, String)>, you: &'a You) -> Podium {
    Podium::new(all.take(3).map(|(name, looks, big)| (name, you.looks_of(name, looks), big)))
}

/// The ladder of ranked, here and on its own page.
pub fn duelists(l: &Ladder, you: &You) -> List {
    let rating = |d: &Duelist| {
        // None before the placement matches are played.
        let placed = d.wins + d.losses >= known().career.placement;
        d.rating.filter(|_| placed).map_or("–".into(), |r| count(r.max(0.0) as u64))
    };
    let one = |place: usize, d: &Duelist| {
        let line = Line::new(place, &d.user_name, &d.looks, you, you.is(&d.user_name));
        line.marked(d.admin, d.verified).cells(vec![rating(d), d.wins.to_string(), d.losses.to_string()])
    };
    let listed = l.entries.iter().any(|d| you.is(&d.user_name));
    List {
        rows: l.entries.iter().zip(1..).map(|(d, n)| Row::One(one(n, d))).collect(),
        top: winners(l.entries.iter().map(|d| (d.user_name.as_str(), &d.looks, rating(d))), you),
        mine: l.me.as_ref().filter(|me| !me.provisional && !listed).map(|me| one(me.rank, me)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire;

    fn entry(name: &str, kills: u64, deaths: u64) -> Entry {
        Entry { user_name: name.into(), total_kills: kills, total_deaths: deaths, ..Entry::default() }
    }

    fn first(list: &List) -> &Line {
        let Some(Row::One(line)) = list.rows.first() else { panic!("nobody") };
        line
    }

    #[test]
    fn we_stand_below_only_when_we_are_not_in_the_list() {
        let you = You { name: "me".into(), signed: true, ..You::default() };
        let mine = Some(wire::You { rank: 40, entry: entry("me", 3, 0) });
        let mut b = Board { leaderboard: vec![entry("a", 1284, 1000), entry("b", 7, 0)], you: mine };
        let list = players(&b, Sort::Kills, &you);
        assert_eq!(first(&list).cells, ["1,284", "0", "1.28", "–"]);
        assert_eq!((list.top.people(), list.mine.map(|m| m.place)), (2, Some(40)));
        b.leaderboard.push(entry("me", 3, 0));
        assert!(players(&b, Sort::Kills, &you).mine.is_none());
    }

    #[test]
    fn whoever_played_too_little_is_told_how_little() {
        let mine = Some(wire::You { rank: 0, entry: entry("me", 3, 0) });
        let b = Board { leaderboard: vec![], you: mine };
        let note = |sort| players(&b, sort, &You::default()).mine.unwrap().note;
        let least = known().card.floor["kd"].least;
        assert_eq!((note(Sort::Kills), note(Sort::Kd)), (None, Some(format!("3 / {least} kills"))));
    }

    #[test]
    fn nobody_is_rated_before_the_first_matches_are_played() {
        let one =
            |wins, provisional| Duelist { rating: Some(1284.4), wins, provisional, rank: 9, ..Duelist::default() };
        let l = Ladder { entries: vec![one(5, false)], me: Some(one(2, true)), ..Ladder::default() };
        let list = duelists(&l, &You::default());
        assert_eq!(first(&list).cells, ["1,284", "5", "0"]);
        assert!(list.mine.is_none());
        let l = Ladder { entries: vec![one(4, false)], me: Some(one(6, false)), ..Ladder::default() };
        let list = duelists(&l, &You::default());
        assert_eq!((first(&list).cells[0].as_str(), list.mine.as_ref().map(|m| m.place)), ("–", Some(9)));
    }
}
