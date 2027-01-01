//! The whole way with a real server: into the Drive-in, over to every machine, down on a seat, and
//! rounds to their end. What is to be seen has to be what the server said.
//!
//! ```sh
//! node tools/town/run.mjs ../instagib-web-2.1.3 <folder> 8841
//! INSTAGIB_SERVER=ws://127.0.0.1:8841/ws/instagib cargo test -p ig-casino -- --ignored --nocapture
//! ```
//!
//! `CASINO_GAME=poker,drop` and `CASINO_ROUNDS=20` say what is played (six at least, so that the list of
//! the past holds no older ones), `CASINO_NAME` who plays.

use std::time::{Duration, Instant};

use ig_desk::{Desk, Sign};
use ig_net::{Client, Event, Status};
use ig_shell::Keep;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::Casino;
use crate::book::tables;
use crate::hall::Info;
use crate::lab::{Lab, Line};
use crate::played::{cabinet, press, settle};
use crate::wire::{Choice, Game, Risk, Round};

const FRAME: f64 = 1.0 / 60.0;
/// So much faster than it is the machines run here.
const FASTER: f64 = 6.0;
/// Metres a second: no faster than somebody runs.
const RUNS: f64 = 7.0;
const TICK: f64 = 1.0 / 64.0;

struct Real {
    url: String,
    client: Client,
    events: Vec<Event>,
    /// What the server said about our rounds, all of it.
    rounds: Vec<Round>,
    sat_no: Option<String>,
    at: Option<[f64; 3]>,
    tick: u32,
}

impl Real {
    fn connect(url: &str, cookie: Option<String>) -> Real {
        let client = Client::connect(url, &["plaza"], cookie).expect("a thread");
        let (events, rounds) = (Vec::new(), Vec::new());
        Real { url: url.into(), client, events, rounds, sat_no: None, at: None, tick: 0 }
    }
}

impl Line for Real {
    fn say(&mut self, message: &Value, _now: f64) {
        self.client.say(message.clone());
    }

    fn heard(&mut self, _now: f64) -> Vec<Value> {
        std::thread::sleep(Duration::from_secs_f64(FRAME / FASTER));
        self.client.poll(&mut self.events);
        let mut pages = Vec::new();
        for event in self.events.drain(..) {
            let Event::Page(m) = event else { continue };
            let round = if m["type"] == "casino" { &m["round"] } else { &m };
            match m["type"].as_str().unwrap_or_default() {
                "casino-round" | "casino" => self.rounds.extend(Round::deserialize(round)),
                "casino-no" => println!("refused: {m}"),
                "hub-sit-no" => self.sat_no = m["why"].as_str().map(str::to_owned),
                "joined" => self.at = Some(["x", "y", "z"].map(|k| m["spawn"][k].as_f64().unwrap())),
                _ => {}
            }
            pages.push(m);
        }
        pages
    }
}

type Here = Lab<Real>;

/// Goes on until it is so.
fn until(lab: &mut Here, what: &str, mut so: impl FnMut(&mut Here) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !so(lab) {
        assert!(Instant::now() < end, "never: {what}");
        lab.tick(FRAME);
    }
}

fn enter(lab: &mut Here) {
    until(lab, "on the line", |lab| lab.line.client.status == Status::Online);
    lab.line.client.say(json!({ "type": "hub-enter" }));
    until(lab, "in the Drive-in", |lab| lab.line.at.is_some());
}

/// In a straight line, as the server sees no walls.
fn walk(lab: &mut Here, to: [f64; 3]) {
    let mut at = lab.line.at.expect("in the Drive-in");
    loop {
        let way = [0, 1, 2].map(|i| to[i] - at[i]);
        let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        if far < 0.5 {
            break;
        }
        let share = (RUNS * TICK / far).min(1.0);
        at = [0, 1, 2].map(|i| at[i] + way[i] * share);
        lab.line.tick += 1;
        lab.line.client.upload(at, (-way[0]).atan2(-way[2]), 0.0, lab.line.tick, 0, None);
        std::thread::sleep(Duration::from_secs_f64(TICK));
        if lab.line.tick.is_multiple_of(8) {
            lab.tick(FRAME);
        }
    }
    lab.line.at = Some(at);
}

