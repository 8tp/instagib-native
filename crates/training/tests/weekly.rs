//! This week's challenge through the surface, from the page that leads to it until the server's word. Once
//! against a server of this test, whose answers are those of the real one, and once against the real one.

mod app;

use std::time::{Duration, Instant};

use aim_ui::input::Code;
use app::server::{BOARD, Heard, TAKEN, server};
use app::{App, folder, idle, played, steady};
use ig_desk::Desk;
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
    let run = "POST /weekly/run?ticket=2973.1798778675796.G8YEwuU9a";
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
