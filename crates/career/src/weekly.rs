//! The weekly challenge: its name and Play with the best three on it, and everybody's best run. What
//! a medal takes stands in the list between the players. `src/screens/Weekly.tsx` and its live page.

use std::cmp::Ordering;
use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::{Seen, Trouble};
use ig_shell::kit::{self, CONTROL, LABEL, MID, TEXT, Tone, big, slab};
use ig_shell::{Ask, Cx, Page};

use crate::You;
use crate::known::{Challenge, known};
use crate::parts::{backdrop, coins_in, link, waiting};
use crate::progress::same;
use crate::rows::{self, Cols, GO_WIDE, Head, Line, Mark, Row, Winner, head};
use crate::when::{day, run_seconds, run_time, time_left, week_start};
use crate::wire::{Older, Race, WEEK, Week};

const WEEK_MS: f64 = 604_800_000.0;

#[derive(Default)]
pub struct Weekly {
    /// A week that is over, or this one.
    past: Option<Older>,
    shown: Option<Shown>,
    /// This week ended, at this time, and was asked for anew.
    turned: f64,
}

/// An answer, as it is shown.
struct Shown {
    from: From,
    turn: u32,
    challenge: Option<&'static Challenge>,
    picture: String,
    /// The days of a week that is over.
    days: String,
    heads: Vec<Head<'static>>,
    rows: Vec<Row>,
    top: Vec<Winner>,
    /// Ours, further down than the list goes, or a guest's.
    mine: Option<Line>,
    /// A guest's run counts once they sign up, and brings this much.
    guest: Option<u64>,
    older: Option<Older>,
}

enum From {
    Week(Arc<Week>),
    Race(Arc<Race>),
}

impl Weekly {
    pub fn opened(&mut self, cx: &mut Cx) {
        *self = Weekly::default();
        cx.desk.refresh(WEEK);
    }

    fn path(&self) -> String {
        match self.past {
            None => WEEK.into(),
            Some(Older { week, race: false }) => format!("/weekly?week={week}&for=career"),
            Some(Older { week, race: true }) => format!("/weekly/race?week={week}&for=career"),
        }
    }

    /// The newest answer, and what stands in its way.
    fn look(&mut self, cx: &mut Cx, you: &You) -> Option<Trouble> {
        let path = self.path();
        let past = self.past.is_some();
        let kept = self.shown.as_ref().filter(|s| s.turn == you.turn).map(|s| &s.from);
        let trouble = if self.past.is_some_and(|p| p.race) {
            let Seen { now, trouble, .. } = cx.desk.get::<Race>(&path);
            let known = matches!((kept, &now), (Some(From::Race(a)), Some(b)) if Arc::ptr_eq(a, b));
            if !known {
                self.shown = now.map(|r| Shown::race(r, you));
            }
            trouble
        } else {
            let Seen { now, trouble, .. } = cx.desk.get::<Week>(&path);
            let known = matches!(kept, Some(From::Week(a)) if same(Some(a), &now));
            if !known {
                self.shown = now.map(|w| Shown::week(w, you, past));
            }
            trouble
        };
        // Monday, with the page open.
        if let Some(Shown { from: From::Week(w), .. }) = &self.shown
            && !past
            && w.ends > 0.0
            && cx.clock > w.ends + 1500.0
            && self.turned != w.ends
        {
            self.turned = w.ends;
            cx.desk.refresh(WEEK);
        }
        trouble
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, you: &You) {
        let kit::Room { w, h, edge } = kit::room(ui);
        backdrop(ui);
        let trouble = self.look(cx, you);
        if kit::top_bar(ui, "Weekly challenge") {
            match self.past.take() {
                Some(_) => self.shown = None,
                None => cx.ask(Ask::Back),
            }
            return ui.again();
        }
        if self.beside_title(ui, cx.clock, edge) {
            return ui.again();
        }
        let left = edge + 440.0;
        if let Some(s) = &self.shown {
            if self.past.is_some() {
                s.what(ui, edge);
                rows::podium(ui, vec2(edge - 8.0, h - 30.0), 404.0, &s.top);
            } else if s.play(ui, h) {
                cx.sound("go");
                cx.open(Page::Training);
            }
        }
        let me = cx.desk.me();
        let stranger = me.known && !me.signed_in() && !me.guest;
        if stranger && self.past.is_none() {
            let at = block().inset(edge, Len::Auto, Len::Auto, 14.0);
            let mut read = false;
            at.show(ui, |ui| read = link(ui, "Privacy"));
            if read {
                let page = format!("{}/privacy", cx.desk.site());
                cx.ask(Ask::Browse(page));
            }
        }

        col().at(left, 104.0).size(w - left - edge, h - 104.0).show(ui, |ui| {
            let Some(s) = &self.shown else {
                if waiting(ui, trouble.as_ref()) {
                    cx.desk.refresh(&self.path());
                }
                return;
            };
            let act = if s.guest.is_some() { 184.0 } else { 0.0 };
            let cols = Cols { heads: &s.heads, act, wide: w - left - edge };
            rows::heads(ui, cols);
            let foot = if s.mine.is_some() { rows::MINE } else { 0.0 };
            rows::rows(ui, Id::global("career-week"), &s.rows, cols, h - 132.0 - foot);
            let Some(mine) = &s.mine else { return };
            rows::mine(ui, mine, cols, |ui| {
                let Some(coins) = s.guest else { return };
                let one = slab("Register").tone(Tone::Yellow).small().style(CONTROL).pad(12.0).min_height(36.0);
                let r = one.margin_top(-4.0).holding(ui, |ui, cloth| {
                    if coins > 0 {
                        coins_in(ui, coins, CONTROL, cloth.ink, false);
                    }
                });
                if r.clicked {
                    cx.open(Page::Account);
                }
            });
        });
    }

