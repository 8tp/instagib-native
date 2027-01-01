//! The web's own `tests/weekly-client.test.ts`, as far as it is not about a browser.

use serde_json::{Value, json};

use super::board::Row;
use super::carry;
use super::*;

/// The week of the first challenge, which is the one of a browser's first Monday.
fn first() -> i64 {
    crate::tables::tables().weekly.first
}

fn sunday() -> f64 {
    week_start(first() + 1) - 60_000.0
}

fn row(name: &str, score: f64) -> Row {
    Row { name: name.into(), score }
}

fn place(points: i64, place: u32, guest: bool) -> Place {
    Place { points, score: 20.0, place, of: 4, guest }
}

fn board(me: Option<Place>) -> Board {
    let board = vec![row("Ada", 29.0), row("Bo", 18.0), row("Cy", 13.0)];
    Board { now: sunday(), week: first(), board, me }
}

/// The server, and a clock that goes as it is told.
struct Town<'a> {
    runs: Runs,
    now: f64,
    board: Option<Board>,
    start: Box<dyn Fn() -> Start + 'a>,
    run: Box<dyn Fn(usize) -> Run + 'a>,
    stand: Option<Board>,
    log: Vec<&'static str>,
}

fn taken(place: Place) -> Run {
    Run::Taken { best: true, paid: 40, me: place }
}

impl<'a> Town<'a> {
    fn new(name: &str, me: Option<Place>) -> Town<'a> {
        let mut town = Town {
            runs: Runs::new(name),
            now: 0.0,
            board: Some(board(me)),
            start: Box::new(|| Start::Ticket("t".into())),
            run: Box::new(|_| taken(place(1, 2, false))),
            stand: Some(board(None)),
            log: Vec::new(),
        };
        town.settle();
        town
    }

    fn clock(&self) -> f64 {
        sunday() + self.now * 1000.0
    }

    fn settle(&mut self) {
        // One thing may lead to another a picture later.
        for _ in 0..6 {
            self.runs.at(self.now, self.clock());
            for want in self.runs.due() {
                let said = match want {
                    Want::Look => Said::Board(self.board.clone().map(|b| Board { now: self.clock(), ..b })),
                    Want::Start(n, _) => Said::Start(n, (self.start)()),
                    Want::Guest(n) => {
                        self.log.push("guest");
                        Said::Guest(n)
                    }
                    Want::Stand(n, week) => {
                        assert_eq!(week, first());
                        self.log.push("stand");
                        Said::Stand(n, self.stand.clone().map(|b| Board { now: self.clock(), ..b }))
                    }
                    Want::Run(n, ..) => {
                        self.log.push("run");
                        let nth = self.log.iter().filter(|l| **l == "run").count();
                        Said::Run(n, (self.run)(nth))
                    }
                };
                self.runs.said(said);
            }
        }
    }

    /// In steps as small as a picture takes, or nearly.
    fn pass(&mut self, seconds: f64) {
        for _ in 0..(seconds * 20.0) as u32 {
            self.now += 0.05;
            self.settle();
        }
    }

    fn begin(&mut self) -> Weekly {
        self.runs.started(self.clock());
        self.runs.begun();
        self.settle();
        self.runs.now(self.clock())
    }

    fn end(&mut self, on: &Weekly, points: i64) {
        self.after(on, 0, points);
    }

    /// Of a run that went on for so many seconds.
    fn after(&mut self, on: &Weekly, seconds: u32, points: i64) {
        self.runs.send(on, tape(seconds), points);
        self.settle();
    }

    fn news(&self) -> Option<WeekNews> {
        self.runs.news().copied()
    }
}

