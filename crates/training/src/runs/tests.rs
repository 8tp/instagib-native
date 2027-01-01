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
            for want in self.runs.due(self.now, self.clock()) {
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
                    Want::Run(n, _, tape) => {
                        assert_eq!(tape.len(), 8);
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
        self.runs.send(on, vec![0; 8], points);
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

#[test]
fn while_the_server_is_away_it_says_saving_and_gives_up_after_half_a_minute() {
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
    town.pass(36.5);
    assert_eq!(town.news(), Some(WeekNews::Saving));
    town.pass(1.0);
    assert_eq!(town.news(), Some(WeekNews::Away));
}

#[test]
fn a_run_is_held_back_as_long_as_its_ticket_was_late() {
    let up = std::cell::Cell::new(false);
    let mut town = Town::new("Me", None);
    town.start = Box::new(|| if up.get() { Start::Ticket("t".into()) } else { Start::Later });
    let on = town.begin();
    town.pass(3.0);
    up.set(true);
    // Seven seconds late.
    town.pass(37.0);
    town.end(&on, 1);
    town.pass(6.9);
    assert_eq!((town.news(), town.log.len()), (Some(WeekNews::Saving), 0));
    town.pass(0.3);
    assert!(matches!(town.news(), Some(WeekNews::Saved(_))));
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
    assert_eq!(runs.due(0.0, wrong), [Want::Look]);
    runs.said(Said::Board(Some(board(None))));
    assert_eq!(runs.now(wrong).week, first());
    // And if only the start of a try finds out, the try begins again.
    runs.started(wrong);
    runs.begun();
    assert_eq!(runs.due(1.0, wrong), [Want::Start(1, first())]);
    runs.said(Said::Start(1, Start::Week(Some(first() + 1))));
    assert!(!runs.again());
    assert_eq!(runs.due(1.1, wrong), [Want::Look]);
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
    let ticks = (seconds * 64).to_le_bytes();
    (format!("{}.{}.mac", first(), town.clock() - 30_000.0), [&[1], &ticks[..], &[0; 3]].concat())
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
}

#[test]
fn it_is_tried_for_as_long_as_the_server_takes_it() {
    let mut town = Town::new("Me", None);
    let (ticket, tape) = sealed(&town, 30);
    town.start = Box::new(move || Start::Ticket(ticket.clone()));
    town.run = Box::new(|_| Run::Later);
    let on = town.begin();
    town.runs.send(&on, tape, 1);
    // The run was over a second ago.
    town.pass(55.0);
    assert_eq!(town.news(), Some(WeekNews::Saving));
    town.pass(7.0);
    assert_eq!(town.news(), Some(WeekNews::Away));
}

#[test]
fn a_run_is_for_whoever_did_it() {
    let mut town = Town::new("Me", Some(place(1, 2, false)));
    town.run = Box::new(|_| Run::Later);
    let on = town.begin();
    town.end(&on, 7);
    let n = town.log.len();
    town.board = Some(board(None));
    town.runs.another();
    town.runs.call("Bo");
    town.pass(60.0);
    assert_eq!((town.log.len(), town.news(), town.runs.best(&on)), (n, None, None));
    assert!(town.runs.changed() && town.runs.lines()[1].me);
    // One that is still played is theirs who end it.
    let on = town.begin();
    town.runs.another();
    town.run = Box::new(|_| taken(place(1, 2, false)));
    town.end(&on, 7);
    assert!(matches!(town.news(), Some(WeekNews::Saved(_))));
}

#[test]
fn a_run_outlives_the_program() {
    let mut town = Town::new("Me", None);
    let (ticket, tape) = sealed(&town, 30);
    town.start = Box::new(move || Start::Ticket(ticket.clone()));
    town.run = Box::new(|_| Run::Later);
    let on = town.begin();
    assert_eq!(town.runs.keep("here", Some(5)).count(), 0);
    town.runs.send(&on, tape.clone(), 7);
    town.settle();
    assert!(town.runs.changed() && !town.runs.changed());
    let kept: Vec<Kept> = town.runs.keep("here", Some(5)).collect();
    let kept: Vec<Kept> = serde_json::from_str(&serde_json::to_string(&kept).unwrap()).unwrap();
    let clock = town.clock();
    let back = |site, who| Runs::back(&kept[0], site, who, clock);
    assert!(back("there", Some(5)).is_none() && back("here", None).is_none() && back("here", Some(6)).is_none());

    let mut next = Town::new("", None);
    (next.runs, next.now) = (back("here", Some(5)).unwrap(), town.now + 8.0);
    assert!(next.runs.is_sending());
    let wants = next.runs.due(next.now, next.clock());
    assert_eq!(wants, [Want::Stand(1, first())], "it may have arrived");
    next.runs.said(Said::Stand(1, Some(Board { now: next.clock(), ..board(None) })));
    let Want::Run(_, _, sent) = &next.runs.due(next.now, next.clock())[0] else { panic!() };
    assert_eq!(**sent, *tape);
    next.runs.said(Said::Run(1, taken(place(7, 1, true))));
    assert!(!next.runs.is_sending() && next.runs.changed() && next.news().unwrap().is_guest());

    // Too late, and nobody has it.
    let mut late = Town::new("", None);
    (late.runs, late.now) = (back("here", Some(5)).unwrap(), 3600.0);
    late.settle();
    assert_eq!((late.news(), &late.log[..]), (Some(WeekNews::Away), &["stand"][..]));
    let broken = json!({ "site": "here", "who": 5, "week": 1, "points": 1, "ticket": "1.2&x.3", "tape": "01" });
    assert!(Runs::back(&serde_json::from_value(broken).unwrap(), "here", Some(5), clock).is_none());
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
