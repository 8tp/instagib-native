use super::*;
use crate::App;
use crate::channel::Written;
use crate::home::PROGRAM;
use crate::testing::{Folder, Prank, Server, Signer, app, install, noise, written};

struct Player {
    server: Server,
    signer: Signer,
    folder: Folder,
}

fn player(name: &str) -> Player {
    Player { server: Server::start(), signer: Signer::new(1), folder: Folder::new(name) }
}

impl Player {
    fn put(&self, written: &Written, package: &[u8]) {
        self.server.put(&self.signer, written, package);
    }

    fn start(&self, version: &str, automatic: bool) -> Updater {
        self.at_pace(version, automatic, PACE)
    }

    fn at_pace(&self, version: &str, automatic: bool, pace: Pace) -> Updater {
        let app = App { trust: self.signer.trust(&self.server.origin), ..app(&self.folder.0, version) };
        let program = self.folder.0.join("Instagib").join(PROGRAM);
        let program = if program.exists() { program } else { install(&self.folder.0, "Instagib", b"x") };
        let home = Home::of(&program, &app.updates());
        let caller = Caller { app, program, args: Vec::new() };
        let setup = Setup { caller, home, trial: Trial::default(), automatic };
        Updater::at_pace(setup, pace).unwrap()
    }

    /// Requests since the last call.
    fn asked(&self) -> usize {
        std::mem::take(&mut self.server.shelf().asked).len()
    }
}