#[test]
fn whoever_stands_right_above_is_next_and_our_own_best_before_them() {
    let on = Weekly::of(first());
    let up = |on: &Weekly, score, b: Option<&Board>| next_up(on, score, b, "Me").map(|n| (n.who, n.score));
    let player = |name: &str, score| Some((Who::Player(name.into()), score));
    let b = board(None);
    assert_eq!(up(&on, 0.0, Some(&b)), player("Cy", 13.0));
    assert_eq!(up(&on, 14.0, Some(&b)), Some((Who::Medal(1), 16.0)));
    assert_eq!(up(&on, 18.0, Some(&b)), player("Bo", 18.0));
    assert_eq!(up(&on, 32.0, Some(&b)).unwrap().0, Who::Medal(4));
    assert_eq!(up(&on, 33.0, Some(&b)), None);
    let rows = vec![row("Ada", 29.0), row("Me", 20.0), row("Bo", 18.0)];
    let mine = Board { board: rows, ..board(Some(place(1, 2, false))) };
    assert_eq!(up(&on, 0.0, Some(&mine)), Some((Who::You, 20.0)));
    assert_eq!(up(&on, 21.0, Some(&mine)).unwrap().0, Who::Medal(2));
    assert_eq!(up(&on, 0.0, None).unwrap().0, Who::Medal(1), "no line to the server: the medals are here");
    // The course counts down: what can still be had, the quickest first.
    let course = Weekly::of(first() + 1);
    let b = Board { week: first() + 1, board: vec![row("Ada", 22.5), row("Bo", 40.0)], ..board(None) };
    assert_eq!(up(&course, 5.0, Some(&b)).unwrap().1, course.turn.limits[3]);
    assert_eq!(up(&course, 22.1, Some(&b)), player("Ada", 22.5));
    assert_eq!(up(&course, 41.0, Some(&b)).unwrap().0, Who::Medal(1));
    assert_eq!(up(&course, 49.0, Some(&b)), None);
}

#[test]
fn the_board_has_us_in_our_place_also_from_far_below() {
    let shown = |b: &Board, name: &str| -> Vec<String> {
        let line = |l: &Line| format!("{} {}{}", l.place, l.name, if l.me { "*" } else { "" });
        top_lines(b, name).iter().map(line).collect()
    };
    assert_eq!(shown(&board(None), ""), ["1 Ada", "2 Bo", "3 Cy"]);
    assert_eq!(shown(&board(None), "Bo"), ["1 Ada", "2 Bo*", "3 Cy"]);
    assert_eq!(shown(&board(Some(place(1, 1, true))), ""), ["1 You*", "2 Ada", "3 Bo", "4 Cy"]);
    assert_eq!(shown(&board(Some(place(1, 4, true))), ""), ["1 Ada", "2 Bo", "3 Cy", "4 You*"]);
    let many: Vec<Row> = (1..=100).map(|i| row(&format!("p{i}"), f64::from(201 - i))).collect();
    let far = |me| Board { board: many.clone(), ..board(me) };
    assert_eq!(shown(&far(Some(place(1, 131, false))), "Me")[8..], ["9 p9", "131 Me*"]);
    assert_eq!(shown(&far(None), "p40")[8..], ["9 p9", "40 p40*"]);
}

fn tape(seconds: u32) -> Vec<u8> {
    let ticks = (seconds * 64).to_le_bytes();
    [&[1], &ticks[..], &[0; 3]].concat()
}

#[test]
fn while_the_server_is_away_it_says_saving_and_gives_up_after_a_minute() {
    let mut town = Town::new("Me", None);
    town.run = Box::new(|nth| if nth < 4 { Run::Later } else { taken(place(1, 2, false)) });
    let on = town.begin();
    town.end(&on, 1);
    town.pass(16.9);
    assert_eq!(town.news(), Some(WeekNews::Saving));
    town.pass(0.3);
    assert_eq!(town.news(), Some(WeekNews::Saved(Stands { place: 2, of: 4, guest: false, paid: 40, over: false })));

    let on = town.begin();
    assert_eq!(town.news(), None);
    town.run = Box::new(|_| Run::Later);
    town.end(&on, 2);
    town.pass(50.0);
    assert_eq!(town.news(), Some(WeekNews::Saving));
    town.pass(8.0);
    assert_eq!(town.news(), Some(WeekNews::Away));
}

#[test]
fn a_run_is_held_back_for_as_long_as_it_seems_too_short() {
    let up = std::cell::Cell::new(false);
    let mut town = Town::new("Me", None);
    town.start = Box::new(|| if up.get() { Start::Ticket("t".into()) } else { Start::Later });
    let on = town.begin();
    town.pass(3.0);
    up.set(true);
    // Seven seconds late.
    town.pass(36.0);
    town.after(&on, 40, 1);
    town.pass(6.8);
    assert_eq!((town.news(), town.log.len()), (Some(WeekNews::Saving), 0));
    town.pass(0.4);
    assert!(matches!(town.news(), Some(WeekNews::Saved(_))));

    // One that came long after the end: from then on the run has to fit, and nothing beyond that, for the
    // server takes it for a minute more.
    up.set(false);
    town.log.clear();
    let on = town.begin();
    town.pass(9.0);
    town.after(&on, 10, 2);
    town.pass(24.0);
    up.set(true);
    town.pass(4.2);
    assert!(!town.runs.is_arriving() && town.log.is_empty(), "not soon enough to wait for it");
    town.pass(9.3);
    assert_eq!(town.log, ["run"]);
}