    /// How long it lasts, and the way to the week before. True: another week is shown now.
    fn beside_title(&mut self, ui: &mut Ui, clock: f64, edge: f32) -> bool {
        let Some(s) = &self.shown else { return false };
        let (words, over) = match &s.from {
            From::Week(w) if self.past.is_none() => (time_left(w.ends - clock), false),
            _ => (s.days.clone(), true),
        };
        let older = s.older;
        let mut go = false;
        row().inset(Len::Auto, 32.0, edge, Len::Auto).height(46.0).gap(18.0).show(ui, |ui| {
            kit::on_picture(&words, LABEL).show(ui);
            if older.is_some() {
                go = slab(if over { "Week before" } else { "Last week" }).small().show(ui).clicked;
            }
        });
        if go {
            (self.past, self.shown) = (older, None);
            ui.scroll_to(Id::global("career-week"), Vec2::ZERO, false);
        }
        go
    }
}

impl Shown {
    fn empty(from: From, id: &str, turn: u32) -> Shown {
        let challenge = known().challenge(id);
        let counts = challenge.map_or("", |c| &c.counts);
        Shown {
            from,
            turn,
            challenge,
            picture: format!("career/weekly/{id}"),
            days: String::new(),
            heads: vec![head(counts, 130.0)],
            rows: vec![],
            top: vec![],
            mine: None,
            guest: None,
            older: None,
        }
    }

    fn race(race: Arc<Race>, you: &You) -> Shown {
        let mut s = Shown::empty(From::Race(race.clone()), "race", you.turn);
        s.days = days(race.week);
        s.older = race.older.map(|week| Older { week, race: true });
        s.heads.push(head("Kills", 84.0));
        let score = |ms: Option<f64>| ms.map_or("–".into(), run_time);
        let one = |r: &crate::wire::Racer| {
            let line = Line::new(r.place, &r.name, &r.looks, you, you.is(&r.name));
            line.marked(r.admin, r.verified).cells(vec![score(r.ms), r.kills.to_string()])
        };
        s.rows = race.board.iter().map(|r| Row::One(one(r))).collect();
        s.mine = race.me.as_ref().filter(|me| me.place > race.board.len()).map(one);
        let first = race.board.iter().filter(|r| r.ms.is_some()).take(3).enumerate();
        s.top = first.map(|(i, r)| Winner::new(i, &r.name, you.looks_of(&r.name, &r.looks), score(r.ms))).collect();
        s
    }

