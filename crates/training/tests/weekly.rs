//! This week's challenge through the surface, from the page that leads to it until the server's word. Once
//! against a server of this test, whose answers are those of the real one, and once against the real one.

mod app;

use std::time::{Duration, Instant};

use aim_ui::input::Code;
use app::server::{BOARD, Heard, TAKEN, server};
use app::{App, folder, idle, played, steady};
use ig_desk::{Desk, Sign};
use ig_shell::{Ask, Page, Pages};
use ig_sim::constants::TICK_DT;
use ig_training::bests::Store;
use ig_training::runs::{Stands, WeekNews};
use ig_training::session::Phase;
use ig_training::tables::{Drill, tables};
use ig_training::weekly::week_start;
use serde_json::Value;

/// In the week of this clock it is the course.
const CLOCK: f64 = 1_798_778_582_351.0;
fn course() -> Vec<i64> {
    let all: Value = serde_json::from_str(include_str!("runs.json")).expect("the exporter writes JSON");
    let run = all["runs"].as_array().unwrap().iter().find(|r| r["id"] == "course").unwrap();
    serde_json::from_value(run["keys"].clone()).unwrap()
}

/// Frames without a tick, until the server has said something. `pace`: how much faster the app's clock goes
/// than ours.
fn wait(app: &mut App, pace: f64, until: impl Fn(&App) -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !until(app) {
        assert!(Instant::now() < end, "{:?}", app.link.range().and_then(|r| r.week_news().copied()));
        std::thread::sleep(Duration::from_millis(5));
        app.now += 0.005 * pace;
        app.frame();
    }
}

fn news(app: &App) -> Option<WeekNews> {
    app.link.range()?.week_news().copied()
}

#[test]
fn a_guests_run_goes_to_the_server_as_a_tape() {
    let (at, heard) = server(BOARD.into(), TAKEN);
    let mut app = App::new(Desk::new(&at, None), folder("weekly"), CLOCK);
    app.open(Page::Weekly);
    app.open(Page::Training);
    assert_eq!(app.link.range().unwrap().drill(), Some(Drill::Course));
    assert!(app.link.wanted().is_none());
    app.press(Code::F35);
    app.drill(&mut played(course()));
    assert_eq!(news(&app), Some(WeekNews::Saving));
    wait(&mut app, 50.0, |app| news(app) != Some(WeekNews::Saving));
    assert_eq!(news(&app), Some(WeekNews::Saved(Stands { place: 1, of: 3, guest: true, paid: 0, over: false })));

    let all: Vec<Heard> = heard.try_iter().collect();
    let order: Vec<&str> = all.iter().map(|h| h.what.as_str()).filter(|w| !w.ends_with("/me")).collect();
    let run = "POST /weekly/run?ticket=2973.1798778583351.G8YEwuU9a";
    assert!(order[..2].contains(&"GET /weekly") && order[..2].contains(&"POST /weekly/start"));
    // As nobody it does not even ask.
    assert_eq!(order[2..4], ["POST /auth/guest", run]);
    let tape = all.iter().find(|h| h.what == run).unwrap();
    assert_eq!(tape.cookie.as_deref(), Some("igsession=guest-1"));
    let ticks = u32::from_le_bytes(tape.body[1..5].try_into().unwrap());
    assert!(tape.body[0] == 1 && ticks > 1000);
    let all: Value = serde_json::from_str(include_str!("runs.json")).unwrap();
    let web = all["runs"].as_array().unwrap().iter().find(|r| r["id"] == "course").unwrap();
    assert_eq!(Some(tape.body.len() as u64), web["end"]["bytes"].as_u64());

    // Nothing of it is a best of this computer, and Enter leads a guest to an account.
    app.frame();
    assert!(Store::load(&app.keep).best.is_empty());
    assert!(app.press(Code::Enter));
    app.frame();
    assert_eq!(app.asks, [Ask::Open(Page::Account)]);
    app.asks.clear();
    assert!(app.press(Code::Tab) && !app.press(Code::Digit1), "a board has nothing to choose");

    // The next try. What we left behind is asked for no more.
    app.press(Code::KeyR);
    assert_eq!((news(&app), app.link.range().unwrap().phase()), (None, Phase::Ready));
    app.link.leave();
    app.frame();
    assert!(app.link.range().is_none() && !app.pages.has(Page::Match));
}