#[test]
fn an_answer_for_the_last_try_says_nothing_in_the_middle_of_the_next() {
    let mut town = Town::new("Me", None);
    town.run = Box::new(|nth| if nth == 1 { Run::Later } else { taken(place(1, 2, false)) });
    let on = town.begin();
    town.end(&on, 1);
    town.runs.started(town.clock());
    town.pass(3.0);
    assert_eq!((town.news(), town.log.len()), (None, 2));
}

#[test]
fn a_new_version_is_told_from_the_start_of_the_try_and_in_every_one_after_it() {
    let mut town = Town::new("Me", None);
    town.start = Box::new(|| Start::Rules);
    let on = town.begin();
    assert_eq!(town.news(), Some(WeekNews::OldGame));
    town.end(&on, 1);
    town.runs.started(town.clock());
    town.settle();
    assert_eq!((town.news(), town.log.len()), (Some(WeekNews::OldGame), 0));
}

#[test]
fn a_try_counts_for_the_week_it_began_in() {
    let mut town = Town::new("Me", None);
    let on = town.begin();
    town.pass(70.0);
    assert_eq!(town.runs.now(town.clock()).week, first() + 1, "by the clock alone");
    town.end(&on, 1);
    assert!(matches!(town.news(), Some(WeekNews::Saved(Stands { over: true, .. }))));
    town.board = Some(Board { week: first() + 1, ..board(None) });
    let on = town.begin();
    assert_eq!((on.week, town.runs.best(&on)), (first() + 1, None));
}

#[test]
fn a_clock_that_is_wrong_here_is_put_right_by_the_server() {
    let mut runs = Runs::new("Me");
    let wrong = sunday() + 3.0 * 86_400_000.0;
    let due = |runs: &mut Runs, now| {
        runs.at(now, wrong);
        runs.due()
    };
    assert_eq!(due(&mut runs, 0.0), [Want::Look]);
    runs.said(Said::Board(Some(board(None))));
    assert_eq!(runs.now(wrong).week, first());
    // And if only the start of a try finds out, the try begins again.
    runs.started(wrong);
    runs.begun();
    assert_eq!(due(&mut runs, 1.0), [Want::Start(1, first())]);
    runs.said(Said::Start(1, Start::Week(Some(first() + 1))));
    assert!(!runs.again());
    assert_eq!(due(&mut runs, 1.1), [Want::Look]);
    runs.said(Said::Board(None));
    assert_eq!((runs.again(), runs.again(), runs.now(wrong).week), (true, false, first() + 1));
}

#[test]
fn nobody_becomes_a_guest_with_their_first_run_and_not_before() {
    let mut town = Town::new("", None);
    let on = town.begin();
    assert!(town.log.is_empty());
    town.run = Box::new(|nth| if nth == 1 { Run::Nobody } else { taken(place(1, 3, true)) });
    town.end(&on, 1);
    assert_eq!(town.log, ["run", "guest", "run"]);
    assert!(town.news().is_some_and(|n| n.is_guest()));
}

#[test]
fn a_run_that_is_no_better_than_our_best_is_not_sent() {
    let mut town = Town::new("Me", Some(place(99, 1, false)));
    let on = town.begin();
    town.end(&on, 99);
    assert_eq!(town.news(), Some(WeekNews::Kept(Stands { place: 1, of: 4, guest: false, paid: 0, over: false })));
    assert!(town.log.is_empty());
}

/// A ticket of half a minute before, and the tape of a run of so many seconds.
fn sealed(town: &Town, seconds: u32) -> (String, Vec<u8>) {
    (format!("{}.{}.mac", first(), town.clock() - 30_000.0), tape(seconds))
}