    fn week(week: Arc<Week>, you: &You, over: bool) -> Shown {
        let id = week.id.as_str();
        let say = |score: f64| if id == "course" { run_seconds(score) } else { format!("{score}") };
        // On the course less is better.
        let better = |a: f64, b: f64| if id == "course" { a <= b } else { a >= b };
        let mut s = Shown::empty(From::Week(week.clone()), id, you.turn);
        s.days = days(week.week);
        s.older = week.older;
        let marks = if over { vec![] } else { marks(&week, say, better) };
        let mut listed = false;
        for (i, r) in week.board.iter().map(Some).chain([None]).enumerate() {
            s.rows.extend(marks.iter().filter(|(under, _)| *under == i).map(|(_, m)| Row::Mark(m.clone())));
            let Some(r) = r else { break };
            let mine = you.is(&r.name);
            listed |= mine;
            let line = Line::new(i + 1, &r.name, &r.looks, you, mine);
            s.rows.push(Row::One(line.marked(r.admin, r.verified).cells(vec![say(r.score)])));
        }
        if let Some(me) = week.me.as_ref().filter(|me| me.guest || !listed) {
            let mut line = Line::new(me.place, &you.name, &you.looks, you, true).cells(vec![say(me.score)]);
            if me.guest {
                line.label = Some(format!("You’d be {}{}", me.place, ordinal(me.place)));
                s.guest = Some(known().medal_coins.get(me.medal).copied().unwrap_or(0));
            }
            s.mine = Some(line);
        }
        let first = week.board.iter().take(3).enumerate();
        s.top = first.map(|(i, r)| Winner::new(i, &r.name, you.looks_of(&r.name, &r.looks), say(r.score))).collect();
        s
    }

    /// Instead of Play, when it is over.
    fn what(&self, ui: &mut Ui, edge: f32) {
        let Some(c) = self.challenge else { return };
        col().at(edge, 104.0).width(GO_WIDE).gap(10.0).show(ui, |ui| {
            kit::on_picture(&c.name, big(52.0)).show(ui);
            kit::on_picture(&c.how, LABEL).max_lines(3).show(ui);
        });
    }

    fn play(&self, ui: &mut Ui, h: f32) -> bool {
        const HIGH: f32 = 268.0;
        let edge = kit::room(ui).edge;
        let given = rows::pressed(ui, rows::go_id());
        let wide = 352.0;
        let at = vec2(edge + (GO_WIDE - wide) / 2.0, h - 44.0 - HIGH + 2.0);
        // It is pressed down a little together with the slab it stands on.
        let whole = block().cover().pivot(at.x + wide / 2.0, at.y);
        let whole = whole.scale_xy(1.0 + 0.02 * given, 1.0 - 0.06 * given);
        whole.show(ui, |ui| rows::podium(ui, at, wide, &self.top));
        let r = rows::go(ui, Tone::Yellow, HIGH).holding(ui, |ui, cloth| {
            line("Play", big(76.0)).color(cloth.ink).at(18.0, 12.0).show(ui);
            kit::image(ui, block().at(12.0, 92.0).size(356.0, 114.0), &self.picture);
            let Some(c) = self.challenge else { return };
            // What does not fit beside the name goes under it.
            let foot = row().wrap().justify(Justify::Between).align(Align::End).inset(18.0, Len::Auto, 16.0, 14.0);
            foot.show(ui, |ui| {
                line(&c.name, MID).color(cloth.ink).show(ui);
                line(&c.how, TEXT).color(cloth.ink).margin_bottom(3.0).show(ui);
            });
        });
        r.clicked
    }
}