#[derive(Deserialize)]
struct Place {
    game: Game,
    x: f64,
    y: f64,
    z: f64,
}

fn places() -> Vec<Place> {
    #[derive(Deserialize)]
    struct Places {
        seats: Vec<Place>,
    }
    ig_items::all().part::<Places>("casino").expect("the seats").seats
}

/// Over to the first free seat of this game, down on it, and the window opens.
fn sit(lab: &mut Here, game: Game) {
    for (i, seat) in places().iter().enumerate().filter(|(_, s)| s.game == game) {
        walk(lab, [seat.x, seat.y, seat.z]);
        lab.line.sat_no = None;
        lab.line.client.say(json!({ "type": "hub-sit", "seat": i }));
        until(lab, "down", |lab| lab.line.sat_no.is_some() || lab.casino.game() == Some(game));
        if lab.casino.game() == Some(game) {
            lab.open();
            lab.answer();
            until(lab, "ready", |lab| lab.casino.ready() && lab.casino.hall.table.purse.is_some());
            settle(lab, 200.0);
            return;
        }
        println!("{game:?}, seat {i}: {:?}", lab.line.sat_no);
    }
    panic!("no seat at {game:?}");
}

fn stand(lab: &mut Here) {
    lab.key("Escape");
    until(lab, "up", |lab| lab.casino.game().is_none());
}

/// What is to be seen, and the coins, are what the server said last.
fn compare(lab: &Here) -> Round {
    let round = lab.line.rounds.last().expect("a round").clone();
    cabinet(lab).shows(&round);
    assert_eq!(lab.casino.hall.purse(), Some(round.purse.coins), "the purse");
    round
}

/// Something of what the server lets us do, a different one each time.
fn choice(round: &Round, i: usize) -> String {
    let can = |what: &str| round.can.iter().any(|c| c == what);
    let pick = |all: &[&str]| all.iter().cycle().skip(i).find(|m| can(m)).map(|m| m.to_string());
    match round.game {
        Game::Mines if can("open") && !(can("take") && i % 4 == 3) => {
            let open = round.view.open.clone().unwrap_or_default();
            let free = (0..25).map(|k| (k * 7 + i * 3) % 25).find(|k| !open.contains(k));
            format!("open:{}", free.unwrap())
        }
        Game::Mines => "take".into(),
        Game::Poker => format!("draw:{}", ["", "0", "13", "024", "01234"][i % 5]),
        Game::Double => format!("film:{}", ["western", "monster"][i % 2]),
        _ => pick(&["split", "double", "hit", "stand", "stand"]).expect("a move"),
    }
}

/// The open round to its end.
fn finish(lab: &mut Here, i: usize) {
    let game = lab.casino.game().unwrap();
    for k in 0.. {
        settle(lab, 400.0);
        let round = compare(lab);
        if round.done {
            let Round { n, step, staked, won, .. } = round;
            return println!("{game:?} {n}: {staked} in, {} back, {step} moves", won as f64 / 100.0);
        }
        let what = choice(&round, i + k);
        let before = lab.line.rounds.len();
        press(lab, game, &what);
        until(lab, &format!("an answer to {what} of {:?}", round.can), |lab| lab.line.rounds.len() > before);
    }
}

/// How the `i`th round of a game is set up.
fn set(lab: &mut Here, game: Game, i: usize) {
    let hall = &mut lab.casino.hall;
    hall.last.risk = [Risk::Low, Risk::Middle, Risk::High][i % 3];
    hall.last.rows = [8, 12, 16][i / 3 % 3];
    hall.last.mines = [1, 3, 5, 10][i % 4];
    let how = Choice {
        risk: (game == Game::Drop).then_some(hall.last.risk),
        rows: (game == Game::Drop).then_some(hall.last.rows),
        mines: (game == Game::Mines).then_some(hall.last.mines),
    };
    let bets = tables().bets(game, how);
    hall.keep_bet(game, bets[i % 2]);
    lab.tick(FRAME);
}

fn begin(lab: &mut Here) {
    let game = lab.casino.game().unwrap();
    let bet = lab.casino.hall.bet_on_page(game);
    assert_eq!(lab.casino.hall.why(bet), None, "{game:?} for {bet}");
    let before = lab.line.rounds.len();
    lab.go();
    until(lab, "a round", |lab| lab.line.rounds.len() > before);
    assert_eq!(lab.line.rounds.len(), before + 1, "one press, one round");
}

