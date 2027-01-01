//! Two clients in a room of a real server. Start one in the web game's folder and say where:
//!
//! ```sh
//! PORT=8788 DATA_DIR=$(mktemp -d) npx tsx server/index.ts
//! INSTAGIB_SERVER=ws://localhost:8788/ws/instagib cargo test -p instagib --test online -- --ignored --nocapture
//! ```

#[path = "../../presence/tests/fake/mod.rs"]
mod fake;

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use aim_rt::clock::now_ns;
use aim_ui::input::{Code, Event, KeyPress, NamedKey};
use ig_net::message::Mode;
use ig_net::{Client, Status};
use ig_sim::constants::*;
use ig_sim::{Input, Vec3, nearest_wall};
use instagib::bots::{Dice, Stand};
use instagib::menu::{Ask, Page};
use instagib::picture;
use instagib::play::{Game, News, Who};
use instagib::settings::Settings;
use instagib::stage::Stage;
use instagib::world::MAPS;

struct Seat {
    game: Game,
    /// Where it was, and when, by the clock both share.
    path: VecDeque<(u64, Vec3)>,
    dice: Dice,
    turn: f64,
    detour: f64,
    shots: u32,
    hits: u32,
    kills: u32,
    deaths: u32,
    beams: u32,
    /// How often they saw the other one taunt.
    taunts: u32,
}

impl Seat {
    fn new(url: &str, seed: u64) -> Seat {
        let line = Client::connect(url, &MAPS.map(|m| m.0), None).expect("a thread");
        let game = Game::online(line).expect("the street");
        Seat {
            game,
            path: VecDeque::new(),
            dice: Dice::new(seed),
            turn: 0.0,
            detour: 0.0,
            shots: 0,
            hits: 0,
            kills: 0,
            deaths: 0,
            beams: 0,
            taunts: 0,
        }
    }

    /// Runs at the other one, and shoots when it sees them and is `armed`.
    fn frame(&mut self, armed: bool) {
        let game = &mut self.game;
        // Straight at the other one; along the walls for a while when that does not work.
        let pi = std::f64::consts::PI;
        let ahead = ig_sim::view_dir(game.me.yaw, 0.0);
        let blocked = nearest_wall(game.me.eye(), ahead, &game.world.walls).is_some_and(|w| w.0 < 2.0);
        if blocked && self.detour <= 0.0 {
            self.detour = 0.4 + self.dice.roll();
            self.turn = if self.dice.roll() < 0.5 { 1.0 } else { -1.0 };
        }
        self.detour -= 0.004;
        let me = game.me.pos;
        let turn = match game.people().first() {
            _ if blocked => self.turn * 0.05,
            Some(them) if self.detour <= 0.0 => {
                let want = (me[0] - them.feet[0]).atan2(me[2] - them.feet[2]);
                ((want - game.me.yaw + pi).rem_euclid(2.0 * pi) - pi).clamp(-0.02, 0.02)
            }
            _ => 0.0,
        };
        let jump = self.dice.roll() < 0.02;
        game.advance(|| Input { forward: true, jump, ..Input::default() });
        game.look(turn, -game.me.pitch * 0.02);
        self.path.push_back((now_ns(), game.eye()));
        if self.path.len() > 400 {
            self.path.pop_front();
        }
        if armed && game.reload <= 0.0 && game.countdown() <= 0.0 && game.alive() {
            let eye = game.eye();
            let seen = game.people().iter().filter(|p| !p.safe).find_map(|p| {
                let to: Vec3 = std::array::from_fn(|i| p.feet[i] + [0.0, 0.9, 0.0][i] - eye[i]);
                let far = to.iter().map(|v| v * v).sum::<f64>().sqrt();
                let dir = to.map(|v| v / far);
                nearest_wall(eye, dir, &game.world.walls).is_none_or(|w| w.0 > far).then_some(dir)
            });
            if let Some(d) = seen {
                (game.me.yaw, game.me.pitch) = ((-d[0]).atan2(-d[2]), d[1].asin());
                assert!(game.fire());
                self.shots += 1;
            }
        }
        for news in game.news.drain(..) {
            match news {
                News::Hit { .. } => self.hits += 1,
                News::Kill { killer: Who::Me, .. } => self.kills += 1,
                News::Kill { victim: Who::Me, .. } => self.deaths += 1,
                News::Shot { by: Who::Peer(_), .. } => self.beams += 1,
                News::Taunt { by: Who::Peer(_), .. } => self.taunts += 1,
                News::Refused(what) => panic!("the server said {what}"),
                _ => {}
            }
        }
    }