#[track_caller]
fn until(updater: &Updater, what: impl Fn(&Stage) -> bool) -> Stage {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        let stage = updater.stage();
        if what(&stage) {
            return stage;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("it stays {:?}", updater.stage());
}

fn is_ready(version: &str) -> impl Fn(&Stage) -> bool {
    let wanted: Version = version.parse().unwrap();
    move |stage| matches!(stage, Stage::Ready { version, .. } if *version == wanted)
}

fn stop(updater: Updater) {
    let Updater { shared, .. } = &updater;
    let shared = shared.clone();
    drop(updater);
    // The thread's half goes with it.
    let end = Instant::now() + Duration::from_secs(5);
    while Arc::strong_count(&shared) > 1 {
        assert!(Instant::now() < end, "the thread does not end");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn it_finds_and_fetches_only_in_the_menus() {
    let p = player("menus");
    let package = noise(100_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let updater = p.start("0.0.1", true);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!((p.asked(), updater.stage()), (0, Stage::Unknown), "the first picture is not there yet");
    updater.set_quiet(true);
    let Stage::Ready { notes, .. } = until(&updater, is_ready("0.0.2")) else { unreachable!() };
    assert_eq!(notes.en, ["Faster"]);
    assert_eq!(p.asked(), 2);
    stop(updater);

    // At the next start it is there before anybody has answered.
    p.server.shelf().files.clear();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    stop(updater);
    // And no more once it is the version that runs.
    let updater = p.start("0.0.2", true);
    updater.set_quiet(true);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(updater.stage(), Stage::Unknown);
    stop(updater);
}

#[test]
fn a_run_stops_it_and_the_menus_go_on() {
    let p = player("run");
    let package = noise(1_000_000);
    p.put(&written(1, "0.0.2", &package), &package);
    p.server.prank(Prank::Slow(Duration::from_millis(1)));
    let updater = p.start("0.0.1", true);
    for _ in 0..3 {
        updater.set_quiet(true);
        until(&updater, |s| matches!(s, Stage::Loading { percent, .. } if *percent > 1));
        let before = p.server.shelf().sent;
        updater.set_quiet(false);
        let sent = p.server.sent();
        assert!(sent - before < 300_000, "{}", sent - before);
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(p.server.shelf().sent, sent, "not a byte during a run");
    }
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    let sent = p.server.shelf().sent;
    assert!(sent < package.len() + 3 * 300_000, "it began again each time: {sent}");
    stop(updater);
}

#[test]
fn it_waits_to_be_asked_when_it_is_told_to() {
    let p = player("asked");
    let package = noise(10_000);
    p.put(&Written { share: 0, ..written(1, "0.0.2", &package) }, &package);
    let updater = p.start("0.0.1", false);
    updater.set_quiet(true);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(p.asked(), 0);
    updater.set_automatic(true);
    until(&updater, |s| *s == Stage::Current);
    assert_eq!(p.asked(), 1, "others are first");
    // Asked in a run, it answers in the menus.
    updater.set_quiet(false);
    updater.look_now();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(p.asked(), 0);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

#[test]
fn switched_off_it_stops_unless_it_was_asked() {
    let p = player("off");
    let package = noise(1_000_000);
    p.put(&written(1, "0.0.2", &package), &package);
    p.server.prank(Prank::Slow(Duration::from_millis(1)));
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    let loads = |s: &Stage| matches!(s, Stage::Loading { percent, .. } if *percent > 1);
    until(&updater, loads);
    updater.set_automatic(false);
    until(&updater, |s| *s == Stage::Unknown);
    let sent = p.server.sent();
    assert!(sent < package.len() / 2, "{sent}");
    updater.look_now();
    until(&updater, loads);
    updater.set_automatic(false);
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

#[test]
fn a_pause_takes_back_what_is_here_already() {
    let p = player("pause");
    let package = noise(10_000);
    let good = written(1, "0.0.2", &package);
    p.put(&good, &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    p.put(&Written { serial: 2, paused: true, ..good.clone() }, &package);
    updater.look_now();
    until(&updater, |s| *s == Stage::Current);
    stop(updater);
    // The old channel again, in which nothing is paused.
    p.put(&good, &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, |s| *s == Stage::Failed);
    // It goes on, and nothing has to be fetched twice.
    p.put(&Written { serial: 3, ..good }, &package);
    p.asked();
    updater.look_now();
    until(&updater, is_ready("0.0.2"));
    assert_eq!(p.asked(), 1);
    stop(updater);
}

#[test]
fn no_answer_is_no_noise() {
    let p = player("noise");
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    while p.server.shelf().asked.is_empty() {
        std::thread::sleep(Duration::from_millis(2));
    }
    let end = Instant::now() + Duration::from_millis(300);
    while Instant::now() < end {
        assert_eq!(updater.stage(), Stage::Unknown);
    }
    assert_eq!(p.asked(), 1, "and it does not ask over and over");
    updater.look_now();
    until(&updater, |s| *s == Stage::Failed);
    // A page of a hotel, and a channel of somebody else.
    let package = noise(10_000);
    for bad in [b"<html>".to_vec(), Signer::new(2).seal(&written(1, "0.0.2", &package))] {
        p.server.shelf().files.insert("/test/channel.json".into(), bad);
        let before = updater.changes();
        updater.look_now();
        until(&updater, |s| *s == Stage::Failed && updater.changes() == before + 2);
    }
    stop(updater);
}

#[test]
fn a_package_that_is_wrong_is_not_fetched_over_and_over() {
    let p = player("wrong");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    p.server.prank(Prank::Spoilt);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    while p.server.shelf().sent < package.len() {
        std::thread::sleep(Duration::from_millis(2));
    }
    until(&updater, |s| *s == Stage::Unknown);
    // The player may still try.
    p.server.prank(Prank::None);
    updater.look_now();
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

/// Nobody asks for it: the app looks again by itself, and has the package.
#[test]
fn a_short_fault_at_the_server_is_got_over() {
    for status in [503, 429, 404] {
        let p = player(&format!("fault-{status}"));
        let package = noise(10_000);
        p.put(&written(1, "0.0.2", &package), &package);
        p.server.prank(Prank::Down(status, 2));
        let soon = Pace { again: Duration::from_millis(30), ..PACE };
        let updater = p.at_pace("0.0.1", true, soon);
        updater.set_quiet(true);
        until(&updater, is_ready("0.0.2"));
        assert_eq!(p.asked(), 6, "three looks, {status}");
        stop(updater);
    }
    // The wrong file is not got over: it is fetched once, however often it looks.
    let p = player("fault-spoilt");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    p.server.prank(Prank::Spoilt);
    let updater = p.at_pace("0.0.1", true, Pace { again: Duration::from_millis(10), ..PACE });
    updater.set_quiet(true);
    while p.server.shelf().asked.len() < 8 {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(p.server.shelf().sent, package.len());
    stop(updater);
}

#[test]
fn one_copy_of_the_app_sees_to_it() {
    let p = player("copies");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let first = p.start("0.0.1", true);
    first.set_quiet(true);
    until(&first, is_ready("0.0.2"));
    p.asked();
    let second = p.start("0.0.1", true);
    second.set_quiet(true);
    second.look_now();
    until(&second, |s| *s == Stage::Failed);
    assert_eq!(p.asked(), 0);
    // It takes over as soon as the first one has gone.
    let third = p.at_pace("0.0.1", true, Pace { busy: Duration::from_millis(20), ..PACE });
    third.set_quiet(true);
    stop(second);
    stop(first);
    until(&third, is_ready("0.0.2"));
    stop(third);
}

#[test]
fn an_old_app_started_in_the_moment_of_the_change_leaves_the_new_one_its_way_back() {
    let p = player("passed");
    let package = noise(10_000);
    p.put(&written(1, "0.0.3", &package), &package);
    let home = Home::of(&install(&p.folder.0, "Instagib", b"x"), &p.folder.0.join("updates")).unwrap();
    let (me, new) = (app(&p.folder.0, "0.0.1").build(), app(&p.folder.0, "0.0.2").build());
    let before = swap::old(home.staging()).join(PROGRAM);
    std::fs::create_dir_all(before.parent().unwrap()).unwrap();
    disk::private_folder(home.staging()).unwrap();
    std::fs::write(&before, "the one before").unwrap();
    let (files, more) = (Vec::new(), serde_json::Map::new());
    let (state, helper, added) = (State::Trial, before.clone(), files.clone());
    let journal = Journal {
        from: me,
        to: new,
        state,
        starts: 0,
        shown: false,
        helper,
        files,
        added,
        stuck: false,
        undos: 0,
        more,
    };
    journal.write(home.staging()).unwrap();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, |s| *s == Stage::Failed);
    assert_eq!((p.asked(), Journal::read(home.staging())), (0, Some(journal)));
    assert!(!Memory::open(&p.folder.0.join("updates")).gave_up("0.0.2".parse().unwrap()));
    stop(updater);
    // The player has unpacked the old one over it.
    std::fs::write(&before, "x").unwrap();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.3"));
    assert!(Journal::is_over(home.staging()));
    stop(updater);
}

/// The thread that draws calls these in every frame.
#[test]
fn a_frame_of_a_run_waits_for_nothing() {
    let p = player("frame");
    let updater = p.start("0.0.1", true);
    let held = lock(&updater.shared.orders);
    let began = Instant::now();
    (0..1000).for_each(|_| {
        updater.turn(true);
        updater.set_quiet(false);
    });
    assert!(began.elapsed() < Duration::from_millis(5));
    drop(held);
    stop(updater);
}

/// Looks every 50 ms for so many seconds. What the app does in between is up to `each`.
fn proof(seconds: u32, mut each: impl FnMut(u32, &mut Sight) -> bool) -> (Option<bool>, f64) {
    let (mut proof, mut sight) = (Proof::default(), Sight::default());
    for i in 0..seconds * 20 {
        let in_menus = each(i, &mut sight);
        if let Some(word) = proof.look(sight, in_menus, NAP) {
            return (Some(word), f64::from(i + 1) / 20.0);
        }
    }
    (None, f64::from(seconds))
}

fn draws(sight: &mut Sight, seen: bool) {
    sight.seen = seen;
    sight.turns += 5;
    sight.frames += if seen { 5 } else { 0 };
}

#[test]
fn a_version_that_draws_in_the_menus_runs() {
    let all = |_, sight: &mut Sight| {
        draws(sight, true);
        true
    };
    assert_eq!(proof(60, all), (Some(true), 2.0));
    // A run says nothing of the menus, and nothing against it.
    let run = |_, sight: &mut Sight| {
        draws(sight, true);
        false
    };
    assert_eq!(proof(300, run), (None, 300.0));
}

/// Minimised, behind another window or on a locked screen, for as long as the player likes.
#[test]
fn a_window_that_nobody_can_see_is_no_hang() {
    let up = UP.as_secs() as u32;
    let later = |i, sight: &mut Sight| {
        draws(sight, i >= 10 * up * 20);
        true
    };
    assert_eq!(proof(11 * up, later), (Some(true), f64::from(10 * up) + 2.0));
}

#[test]
fn one_that_stands_still_is_a_hang() {
    let up = UP.as_secs_f64();
    // In sight after a second, and the same picture ever since; or out of sight, and it does nothing.
    for seen in [true, false] {
        let stops = |i, sight: &mut Sight| {
            if i < 20 {
                draws(sight, seen);
            }
            true
        };
        assert_eq!(proof(60, stops), (Some(false), 1.0 + up), "seen: {seen}");
    }
    // One that goes round and has no picture to show for it.
    let black = |_, sight: &mut Sight| {
        (sight.turns, sight.seen) = (sight.turns + 5, true);
        true
    };
    assert_eq!(proof(60, black).0, Some(false));
    // Before the first turn there is somebody else who looks on, or nobody.
    assert_eq!(proof(60, |_, _| true).0, None);
}