#[test]
fn a_run_whose_answer_was_lost_is_not_sent_twice() {
    let mut town = Town::new("Me", None);
    town.run = Box::new(|_| Run::Lost);
    let on = town.begin();
    town.end(&on, 7);
    town.stand = Some(board(Some(place(7, 3, false))));
    town.pass(2.1);
    assert_eq!(town.log, ["run", "stand"]);
    assert_eq!(town.news(), Some(WeekNews::Saved(Stands { place: 3, of: 4, guest: false, paid: 0, over: false })));

    // It never came there: an older one stands, and it goes once more. No line at all: it is asked again.
    town.log.clear();
    let on = town.begin();
    town.end(&on, 9);
    town.stand = None;
    town.pass(2.1);
    town.stand = Some(board(Some(place(7, 3, false))));
    town.run = Box::new(|_| taken(place(9, 2, false)));
    town.pass(5.1);
    assert_eq!(town.log, ["run", "stand", "stand", "run"]);
    assert!(matches!(town.news(), Some(WeekNews::Saved(Stands { place: 2, .. }))));

    // It is still being looked at there, and so the second one is told to wait: it is asked about again.
    town.log.clear();
    let on = town.begin();
    town.run = Box::new(|nth| if nth == 1 { Run::Lost } else { Run::Later });
    town.end(&on, 11);
    town.pass(2.1);
    assert_eq!(town.log, ["run", "stand", "run"]);
    town.stand = Some(board(Some(place(11, 1, false))));
    town.pass(5.1);
    assert_eq!(town.log, ["run", "stand", "run", "stand"]);
    assert!(matches!(town.news(), Some(WeekNews::Saved(Stands { place: 1, .. }))));
}

fn owner(who: Option<u64>, name: Option<&str>) -> Owner {
    Owner { site: "here".into(), who, name: name.map(Into::into) }
}

#[test]
fn a_run_is_for_whoever_did_it() {
    let mut town = Town::new("Me", Some(place(1, 2, false)));
    town.run = Box::new(|_| Run::Later);
    let on = town.begin();
    town.end(&on, 7);
    let n = town.log.len();
    town.board = Some(board(None));
    let theirs = town.runs.another(&owner(Some(5), Some("Me")));
    assert!(matches!(&theirs[..], [(_, until)] if (*until - town.now - 59.0).abs() < 1e-9));
    town.runs.call("Bo");
    town.pass(60.0);
    assert_eq!((town.log.len(), town.news(), town.runs.best(&on)), (n, None, None));
    assert!(town.runs.changed() && town.runs.lines()[1].me);
    // One that is still played is theirs who end it.
    let on = town.begin();
    assert_eq!(town.runs.another(&owner(None, None)), []);
    town.run = Box::new(|_| taken(place(1, 2, false)));
    town.end(&on, 7);
    assert!(matches!(town.news(), Some(WeekNews::Saved(_))));
}

#[test]
fn one_with_an_account_is_known_by_its_name_and_anybody_else_by_the_cookie() {
    let mut town = Town::new("", None);
    town.run = Box::new(|_| Run::Later);
    let on = town.begin();
    town.end(&on, 7);
    let of = |who, name| town.runs.keep(&owner(who, name)).next().unwrap();
    let (guest, me) = (of(Some(5), None), of(Some(5), Some("Me")));
    assert!(guest.is_of(&owner(Some(5), None)) && guest.is_of(&owner(Some(5), Some("Me"))));
    assert!(!guest.is_of(&owner(Some(6), None)) && !guest.is_of(&owner(None, None)));
    assert!(me.is_of(&owner(Some(6), Some("Me"))), "signed in anew");
    assert!(!me.is_of(&owner(Some(5), None)), "the cookie ran out, or the server has not said yet whose it is");
    assert!(!me.is_of(&owner(Some(5), Some("Bo"))));
    assert!(!me.is_of(&Owner { site: "there".into(), ..owner(Some(5), Some("Me")) }));
}

/// By the disk and back.
fn again(kept: &[Kept]) -> Vec<Kept> {
    serde_json::from_str(&serde_json::to_string(kept).unwrap()).unwrap()
}