/// What each medal takes, the hardest first, and under how many players it stands.
fn marks(week: &Week, say: impl Fn(f64) -> String, better: impl Fn(f64, f64) -> bool) -> Vec<(usize, Mark)> {
    let coins = |medal: usize| known().medal_coins.get(medal).copied().unwrap_or(0);
    let paid = week.me.as_ref().filter(|me| !me.guest).map_or(0, |me| coins(me.medal));
    let limits = known().limits(&week.id).into_iter().flatten().zip(1..);
    let mut all: Vec<(f64, usize)> = limits.map(|(score, medal)| (*score, medal)).collect();
    all.extend(week.before.map(|score| (score, 0)));
    all.sort_by(|a, b| match (better(a.0, b.0), better(b.0, a.0)) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => Ordering::Equal,
    });
    let one = |(score, medal): (f64, usize)| {
        let words = known().career.weekly.medals.get(medal).filter(|_| medal > 0);
        let mark = Mark {
            medal,
            words: words.map_or("You, last time", String::as_str).into(),
            // Gold has paid it all.
            coins: if medal % 4 > 0 { coins(medal).saturating_sub(paid) } else { 0 },
            score: say(score),
        };
        (week.board.iter().filter(|r| better(r.score, score)).count(), mark)
    };
    all.into_iter().map(one).collect()
}

/// "14 Dec to 20 Dec".
fn days(week: u32) -> String {
    format!("{} to {}", day(week_start(week)), day(week_start(week + 1) - WEEK_MS / 7.0))
}

pub fn ordinal(n: usize) -> &'static str {
    match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{MyRun, Runner};

    fn week(id: &str, scores: &[f64]) -> Week {
        let one = |(i, score): (usize, &f64)| Runner { name: format!("p{i}"), score: *score, ..Runner::default() };
        Week { id: id.into(), week: 2920, board: scores.iter().enumerate().map(one).collect(), ..Week::default() }
    }

    /// A list in short: places, and medals with what they still bring.
    fn short(s: &Shown) -> Vec<String> {
        let one = |r: &Row| match r {
            Row::One(l) => format!("{} {}", l.place, l.cells[0]),
            Row::Mark(m) => format!("{} {} +{}", m.words, m.score, m.coins),
        };
        s.rows.iter().map(one).collect()
    }

    #[test]
    fn what_a_medal_takes_stands_between_the_players() {
        let you = You { name: "p1".into(), signed: true, ..You::default() };
        let me = MyRun { score: 25.0, medal: 2, place: 2, guest: false };
        let now = Week { me: Some(me), before: Some(20.0), ..week("flick", &[33.0, 25.0, 10.0]) };
        let s = Shown::week(now.into(), &you, false);
        let all = [
            "1 33",
            "Star 33 +0",
            "Gold 31 +70",
            "2 25",
            "Silver 24 +0",
            "You, last time 20 +0",
            "Bronze 16 +0",
            "3 10",
        ];
        assert_eq!(short(&s), all);
        assert!(s.mine.is_none() && s.top.len() == 3, "we stand in the list");
    }

    #[test]
    fn on_the_course_less_is_better() {
        let s = Shown::week(week("course", &[20.0, 40.0]).into(), &You::default(), false);
        let medals: Vec<String> = short(&s).into_iter().map(|r| r[..4].into()).collect();
        assert_eq!(medals, ["Star", "1 20", "Gold", "Silv", "2 40", "Bron"]);
        assert_eq!(Shown::week(week("course", &[20.0]).into(), &You::default(), true).rows.len(), 1, "over");
    }

    #[test]
    fn a_guest_is_told_where_they_would_stand() {
        let me = MyRun { score: 24.0, medal: 2, place: 12, guest: true };
        let s = Shown::week(Week { me: Some(me), ..week("flick", &[30.0]) }.into(), &You::default(), false);
        assert_eq!((s.guest, s.mine.unwrap().label.as_deref()), (Some(80), Some("You’d be 12th")));
        let all = [1, 2, 3, 4, 11, 12, 13, 21, 112].map(ordinal);
        assert_eq!(all, ["st", "nd", "rd", "th", "th", "th", "th", "st", "th"]);
    }
}