/// One without a second chance: a hit, a miss into the open, and the range is left, or the run started over,
/// before another tick.
#[test]
fn the_last_miss_counts_whatever_comes_right_after_it() {
    let nomiss = |w: i64| ig_training::weekly::Weekly::of(w).rule() == Some(ig_training::tables::Rule::Nomiss);
    let first = tables().weekly.first;
    let week = (first..first + 7).find(|w| nomiss(*w)).expect("one of them is");
    let clock = week_start(week) + 1e6;
    for restarts in [true, false] {
        let board = BOARD.replace("1798778582351", &clock.to_string()).replace("2973", &week.to_string());
        let (at, heard) = server(board, TAKEN);
        let mut app = App::new(Desk::new(&at, None), folder(&format!("miss-{restarts}")), clock);
        app.open(Page::Weekly);
        app.open(Page::Training);
        assert!(!app.link.range().unwrap().may_fire(), "its tape has no tick yet");
        while app.link.range().unwrap().score() < 3.0 {
            app.tick(&mut steady);
        }
        let over = |app: &App| app.link.range().unwrap().phase() == Phase::Done;
        while !over(&app) {
            app.tick(&mut |_: &_, me: &mut _, _: &mut _| {
                let me: &mut ig_sim::Player = me;
                me.pitch = 1.2;
                true
            });
        }
        assert!(app.link.range().unwrap().result().is_some(), "at once");
        if restarts {
            app.press(Code::KeyR);
        } else {
            app.link.leave();
        }
        // Waits for the word, and what is on the disk goes with it.
        let end = Instant::now() + Duration::from_secs(20);
        let sent = |app: &App| app.keep.read::<Value>("weekly-runs").as_array().is_some_and(Vec::is_empty);
        let mut seen = false;
        while !(seen && sent(&app)) {
            assert!(Instant::now() < end);
            std::thread::sleep(Duration::from_millis(5));
            app.now += 0.25;
            app.frame();
            // Another thread writes it.
            app.link.finish(&app.keep);
            seen |= app.keep.read::<Value>("weekly-runs").as_array().is_some_and(|all| all.len() == 1);
        }
        let all: Vec<Heard> = heard.try_iter().collect();
        assert_eq!(all.iter().filter(|h| h.what.starts_with("POST /weekly/run")).count(), 1);
        let told = app.asks.contains(&Ask::Tell("Your weekly run is saved".into()));
        assert_eq!(told, !restarts);
    }
}

fn sign_in(app: &mut App, password: &str) {
    app.desk.sign_in(&Sign { username: "vex".into(), password: password.into(), email: None });
    wait(app, 1.0, |app| app.desk.account() == Some("vex") && app.desk.idle());
}

/// The course, as somebody with an account.
fn run_as(name: &str, password: &str) -> (App, std::sync::mpsc::Receiver<Heard>) {
    let (at, heard) = server(BOARD.into(), TAKEN);
    let mut app = App::new(Desk::new(&at, None), folder(name), CLOCK);
    sign_in(&mut app, password);
    app.open(Page::Weekly);
    app.open(Page::Training);
    app.press(Code::F35);
    app.drill(&mut played(course()));
    (app, heard)
}