/// At Drop the next one goes while the ones before still fall.
fn many_balls(lab: &mut Here) {
    let before = lab.line.rounds.len();
    for _ in 0..4 {
        lab.go();
        (0..12).for_each(|_| lab.tick(FRAME));
    }
    until(lab, "four of them", |lab| lab.line.rounds.len() == before + 4);
    settle(lab, 60.0);
    let last = compare(lab);
    println!("Drop: four at once, {} coins", last.purse.coins);
}

/// Opens the rounds of the past and waits for what it says then.
fn past(lab: &mut Here, says: &str) {
    lab.casino.hall.info = Some(Info::Past);
    let mut open = false;
    until(lab, says, |lab| {
        lab.draw();
        lab.answer();
        open |= !open && lab.click_words("Open it");
        open && lab.click_words(says)
    });
    lab.key("Escape");
    assert_eq!(lab.casino.hall.info, None);
}

fn somebody(url: &str) -> Here {
    let mut desk = Desk::new(url, None);
    let name = std::env::var("CASINO_NAME").unwrap_or("tester".into());
    desk.sign_in(&Sign { username: name.clone(), password: "tester-123".into(), email: None });
    let end = Instant::now() + Duration::from_secs(10);
    while desk.me().name() != Some(&name) {
        assert!(Instant::now() < end, "nobody let us in");
        desk.step();
        std::thread::sleep(Duration::from_millis(5));
    }
    let line = Real::connect(url, desk.cookie());
    let mut lab = Lab::new(Casino::default(), line, (1440, 810), desk);
    let folder = std::env::temp_dir().join(format!("casino-online-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    lab.keep = Keep(Some(folder));
    enter(&mut lab);
    lab
}

/// Whether this game is to be played now.
fn wanted(game: &Game) -> bool {
    std::env::var("CASINO_GAME").map_or(true, |all| all.split(',').any(|name| name == game.name()))
}

#[test]
#[ignore = "needs a server"]
fn every_machine_on_a_real_server() {
    let url = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let many: usize = std::env::var("CASINO_ROUNDS").map_or(8, |n| n.parse().unwrap()).max(6);
    let mut lab = somebody(&url);
    for game in Game::ALL.into_iter().filter(wanted) {
        sit(&mut lab, game);
        // One that somebody left here waits for them.
        if lab.casino.hall.table.round.is_some() {
            finish(&mut lab, 0);
        }
        for i in 0..many {
            set(&mut lab, game, i);
            begin(&mut lab);
            finish(&mut lab, i);
        }
        if game == Game::Drop {
            many_balls(&mut lab);
        }
        // Every one has to be marked as the same.
        past(&mut lab, "Played again, all the same.");
        println!("{game:?}: {} of {many} rounds played again, all the same", many.min(6));
        stand(&mut lab);
    }
    if let Some(folder) = &lab.keep.0 {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// The line goes in the middle of a round: back at the same machine the round lies there as it was.
#[test]
#[ignore = "needs a server"]
fn a_round_waits_for_who_comes_back() {
    let url = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let mut lab = somebody(&url);
    for game in [Game::Blackjack, Game::Poker, Game::Mines].into_iter().filter(wanted) {
        sit(&mut lab, game);
        set(&mut lab, game, 1);
        begin(&mut lab);
        finish(&mut lab, 1);
        for i in 0.. {
            set(&mut lab, game, 1);
            begin(&mut lab);
            settle(&mut lab, 30.0);
            if !compare(&lab).done {
                break;
            }
            assert!(i < 9, "every round ends at once");
        }
        past(&mut lab, "Finish your open round first.");
        let was = lab.line.rounds.last().unwrap().clone();
        let cookie = lab.desk.cookie();
        lab.line = Real::connect(&lab.line.url.clone(), cookie);
        enter(&mut lab);
        assert_eq!(lab.casino.game(), None, "nobody sits after coming in anew");
        sit(&mut lab, game);
        let now = compare(&lab);
        assert_eq!((now.n, now.step, &now.view), (was.n, was.step, &was.view));
        finish(&mut lab, 1);
        stand(&mut lab);
    }
}