    fn at(&self, t: u64) -> Option<Vec3> {
        let i = self.path.partition_point(|p| p.0 <= t);
        let (a, b) = (self.path.get(i.checked_sub(1)?)?, self.path.get(i)?);
        let share = (t - a.0) as f64 / (b.0 - a.0).max(1) as f64;
        Some(std::array::from_fn(|k| a.1[k] + (b.1[k] - a.1[k]) * share))
    }
}

#[test]
#[ignore = "needs a server"]
fn two_clients_play() {
    let url = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let mut a = Seat::new(&url, 11);
    let mut b = Seat::new(&url, 29);
    let frame = Duration::from_millis(4);
    let begin = Instant::now();
    let pause = |seats: [&mut Seat; 2]| {
        for seat in seats {
            seat.frame(false);
        }
        assert!(begin.elapsed() < Duration::from_secs(20), "nothing happened");
        std::thread::sleep(frame);
    };
    let status = |s: &Seat| s.game.line.as_ref().unwrap().status.clone();
    while [&a, &b].iter().any(|s| status(s) != Status::Online || s.game.line.as_ref().unwrap().me.is_none()) {
        pause([&mut a, &mut b]);
    }
    a.game.line.as_mut().unwrap().create("containeryard", Mode::Duel, false, 2, false);
    while !a.game.joined {
        pause([&mut a, &mut b]);
    }
    let room = a.game.line.as_ref().unwrap().room().expect("joined one").to_owned();
    b.game.line.as_mut().unwrap().join(&room);
    while a.game.people().is_empty() || b.game.people().is_empty() {
        pause([&mut a, &mut b]);
    }
    assert_eq!(b.game.world.map.head.id, "containeryard");

    let mut off: Vec<f64> = Vec::new();
    let play = Instant::now();
    let long = Duration::from_secs(std::env::var("SECONDS_OF_PLAY").ok().and_then(|s| s.parse().ok()).unwrap_or(30));
    while play.elapsed() < long {
        let next = Instant::now() + frame;
        a.frame(true);
        b.frame(false);
        // Where A sees B, against where B was that long ago.
        let line = a.game.line.as_ref().unwrap();
        if play.elapsed() > Duration::from_secs(8)
            && let [p] = a.game.people()
            && b.game.alive()
        {
            let then = now_ns() - (line.delay.ms() * 1e6) as u64;
            if let Some(eye) = b.at(then) {
                let gap = (0..3).map(|i| (p.feet[i] + [0.0, EYE_HEIGHT, 0.0][i] - eye[i]).powi(2)).sum::<f64>().sqrt();
                if gap < 3.0 {
                    off.push(gap);
                }
            }
        }
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    off.sort_by(f64::total_cmp);
    let line = a.game.line.as_ref().unwrap();
    println!(
        "{} shots, {} looked like hits, {} kills; the other died {} times and saw {} beams",
        a.shots, a.hits, a.kills, b.deaths, b.beams
    );
    println!(
        "delay {:.1} ms, ping {:.2} ms; seen within {:.3} m of where they were (median), {:.3} m (95%)",
        line.delay.ms(),
        line.clock.rtt(),
        off[off.len() / 2],
        off[off.len() * 95 / 100],
    );
    println!("score {} : {}, deaths {} : {}", a.game.frags, b.game.frags, a.game.deaths, b.game.deaths);
    assert!(a.kills > 0 && a.kills == b.deaths);
    assert!(b.beams >= a.shots.saturating_sub(1), "every shot is seen");
    assert!(a.kills * 10 >= a.hits * 9, "what looks like a hit is one");
    assert_eq!(u32::from(a.game.frags), a.kills);
}

/// From the first page into a match with a stranger, a word in the chat, and out again.
#[test]
#[ignore = "needs a server"]
fn a_match_found_from_the_menu() {
    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let settings = Settings { server, fine: false, ..Settings::default() };
    let (mut stage, _mouse) = picture::stage(settings, (640, 360)).expect("a graphics card");
    let begin = Instant::now();
    let until = |stage: &mut Stage, what: &str, done: &dyn Fn(&Stage) -> bool| {
        let start = Instant::now();
        while !done(stage) {
            assert!(start.elapsed() < Duration::from_secs(8), "no {what}: {:?}", stage.menu.trouble);
            std::thread::sleep(Duration::from_millis(4));
            stage.step(0.004, now_ns()).unwrap();
        }
    };
    let key = |stage: &mut Stage, named: NamedKey, code: Code| {
        stage.event(Event::Key(KeyPress { code, ..KeyPress::named(named) }));
        stage.event(Event::Key(KeyPress { code, down: false, ..KeyPress::named(named) }));
    };
    stage.lobby = true;
    stage.online(None).unwrap();
    until(&mut stage, "match", &|s| s.menu.page == Page::Match);
    assert!(stage.game.joined && !stage.menu.waiting);
    println!("in a match on {} after {:.2} s", stage.game.world.map.head.name, begin.elapsed().as_secs_f64());

    key(&mut stage, NamedKey::Unidentified, Code::KeyY);
    until(&mut stage, "field", &|s| s.hud.writing.is_some());
    stage.step(0.004, now_ns()).unwrap();
    stage.event(Event::Text("good game".into()));
    stage.step(0.004, now_ns()).unwrap();
    key(&mut stage, NamedKey::Enter, Code::Enter);
    until(&mut stage, "answer", &|s| s.hud.heard().is_some_and(|(_, text)| text == "good game"));
    assert!(stage.hud.writing.is_none());

    key(&mut stage, NamedKey::Escape, Code::Escape);
    assert_eq!(stage.menu.page, Page::Pause);
    stage.step(0.004, now_ns()).unwrap();
    // Out of the match, and the line stays: the server's list comes back.
    stage.menu.page = Page::Pause;
    stage.obey(Ask::Leave).unwrap();
    until(&mut stage, "list", &|s| s.menu.page == Page::Home && s.game.rooms.is_some());
    println!("{} open matches", stage.game.rooms.as_ref().unwrap().len());

    // Nobody listens there.
    (stage.lobby, stage.game.line) = (false, None);
    stage.settings.server = "ws://127.0.0.1:9/ws/instagib".into();
    stage.online(None).unwrap();
    until(&mut stage, "bad news", &|s| s.menu.trouble.is_some());
}

/// Three against three with the server's bots, and the board of it. PICTURES: a folder for what it
/// looks like.
#[test]
#[ignore = "needs a server"]
fn a_match_in_teams() {
    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let settings = Settings { server, ..Settings::default() };
    let (mut stage, _mouse) = picture::stage(settings, (1440, 810)).expect("a graphics card");
    stage.complete = true;
    let create = Ask::Create { map: "derrick".into(), mode: Mode::Tdm, public: false, capacity: 6, bots: true };
    stage.obey(create).unwrap();
    let begin = Instant::now();
    let picture = |stage: &mut Stage, name: &str| {
        let Ok(folder) = std::env::var("PICTURES") else { return };
        let frame = stage.presenter.begin().unwrap().unwrap();
        stage.draw(frame);
        let to = std::path::Path::new(&folder).join(name);
        stage.presenter.offscreen_target().unwrap().save_png(&stage.gpu, &to).unwrap();
    };
    let mut drawn = false;
    // Somebody may be dead at any one moment.
    let mut teams = std::collections::HashMap::new();
    while begin.elapsed() < Duration::from_secs(12) {
        std::thread::sleep(Duration::from_millis(8));
        stage.step(0.008, now_ns()).unwrap();
        teams.extend(stage.game.people().iter().filter_map(|p| Some((p.who, p.team?))));
        if stage.game.joined && !drawn && begin.elapsed() > Duration::from_secs(9) {
            drawn = true;
            // From behind each of them, for the names.
            for (i, p) in stage.game.people().iter().enumerate().map(|(i, p)| (i, (p.feet, p.yaw))).collect::<Vec<_>>()
            {
                let (feet, yaw) = p;
                let eye = [feet[0] + yaw.sin() * 4.0, feet[1] + 1.9, feet[2] + yaw.cos() * 4.0].map(|v| v as f32);
                stage.from = Some(ig_render::View { eye, yaw: yaw as f32, pitch: -0.1, fov: 1.2 });
                stage.step(0.001, now_ns()).unwrap();
                picture(&mut stage, &format!("team-{i}.png"));
            }
            stage.from = None;
            stage.hud.scores = true;
        }
    }
    picture(&mut stage, "team-board.png");
    let teams: Vec<u8> = teams.into_values().collect();
    println!(
        "{} others, {} of them in our team",
        teams.len(),
        teams.iter().filter(|t| Some(**t) == stage.game.team()).count()
    );
    assert!(teams.contains(&0) && teams.contains(&1));
}

/// Somebody plays with the server's bots, and another one looks on through everybody's eyes until
/// they have left.
#[test]
#[ignore = "needs a server"]
fn a_match_to_watch() {
    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let mut seat = Seat::new(&server, 3);
    let settings = Settings { server, ..Settings::default() };
    let (mut stage, _mouse) = picture::stage(settings, (1440, 810)).expect("a graphics card");
    (stage.complete, stage.lobby) = (true, true);
    let both = |seat: &mut Seat, stage: &mut Stage, what: &str, done: &dyn Fn(&Seat, &Stage) -> bool| {
        let begin = Instant::now();
        while !done(seat, stage) {
            assert!(begin.elapsed() < Duration::from_secs(12), "no {what}: {:?}", stage.menu.trouble);
            std::thread::sleep(Duration::from_millis(4));
            seat.frame(true);
            seat.game.news.clear();
            stage.step(0.004, now_ns()).unwrap();
        }
    };
    both(&mut seat, &mut stage, "line", &|seat, _| seat.game.line.as_ref().unwrap().status == Status::Online);
    seat.game.line.as_mut().unwrap().create("derrick", Mode::Tdm, false, 6, true);
    both(&mut seat, &mut stage, "match", &|seat, _| seat.game.joined);
    let line = seat.game.line.as_ref().unwrap();
    let (room, them) = (line.room().unwrap().to_owned(), line.me.unwrap());

    stage.obey(Ask::Watch(room)).unwrap();
    both(&mut seat, &mut stage, "picture", &|_, s| s.game.watch.as_ref().is_some_and(|w| w.there));
    assert_eq!((stage.menu.page, stage.game.joined), (Page::Match, false));
    assert!(!stage.wishes.contains(&instagib::stage::Wish::Hold(true)), "the pointer stays a pointer");
    both(&mut seat, &mut stage, "team", &|_, s| s.game.watch.as_ref().unwrap().all.len() == 6);
    let key = |stage: &mut Stage, code: Code| {
        for down in [true, false] {
            stage.event(Event::Key(KeyPress { code, down, ..KeyPress::named(NamedKey::Unidentified) }));
        }
    };
    for _ in 0..6 {
        if stage.game.watch.as_ref().unwrap().who != Some(them) {
            key(&mut stage, Code::KeyD);
        }
    }
    assert_eq!(stage.game.watch.as_ref().unwrap().who, Some(them));
    both(&mut seat, &mut stage, "start", &|seat, s| {
        seat.game.countdown() <= 0.0 && s.game.watch.as_ref().unwrap().there
    });
    // Where they were a moment ago, and we are none of those we see.
    let mut off = f64::MAX;
    for _ in 0..200 {
        both(&mut seat, &mut stage, "frame", &|_, _| true);
        seat.frame(true);
        stage.step(0.004, now_ns()).unwrap();
        std::thread::sleep(Duration::from_millis(4));
        let eye = stage.game.eye();
        let far = |p: &(u64, Vec3)| (0..3).map(|i| (p.1[i] - eye[i]).powi(2)).sum::<f64>().sqrt();
        off = off.min(seat.path.iter().map(far).fold(f64::MAX, f64::min));
    }
    assert!(off < 0.05, "{off} m beside their eyes");
    assert!(stage.game.people().iter().all(|p| p.who != Who::Me && p.who != Who::Peer(them)));
    if let Ok(folder) = std::env::var("PICTURES") {
        for (name, scores) in [("watch.png", false), ("watch-board.png", true)] {
            both(&mut seat, &mut stage, "life", &|_, s| s.game.alive());
            stage.hud.scores = scores;
            stage.step(0.004, now_ns()).unwrap();
            let frame = stage.presenter.begin().unwrap().unwrap();
            stage.draw(frame);
            let to = std::path::Path::new(&folder).join(name);
            stage.presenter.offscreen_target().unwrap().save_png(&stage.gpu, &to).unwrap();
        }
    }

    seat.game.line.as_mut().unwrap().leave();
    both(&mut seat, &mut stage, "end", &|_, s| s.menu.page == Page::Home);
    assert!(stage.game.watch.is_none() && stage.menu.trouble.is_some());
}

/// The pause of a match with somebody else: the pointer on their row, and why they are reported. Then
/// the same match as if it were one for the hill.
#[test]
#[ignore = "needs a server"]
fn a_pause_and_a_hill() {
    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let mut seat = Seat::new(&server, 7);
    let settings = Settings { server: server.clone(), begun: 9, ..Settings::default() };
    let (mut stage, _mouse) = picture::stage(settings, (1440, 810)).expect("a graphics card");
    stage.others = instagib::others::Others::new(ig_desk::Desk::new(&server, None), None);
    (stage.complete, stage.lobby) = (true, true);
    stage.ui.written();
    let both = |seat: &mut Seat, stage: &mut Stage, what: &str, done: &dyn Fn(&Seat, &Stage) -> bool| {
        let begin = Instant::now();
        while !done(seat, stage) {
            assert!(begin.elapsed() < Duration::from_secs(12), "no {what}: {:?}", stage.menu.trouble);
            std::thread::sleep(Duration::from_millis(4));
            seat.frame(false);
            seat.game.news.clear();
            stage.step(0.004, now_ns()).unwrap();
        }
    };
    both(&mut seat, &mut stage, "line", &|seat, _| seat.game.line.as_ref().unwrap().status == Status::Online);
    seat.game.line.as_mut().unwrap().create("causeway", Mode::Ffa, false, 6, true);
    both(&mut seat, &mut stage, "match", &|seat, _| seat.game.joined);
    let line = seat.game.line.as_ref().unwrap();
    let (room, them) = (line.room().unwrap().to_owned(), line.name(&line.me.unwrap()).to_owned());
    stage.obey(Ask::Join(room.clone())).unwrap();
    both(&mut seat, &mut stage, "match of both", &|_, s| s.game.joined && s.game.countdown() <= 0.0);

    let picture = |stage: &mut Stage, name: &str| {
        let Ok(folder) = std::env::var("PICTURES") else { return };
        let frame = stage.presenter.begin().unwrap().unwrap();
        stage.draw(frame);
        let to = std::path::Path::new(&folder).join(name);
        stage.presenter.offscreen_target().unwrap().save_png(&stage.gpu, &to).unwrap();
    };
    let rest = |seat: &mut Seat, stage: &mut Stage| {
        for _ in 0..60 {
            seat.frame(false);
            stage.step(0.008, now_ns()).unwrap();
            std::thread::sleep(Duration::from_millis(4));
        }
    };
    // Lines change places with the scores, and then the pointer is over somebody else.
    // (Whoever is next to us stands beside our own score as well, which is written first.)
    let place = |stage: &mut Stage, words: &str| stage.ui.written().iter().rfind(|w| w.0 == words).map(|w| w.1);
    let click = |seat: &mut Seat, stage: &mut Stage, words: &str, press: bool| {
        for _ in 0..20 {
            let Some(r) = place(stage, words) else {
                rest(seat, stage);
                continue;
            };
            stage.event(Event::PointerMoved(aim_ui::geom::vec2(r.x + r.w / 2.0, r.y + r.h / 2.0)));
            stage.step(0.004, now_ns()).unwrap();
            if place(stage, words).is_none_or(|now| (now.x, now.y) != (r.x, r.y)) {
                continue;
            }
            for event in [Event::PointerDown, Event::PointerUp].into_iter().filter(|_| press) {
                stage.event(event(aim_ui::input::MouseButton::Left));
                stage.step(0.004, now_ns()).unwrap();
            }
            return rest(seat, stage);
        }
        panic!("no {words} that stays where it is in {:?}", stage.ui.written());
    };
    stage.page(Page::Pause);
    rest(&mut seat, &mut stage);
    click(&mut seat, &mut stage, "Invite friends", true);
    let link = stage.ui.clipboard.get();
    assert!(link.is_some_and(|l| l.ends_with(&format!("/?join={room}"))));
    // Their line may move on between the pointer's way to it and the press on what shows there then.
    for _ in 0..10 {
        click(&mut seat, &mut stage, &them, false);
        if place(&mut stage, "Report").is_none() {
            continue;
        }
        picture(&mut stage, "pause.png");
        let Some(r) = place(&mut stage, "Report") else { continue };
        stage.event(Event::PointerMoved(aim_ui::geom::vec2(r.x + r.w / 2.0, r.y + r.h / 2.0)));
        for event in [Event::PointerDown, Event::PointerUp] {
            stage.event(event(aim_ui::input::MouseButton::Left));
            stage.step(0.004, now_ns()).unwrap();
        }
        rest(&mut seat, &mut stage);
        if place(&mut stage, "Cheating").is_some() {
            break;
        }
        stage.page(Page::Pause);
    }
    picture(&mut stage, "pause-report.png");
    assert_eq!(stage.menu.page, Page::Pause, "that was no press beside everything");
    click(&mut seat, &mut stage, "Cheating", true);
    picture(&mut stage, "pause-thanks.png");
    both(&mut seat, &mut stage, "end of it", &|_, s| s.others.desk.idle());
    for _ in 0..8 {
        rest(&mut seat, &mut stage);
    }
    // A bot cannot be reported, and a press on its row goes on with the match.
    let bot = stage.game.people().iter().find(|p| stage.game.side(p.who).bot).map(|p| stage.game.name(p.who));
    click(&mut seat, &mut stage, &bot.expect("bots"), true);
    assert_eq!(stage.menu.page, Page::Match, "{:?}", stage.ui.written());

    let now = stage.game.line.as_ref().unwrap().server_now();
    let place = |id: &str, x: f64, y: f64, z: f64| ig_net::message::Place { id: id.into(), x, y, z, w: 7.0, d: 6.0 };
    let bots: Vec<_> = stage.game.people().iter().map(|p| p.who).collect();
    let id = |nth: usize| match bots.get(nth) {
        Some(Who::Peer(id)) => Some(*id),
        _ => None,
    };
    let hill = ig_net::message::Hill {
        hill: place("north-gate", 0.0, 6.0, -24.0),
        next: None,
        moves_at: now + 31_000.0,
        by: id(0),
        vs: None,
        team: None,
        contested: false,
    };
    let away = ig_net::message::Hill {
        hill: place("south-gate", 0.0, 6.0, 24.0),
        next: Some(place("west-keep", -39.0, 10.5, 0.0)),
        vs: id(1),
        contested: true,
        moves_at: now + 9_000.0,
        ..hill.clone()
    };
    for (name, hill, turn) in [("hill.png", hill, 0.0), ("hill-contested.png", away, 2.6)] {
        let line = stage.game.line.as_mut().unwrap();
        (line.mode, line.hill) = (Mode::Hill, Some(hill));
        stage.game.look(turn, 0.0);
        rest(&mut seat, &mut stage);
        both(&mut seat, &mut stage, "life", &|_, s| s.game.alive());
        picture(&mut stage, name);
    }
    stage.hud.scores = true;
    rest(&mut seat, &mut stage);
    picture(&mut stage, "hill-board.png");
}

/// Two in an open match: what Discord shows of one of them, and a friend there who asks to come in.
#[test]
#[ignore = "needs a server"]
fn discord_leads_into_an_open_match() {
    use fake::{Fake, Heard};
    use ig_presence::{Pace, frame};
    use instagib::discord::Discord;
    use instagib::link::Link;
    use serde_json::{Value, json};

    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let mut seat = Seat::new(&server, 11);
    let settings = Settings { server: server.clone(), begun: 9, ..Settings::default() };
    let (mut stage, _mouse) = picture::stage(settings, (1440, 810)).expect("a graphics card");
    (stage.complete, stage.lobby) = (true, true);
    stage.ui.written();
    let mut discord = Fake::at(fake::path("online"));
    let ms = Duration::from_millis;
    let fast =
        Pace { every: ms(50), settle: ms(10), quiet: ms(0), answer: ms(20_000), listen: ms(1000), again: [ms(20); 5] };
    stage.discord = Discord::paced(Some(fake::path("online")), fast);
    stage.step(0.004, now_ns()).unwrap();
    let mut peer = discord.welcome();
    let mut shown = Vec::new();
    let mut both = |seat: &mut Seat, stage: &mut Stage, what: &str, done: &dyn Fn(&Seat, &Stage, &[Value]) -> bool| {
        let begin = Instant::now();
        while !done(seat, stage, &shown) {
            assert!(begin.elapsed() < Duration::from_secs(12), "no {what}: {:?} {shown:?}", stage.menu.trouble);
            seat.frame(false);
            seat.game.news.clear();
            stage.step(0.004, now_ns()).unwrap();
            if let Heard::Frame(frame) = peer.listen(ms(4)) {
                shown.push(serde_json::from_slice(&frame.body).unwrap());
            }
        }
        std::mem::take(&mut shown)
    };
    both(&mut seat, &mut stage, "line", &|seat, _, _| seat.game.line.as_ref().unwrap().status == Status::Online);
    seat.game.line.as_mut().unwrap().create("lounge", Mode::Ffa, true, 6, true);
    both(&mut seat, &mut stage, "match", &|seat, _, _| seat.game.joined);
    let room = seat.game.line.as_ref().unwrap().room().unwrap().to_owned();
    both(&mut seat, &mut stage, "list with it", &|_, s, _| {
        s.others.lobby.rooms.iter().chain(&s.game.rooms).flatten().any(|r| r.id == room)
    });
    let link = Link::read(&format!("instagib://join/{}", room.to_lowercase()), "").unwrap();
    stage.follow(link.clone()).unwrap();
    let full = |s: &Value| s["args"]["activity"]["party"]["size"] == json!([2, 6]);
    let said = both(&mut seat, &mut stage, "party of two", &|_, _, shown| shown.iter().any(full));
    let status = &said.iter().find(|s| full(s)).unwrap()["args"]["activity"];
    assert_eq!(status["details"], "Free for all on The Lounge".replace("The ", ""));
    assert_eq!(status["secrets"]["join"], format!("ig1:join:{room}"));
    assert_eq!(status["assets"]["large_image"], "https://instagib.win/maps/lounge.webp");
    stage.follow(link).unwrap();
    assert!(stage.game.joined, "we are there already");

    let picture = |stage: &mut Stage, name: &str| {
        let Ok(folder) = std::env::var("PICTURES") else { return };
        let frame = stage.presenter.begin().unwrap().unwrap();
        stage.draw(frame);
        let to = std::path::Path::new(&folder).join(name);
        stage.presenter.offscreen_target().unwrap().save_png(&stage.gpu, &to).unwrap();
    };
    drop(both);
    let ask = |id: &str, name: &str| {
        let user = json!({"id": id, "username": name});
        json!({"cmd": "DISPATCH", "evt": "ACTIVITY_JOIN_REQUEST", "data": {"user": user}})
    };
    peer.say(frame::FRAME, ask("80351110224678912", "nelly"));
    peer.say(frame::FRAME, ask("80351110224678913", "Somebody with a very long name"));
    let rest = |seat: &mut Seat, stage: &mut Stage| {
        for _ in 0..80 {
            seat.frame(false);
            stage.step(0.008, now_ns()).unwrap();
            std::thread::sleep(ms(4));
        }
    };
    rest(&mut seat, &mut stage);
    picture(&mut stage, "discord-asks.png");
    stage.page(Page::Pause);
    rest(&mut seat, &mut stage);
    picture(&mut stage, "discord-asks-pause.png");
    for (word, command) in [("Let in", "SEND_ACTIVITY_JOIN_INVITE"), ("Not now", "CLOSE_ACTIVITY_JOIN_REQUEST")] {
        let written = stage.ui.written();
        let r = written.iter().find(|w| w.0 == word).unwrap_or_else(|| panic!("no {word} in {written:?}")).1;
        for event in [
            Event::PointerMoved(aim_ui::geom::vec2(r.x + r.w / 2.0, r.y + r.h / 2.0)),
            Event::PointerDown(aim_ui::input::MouseButton::Left),
            Event::PointerUp(aim_ui::input::MouseButton::Left),
        ] {
            stage.event(event);
            stage.step(0.004, now_ns()).unwrap();
        }
        let answer = loop {
            let body: Value = serde_json::from_slice(&peer.frame().body).unwrap();
            if body["cmd"] != "SET_ACTIVITY" {
                break body;
            }
        };
        assert_eq!(answer["cmd"], command);
        rest(&mut seat, &mut stage);
    }
    assert_eq!(stage.menu.page, Page::Pause, "that was no press beside everything");
    assert!(!stage.ui.written().iter().any(|w| w.0 == "Let in"));
}

/// Alone in a match of our own: a page to wait on, bots to practise with that the server knows nothing
/// of, and the match itself as soon as there is somebody.
#[test]
#[ignore = "needs a server"]
fn bots_until_somebody_comes() {
    let server = std::env::var("INSTAGIB_SERVER").expect("INSTAGIB_SERVER");
    let settings = Settings { server: server.clone(), begun: 9, ..Settings::default() };
    let (mut stage, _mouse) = picture::stage(settings, (1440, 810)).expect("a graphics card");
    (stage.complete, stage.lobby) = (true, true);
    let picture = |stage: &mut Stage, name: &str| {
        let Ok(folder) = std::env::var("PICTURES") else { return };
        let frame = stage.presenter.begin().unwrap().unwrap();
        stage.draw(frame);
        let to = std::path::Path::new(&folder).join(name);
        stage.presenter.offscreen_target().unwrap().save_png(&stage.gpu, &to).unwrap();
    };
    let run = |stage: &mut Stage, seconds: f64| {
        let begin = Instant::now();
        while begin.elapsed().as_secs_f64() < seconds {
            std::thread::sleep(Duration::from_millis(4));
            stage.step(0.004, now_ns()).unwrap();
        }
    };
    let until = |stage: &mut Stage, what: &str, done: &dyn Fn(&Stage) -> bool| {
        let begin = Instant::now();
        while !done(stage) {
            assert!(begin.elapsed() < Duration::from_secs(12), "no {what}: {:?}", stage.menu.trouble);
            run(stage, 0.01);
        }
    };
    let map = "library".to_owned();
    stage.obey(Ask::Create { map, mode: Mode::Ffa, public: false, capacity: 8, bots: false }).unwrap();
    until(&mut stage, "match", &|s| s.game.joined);
    run(&mut stage, 0.5);
    assert!(stage.menu.page == Page::Pause && stage.game.waiting());
    picture(&mut stage, "waiting.png");
    stage.event(Event::Key(KeyPress { code: Code::Escape, ..KeyPress::named(NamedKey::Escape) }));
    run(&mut stage, 0.1);
    assert_eq!(stage.menu.page, Page::Pause, "there is nothing to go on with");

    stage.obey(Ask::Practise).unwrap();
    assert!(stage.menu.page == Page::Match && stage.game.bots().len() == 3);
    // Standing still, the easiest of them get us in the end.
    until(&mut stage, "start", &|s| s.game.match_ms() > 3000.0);
    picture(&mut stage, "practice.png");
    // They are poor shots, and may run away.
    for _ in 0..15 {
        let at = before(&stage, stage.game.me.pos);
        (0..3).for_each(|i| stage.game.solo.as_mut().unwrap().put(i, at));
        let begin = Instant::now();
        while stage.game.deaths == 0 && begin.elapsed() < Duration::from_secs(3) {
            run(&mut stage, 0.01);
        }
    }
    assert!(stage.game.deaths > 0, "nobody hit us");
    run(&mut stage, 4.5);
    assert!(stage.game.practising() && stage.game.line.as_ref().unwrap().status == Status::Online);
    let room = stage.game.line.as_ref().and_then(Client::room).unwrap().to_owned();

    let mut seat = Seat::new(&server, 5);
    let begin = Instant::now();
    while stage.game.practising() {
        assert!(begin.elapsed() < Duration::from_secs(12), "nobody came");
        seat.frame(false);
        seat.game.news.clear();
        if seat.game.line.as_ref().unwrap().status == Status::Online && !seat.game.joined {
            seat.game.line.as_mut().unwrap().join(&room);
            run(&mut stage, 0.3);
        }
        run(&mut stage, 0.01);
    }
    assert!(!stage.game.waiting() && stage.menu.page == Page::Match && stage.game.bots().is_empty());
    assert_eq!((stage.game.deaths, stage.game.frags), (0, 0), "of the practice nothing counts");
    picture(&mut stage, "somebody.png");
    // A taunt of ours is seen by others, and the server does not send us away for it.
    let begin = Instant::now();
    let mut began = false;
    loop {
        assert!(begin.elapsed() < Duration::from_secs(12), "nobody saw it ({began})");
        run(&mut stage, 0.01);
        began |= stage.game.countdown() <= 0.0 && stage.taunt();
        seat.frame(false);
        if seat.taunts > 0 {
            break;
        }
    }
    assert!(stage.game.taunting() && stage.game.joined);
    // And gone again.
    seat.game.line.as_mut().unwrap().leave();
    until(&mut stage, "end", &|s| s.game.waiting());
    run(&mut stage, 0.05);
    assert_eq!(stage.menu.page, Page::Pause);
}

/// Three metres in front of somebody, looking at them.
fn before(stage: &Stage, feet: Vec3) -> Stand {
    let ahead = ig_sim::view_dir(stage.game.me.yaw, 0.0);
    let at = std::array::from_fn(|i| feet[i] + ahead[i] * 3.0);
    Stand { feet: at, yaw: stage.game.me.yaw + std::f64::consts::PI, pitch: 0.0 }
}