#[test]
fn a_run_outlives_the_program() {
    let who = owner(Some(5), None);
    let mut town = Town::new("Me", None);
    let (ticket, tape) = sealed(&town, 30);
    town.start = Box::new(move || Start::Ticket(ticket.clone()));
    town.run = Box::new(|_| Run::Later);
    let on = town.begin();
    assert_eq!(town.runs.keep(&who).count(), 0);
    town.runs.changed();
    town.runs.send(&on, tape.clone(), 7);
    assert!(town.runs.changed() && !town.runs.changed(), "at once, whatever the line does");
    let kept = again(&town.runs.keep(&who).collect::<Vec<_>>());
    assert!(kept[0].is_sound() && town.runs.is_arriving());

    // Its clock is an hour ahead. That says nothing about how long the server takes the run.
    let hour = 3_600_000.0;
    let clock = town.clock() + hour;
    let back = |now: f64| Runs::back(&kept[0], kept[0].until(now), now, clock);
    let mut next = Town::new("", None);
    next.stand = None;
    next.runs = back(8.0);
    let mut log = 0;
    for at in 0..1200 {
        let now = 8.0 + f64::from(at) * 0.05;
        next.runs.at(now, clock + f64::from(at) * 50.0);
        for want in next.runs.due() {
            assert_eq!(want, Want::Stand(1, first()), "it may have arrived");
            next.runs.said(Said::Stand(1, None));
            log += 1;
        }
    }
    assert!(log > 8 && next.runs.is_sending(), "{log}");
    next.runs.at(70.0, clock + 62_000.0);
    assert_eq!(next.runs.due(), [Want::Stand(1, first())]);
    next.runs.said(Said::Stand(1, Some(Board { now: town.clock() + 40_000.0, ..board(None) })));
    let Want::Run(_, _, sent) = &next.runs.due()[0] else { panic!() };
    assert_eq!(**sent, *tape);
    next.runs.said(Said::Run(1, taken(place(7, 1, true))));
    assert!(!next.runs.is_sending() && next.runs.changed() && next.news().unwrap().is_guest());

    // Too late by the server's own clock, and nobody has it.
    let mut late = back(0.0);
    late.at(0.0, clock);
    assert_eq!(late.due(), [Want::Stand(1, first())]);
    late.said(Said::Stand(1, Some(Board { now: town.clock() + hour, ..board(None) })));
    assert_eq!((late.news(), late.is_sending()), (Some(&WeekNews::Away), false));
}

#[test]
fn one_that_has_no_ticket_yet_gets_it_the_next_time() {
    let who = owner(None, None);
    let mut town = Town::new("", None);
    town.start = Box::new(|| Start::Later);
    let on = town.begin();
    town.after(&on, 20, 7);
    assert!(!town.runs.is_arriving());
    let kept = again(&town.runs.keep(&who).collect::<Vec<_>>());
    assert!(kept[0].is_sound() && kept[0].until(3.0) == f64::MAX);
    let mut next = Town::new("", None);
    next.runs = Runs::back(&kept[0], f64::MAX, 0.0, next.clock());
    next.settle();
    assert!(next.runs.changed(), "it has one now");
    next.pass(18.8);
    assert!(next.log.is_empty());
    next.pass(0.4);
    assert_eq!(next.log, ["run"]);
}

#[test]
fn what_nobody_could_have_written_is_not_read() {
    let good = json!({ "site": "here", "who": 5, "week": 2973, "points": 1, "ticket": "1.2.x", "tape": "0100000000" });
    let sound = |with: Value| {
        let mut all = good.clone();
        all.as_object_mut().unwrap().extend(with.as_object().unwrap().clone());
        serde_json::from_value::<Kept>(all).is_ok_and(|k| k.is_sound())
    };
    assert!(sound(json!({})));
    for bad in [
        json!({ "week": i64::MAX }),
        json!({ "week": i64::MIN }),
        json!({ "ticket": "1.2&x.3" }),
        json!({ "ticket": "1.NaN.3" }),
        json!({ "ticket": "1" }),
        json!({ "tape": "01" }),
        json!({ "tape": "010000000" }),
        json!({ "tape": "01000000zz" }),
    ] {
        assert!(!sound(bad.clone()), "{bad}");
    }
    assert_eq!(Weekly::of(i64::MAX).week, Weekly::of(1_000_000).week);
}

/// Each as the server gave it.
#[test]
fn what_the_server_says_of_a_run() {
    let me = json!({ "best": true, "paid": 150, "me": {
        "points": -18016, "score": 18.015625, "medal": 4, "tries": 1, "place": 27, "of": 27, "guest": false } });
    let place = Place { points: -18016, score: 18.015625, place: 27, of: 27, guest: false };
    assert_eq!(carry::run(200, &me), Run::Taken { best: true, paid: 150, me: place });
    let refused = |status, word: &str| carry::run(status, &json!({ "error": word }));
    assert_eq!([refused(401, "nobody"), refused(409, "rules")], [Run::Nobody, Run::Rules]);
    assert_eq!([refused(503, "busy"), refused(429, "rate_limited"), carry::run(502, &Value::Null)], [Run::Later; 3]);
    assert_eq!(carry::run(0, &Value::Null), Run::Lost);
    assert_eq!([refused(400, "ticket"), refused(400, "bad_run"), refused(400, "too_late")], [Run::Refused; 3]);
}