#[test]
fn a_run_waits_for_whoever_did_it_to_sign_in_again() {
    let (mut app, heard) = run_as("signs", "busy");
    let runs = |all: &[Heard]| -> Vec<String> {
        let runs = all.iter().filter(|h| h.what.starts_with("POST /weekly/run"));
        runs.map(|h| h.cookie.clone().unwrap_or_default()).collect()
    };
    let mut before: Vec<Heard> = Vec::new();
    while runs(&before).is_empty() {
        assert_eq!(news(&app), Some(WeekNews::Saving));
        std::thread::sleep(Duration::from_millis(5));
        before.extend(heard.try_iter());
        app.now += 0.25;
        app.frame();
    }
    let kept = |app: &App| {
        app.link.finish(&app.keep);
        app.keep.read::<Vec<Value>>("weekly-runs")
    };
    app.desk.sign_out();
    for _ in 0..40 {
        app.now += 0.1;
        app.frame();
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(news(&app), None);
    let all = kept(&app);
    assert!(all.len() == 1 && all[0]["name"] == "vex", "it is still there");
    before.extend(heard.try_iter());
    assert!(runs(&before).iter().all(|c| c == "igsession=vex-busy"));
    assert!(!before.iter().any(|h| h.what.contains("guest")), "nobody becomes a guest for it");

    sign_in(&mut app, "fine");
    wait(&mut app, 50.0, |app| app.asks.iter().any(|a| matches!(a, Ask::Tell(_))));
    assert_eq!(app.asks, [Ask::Tell("Your weekly run is saved".into())]);
    let after: Vec<Heard> = heard.try_iter().collect();
    assert_eq!(runs(&after), ["igsession=vex-fine"]);
    assert!(kept(&app).is_empty());
}

#[test]
fn what_an_account_did_does_not_go_to_a_guest_when_its_session_is_over() {
    let (mut app, heard) = run_as("over", "over");
    wait(&mut app, 50.0, |app| news(app) != Some(WeekNews::Saving));
    assert_eq!(news(&app), Some(WeekNews::SignedOut));
    app.frame();
    app.link.finish(&app.keep);
    assert_eq!(app.keep.read::<Vec<Value>>("weekly-runs").len(), 1);
    assert!(!heard.try_iter().any(|h| h.what.contains("guest")));
}

/// Leaves the tapes and what came of them beside the other files of the test, for the server's own check
/// (`server/run-worker.ts`, in Node).
#[test]
fn every_kind_of_week_has_its_tape() {
    let play = |week: i64| {
        let clock = week_start(week) + 1e6;
        let board = BOARD.replace("1798778582351", &clock.to_string()).replace("2973", &week.to_string());
        let (at, heard) = server(board, TAKEN);
        let mut app = App::new(Desk::new(&at, None), folder(&format!("week-{week}")), clock);
        app.open(Page::Weekly);
        app.open(Page::Training);
        app.press(Code::F35);
        if app.link.range().unwrap().drill() == Some(Drill::Course) {
            app.drill(&mut played(course()));
        } else {
            app.drill(&mut steady);
        }
        let end = app.link.range().unwrap().result().unwrap().clone();
        assert!(end.score > 0.0, "{week}");
        wait(&mut app, 50.0, |app| news(app) != Some(WeekNews::Saving));
        assert!(news(&app).is_some_and(|n| n.is_guest()), "{week}");
        let tape = heard.try_iter().find(|h| h.what.starts_with("POST /weekly/run")).unwrap().body;
        let at = app.keep.0.clone().unwrap();
        std::fs::write(at.join("run.tape"), tape).unwrap();
        let said = serde_json::json!({ "week": week, "score": end.score, "medal": end.medal });
        std::fs::write(at.join("run.json"), said.to_string()).unwrap();
    };
    let first = tables().weekly.first;
    std::thread::scope(|s| (first..first + 7).for_each(|week| _ = s.spawn(move || play(week))));
}

/// Plays in real time, for the server holds the length of a run against its clock. The course has to be
/// this week's challenge. `IG_TOWN`: the address of its socket; `IG_COOKIE`: of an account there.
#[test]
#[ignore = "needs a running server and its account"]
fn a_run_counts_on_a_real_server() {
    let keep = folder("town");
    let file = keep.0.clone().unwrap().join("cookies.json");
    let at = std::env::var("IG_TOWN").expect("IG_TOWN");
    if let Ok(cookie) = std::env::var("IG_COOKIE") {
        let base = at.replace("ws://", "http://").replace("/ws/instagib", "/api");
        std::fs::write(&file, serde_json::json!({ base: cookie }).to_string()).unwrap();
    }
    let clock = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() * 1000.0;
    let mut app = App::new(Desk::new(&at, Some(file)), keep, clock);
    let (from, mut hands) = (Instant::now(), played(course()));
    wait(&mut app, 1.0, |app| app.desk.idle());
    app.open(Page::Weekly);
    app.open(Page::Training);
    app.press(Code::F35);
    while app.link.range().unwrap().result().is_none() {
        app.tick(&mut hands);
        let ahead = app.now - from.elapsed().as_secs_f64();
        if ahead > TICK_DT {
            std::thread::sleep(Duration::from_secs_f64(ahead));
        }
    }
    wait(&mut app, 1.0, |app| news(app) != Some(WeekNews::Saving));
    let mut app = app;
    app.tick(&mut idle);
    println!("{:?}", news(&app));
    println!("{:?}", app.link.range().unwrap().week_lines());
    assert!(news(&app).is_some_and(|n| n.stands().is_some()));
}

/// Over the line of the course, and then nothing for as long as the server takes a tape.
#[test]
fn a_run_without_an_end_is_told_that_it_cannot_count() {
    let (at, heard) = server(BOARD.into(), TAKEN);
    let mut app = App::new(Desk::new(&at, None), folder("long"), CLOCK);
    app.open(Page::Weekly);
    app.open(Page::Training);
    let mut hands = played(course());
    while app.link.range().unwrap().phase() == Phase::Ready {
        app.tick(&mut hands);
    }
    for _ in 0..19_300 {
        app.tick(&mut idle);
    }
    assert_eq!(news(&app), Some(WeekNews::TooLong));
    assert_eq!(app.link.range().unwrap().phase(), Phase::Live, "one may still get to the end of it");
    app.press(Code::KeyR);
    assert_eq!(news(&app), None);
    assert!(!heard.try_iter().any(|h| h.what.starts_with("POST /weekly/run")));
}
