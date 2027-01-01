use super::*;
use crate::App;
use crate::channel::Written;
use crate::home::{BUNDLE, PROGRAM};
use crate::journal::{Journal, State};
use crate::known::Seal;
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
        let program = self.folder.0.join(if BUNDLE { "Instagib.app" } else { "Instagib" }).join(PROGRAM);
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
    until(&updater, |s| *s == Stage::Current);
    assert_eq!(p.asked(), 1, "others are first");
    updater.set_automatic(true);
    until_asked(&p);
    // Asked in a run, it answers in the menus.
    updater.set_quiet(false);
    updater.look_now();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(p.asked(), 0);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

#[track_caller]
fn until_asked(p: &Player) {
    let end = Instant::now() + Duration::from_secs(20);
    while p.asked() == 0 {
        assert!(Instant::now() < end, "nobody asked");
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn switched_off_it_says_what_is_out_and_fetches_nothing() {
    let p = player("tells");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let found = |s: &Stage| matches!(s, Stage::Found { version: Version(0, 0, 2), .. });
    let updater = p.start("0.0.1", false);
    updater.set_quiet(true);
    until(&updater, found);
    assert!(p.asked() == 1 && p.server.sent() < package.len());
    // What one asks for stays, also when the next look comes by itself.
    updater.look_now();
    until(&updater, is_ready("0.0.2"));
    stop(updater);
    let updater = p.start("0.0.1", false);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    until_asked(&p);
    std::thread::sleep(Duration::from_millis(50));
    assert!(is_ready("0.0.2")(&updater.stage()));
    stop(updater);
}

/// The server has newer rules than this version, and says so in another way than by its channel.
#[test]
fn a_look_that_nobody_asked_for_fetches_nothing_that_would_not_come_by_itself() {
    let p = player("refresh");
    let package = noise(10_000);
    let others_first = Written { share: 0, ..written(1, "0.0.2", &package) };
    p.put(&others_first, &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, |s| *s == Stage::Current);
    p.asked();
    updater.refresh();
    until_asked(&p);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(updater.stage(), Stage::Current, "others are first");
    updater.set_automatic(false);
    p.put(&Written { serial: 2, share: 100, ..others_first }, &package);
    updater.refresh();
    until(&updater, |s| matches!(s, Stage::Found { .. }));
    assert!(p.server.sent() < package.len());
    stop(updater);
}

/// Others are first, and the player has asked for it all the same. Nobody has to ask again each hour.
#[test]
fn what_the_player_has_fetched_stays_until_there_is_other_news() {
    let p = player("stays");
    let package = noise(10_000);
    let few = |serial| Written { share: 0, ..written(serial, "0.0.2", &package) };
    p.put(&few(1), &package);
    let often = Pace { every: Duration::from_millis(20), ..PACE };
    let updater = p.at_pace("0.0.1", true, often);
    updater.set_quiet(true);
    until(&updater, |s| *s == Stage::Current);
    updater.look_now();
    until(&updater, is_ready("0.0.2"));
    let looks = |n| {
        p.asked();
        while p.server.shelf().asked.len() < n {
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    looks(3);
    assert!(is_ready("0.0.2")(&updater.stage()), "{:?}", updater.stage());
    p.put(&few(2), &package);
    looks(3);
    assert!(is_ready("0.0.2")(&updater.stage()), "{:?}", updater.stage());
    p.put(&Written { paused: true, ..few(3) }, &package);
    until(&updater, |s| *s == Stage::Current);
    stop(updater);
}

/// It came by itself, and nobody has asked for it. Then fewer are to get it.
#[test]
fn what_came_by_itself_goes_when_it_is_for_fewer_players() {
    let p = player("fewer");
    let package = noise(10_000);
    let to = |serial, share| Written { share, ..written(serial, "0.0.2", &package) };
    p.put(&to(1, 100), &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    p.put(&to(2, 0), &package);
    updater.refresh();
    until(&updater, |s| *s == Stage::Current);
    stop(updater);
    // Whoever has pressed the button that starts it has asked.
    p.put(&to(3, 100), &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    updater.restart(Version(0, 0, 2));
    until(&updater, |s| matches!(s, Stage::Restarting { .. }));
    while lock(&updater.shared.at_hand).is_none() {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!updater.leaves(false));
    p.asked();
    p.put(&to(4, 0), &package);
    updater.refresh();
    until_asked(&p);
    std::thread::sleep(Duration::from_millis(50));
    assert!(is_ready("0.0.2")(&updater.stage()), "{:?}", updater.stage());
    stop(updater);
}

/// It is too old for the server, and the newer one is held back at this moment.
#[test]
fn whoever_has_to_wait_for_a_version_is_not_told_that_all_is_well() {
    let p = player("held");
    let package = noise(10_000);
    let needed = Written { least: "0.0.2".into(), paused: true, ..written(1, "0.0.2", &package) };
    p.put(&needed, &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, |s| *s == Stage::Held { version: Version(0, 0, 2) });
    assert!(updater.facts().is_behind);
    p.put(&Written { serial: 2, paused: false, ..needed }, &package);
    updater.refresh();
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

#[test]
fn switched_on_it_fetches_what_it_has_found() {
    let p = player("switched-on");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let updater = p.start("0.0.1", false);
    updater.set_quiet(true);
    until(&updater, |s| matches!(s, Stage::Found { .. }));
    updater.set_automatic(true);
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

#[test]
fn whoever_is_too_old_for_the_server_gets_it_before_the_others() {
    let p = player("behind");
    let package = noise(10_000);
    let few = |serial, least: &str| Written { share: 0, least: least.into(), ..written(serial, "0.0.3", &package) };
    p.put(&few(1, "0.0.1"), &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, |s| *s == Stage::Current);
    assert!(!updater.facts().is_behind, "the first that fits");
    p.put(&few(2, "0.0.2"), &package);
    updater.look_now();
    until(&updater, is_ready("0.0.3"));
    assert!(updater.facts().is_behind);
    stop(updater);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, |_| updater.facts().is_behind);
    until(&updater, is_ready("0.0.3"));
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
    until(&updater, |s| matches!(s, Stage::Found { .. }));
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
    let files = vec!["new.txt".to_string()];
    let journal = Journal {
        from: me,
        to: new,
        seal: Seal::of(&swap::old(home.staging())).unwrap(),
        state: State::Swapping,
        starts: 0,
        shown: false,
        added: files.clone(),
        files,
        undos: 0,
        more: serde_json::Map::new(),
    };
    std::fs::write(home.root().join("new.txt"), "x").unwrap();
    let is_untouched = |journal: &Journal| {
        let updater = p.start("0.0.1", true);
        updater.set_quiet(true);
        updater.look_now();
        until(&updater, |s| *s == Stage::Failed);
        assert_eq!((p.asked(), Journal::find(home.staging()).unwrap().as_ref()), (0, Some(journal)));
        assert!(before.exists() && home.root().join("new.txt").exists());
        assert!(!Memory::open(&p.folder.0.join("updates")).unwrap().gave_up("0.0.2".parse().unwrap()));
        stop(updater);
    };
    // However far the one that changes them came, and whatever it still managed to write down.
    journal.write(home.staging()).unwrap();
    for state in [State::Failed, State::Swapping] {
        let journal = Journal { state, ..journal.clone() };
        assert!(journal.note(home.staging()));
        is_untouched(&journal);
    }
    // Which program lies there cannot be told at this moment.
    let (program, aside) = (home.program(), home.root().join("aside"));
    std::fs::rename(&program, &aside).unwrap();
    std::fs::create_dir(&program).unwrap();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, |s| *s == Stage::NotKept);
    stop(updater);
    assert_eq!(Journal::find(home.staging()).unwrap().as_ref(), Some(&journal));
    std::fs::remove_dir(&program).unwrap();
    std::fs::rename(&aside, &program).unwrap();
    // Nobody believes the journal any more. What lies there doesn't say that it is this version, so it may be the
    // new one.
    let file = home.staging().join("journal.json");
    std::fs::write(&file, "{").unwrap();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, |s| *s == Stage::Failed);
    stop(updater);
    assert!(before.exists() && std::fs::read(&file).unwrap() == b"{");
    // The player has unpacked the old one over it, after the new one was started.
    std::fs::write(&program, "the one before").unwrap();
    Journal::end(home.staging()).unwrap();
    journal.write(home.staging()).unwrap();
    assert!(Journal { starts: 1, ..journal }.note(home.staging()));
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.3"));
    assert!(!home.staging().exists() && BUNDLE || !home.root().join("new.txt").exists());
    stop(updater);
    assert!(Memory::open(&p.folder.0.join("updates")).unwrap().gave_up("0.0.2".parse().unwrap()));
}

/// Both files say nothing any more. An old channel would pass for the first one, and a stolen key for a good
/// one, so nobody goes on from there but a player who asks.
#[test]
fn what_is_damaged_waits_for_the_player() {
    let p = player("damaged");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let updates = p.folder.0.join("updates");
    std::fs::create_dir_all(&updates).unwrap();
    std::fs::write(updates.join("state.json"), "{}").unwrap();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, |s| *s == Stage::Damaged);
    updater.refresh();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!((p.asked(), updater.stage()), (0, Stage::Damaged));
    updater.begin_again();
    until(&updater, is_ready("0.0.2"));
    assert_eq!(std::fs::read_to_string(updates.join("state.damaged.json")).unwrap(), "{}");
    stop(updater);
}

/// The button has the same place whatever it is for. One that said that it looks forgets nothing, also when the
/// damage is known by the time it is pressed.
#[test]
fn nobody_begins_again_by_a_press_that_was_meant_otherwise() {
    let p = player("damaged-later");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let updates = p.folder.0.join("updates");
    std::fs::create_dir_all(&updates).unwrap();
    std::fs::write(updates.join("state.json"), "{}").unwrap();
    let other = File::create(updates.join("lock")).unwrap();
    other.try_lock().unwrap();
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, |s| *s == Stage::Failed);
    drop(other);
    // On Linux a program that a test beside this one starts has the lock too, until it has begun.
    until(&updater, |s| {
        updater.look_now();
        *s == Stage::Damaged
    });
    for _ in 0..3 {
        updater.look_now();
        until(&updater, |s| *s == Stage::Damaged);
        std::thread::sleep(Duration::from_millis(50));
        assert!(p.asked() == 0 && !updates.join("state.damaged.json").exists());
    }
    updater.begin_again();
    until(&updater, is_ready("0.0.2"));
    assert!(updates.join("state.damaged.json").exists());
    stop(updater);
}

/// What is known from before cannot be read: an old channel would count as the first there ever was.
#[test]
fn a_disk_that_cannot_be_read_is_no_first_start() {
    let p = player("unread");
    let package = noise(10_000);
    let old = written(1, "0.0.2", &package);
    p.put(&Written { serial: 2, paused: true, ..old.clone() }, &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, |s| *s == Stage::Current);
    stop(updater);
    p.put(&old, &package);
    // An error that is none of "there is no such file".
    let (state, aside) = (p.folder.0.join("updates/state.json"), p.folder.0.join("aside"));
    std::fs::rename(&state, &aside).unwrap();
    std::fs::create_dir(&state).unwrap();
    let updater = p.at_pace("0.0.1", true, Pace { again: Duration::from_millis(20), ..PACE });
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, |s| *s == Stage::NotKept);
    std::fs::remove_dir(&state).unwrap();
    std::fs::rename(&aside, &state).unwrap();
    updater.look_now();
    until(&updater, |s| *s == Stage::Failed);
    assert!(p.server.shelf().asked.iter().all(|(path, _)| !path.ends_with(".zip")));
    stop(updater);
}

/// What came last could not be written down, so it is not taken, and the player hears of it.
#[test]
fn what_a_full_disk_does_not_keep_is_not_taken() {
    let p = player("unkept");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let updater = p.start("0.0.1", false);
    updater.set_quiet(true);
    updater.look_now();
    until(&updater, is_ready("0.0.2"));
    let half = p.folder.0.join("updates/state.half");
    std::fs::create_dir(&half).unwrap();
    // Nobody knows any more whether what lies here still is the one, so nobody is offered it.
    p.put(&Written { paused: true, ..written(2, "0.0.2", &package) }, &package);
    updater.refresh();
    until(&updater, |s| *s == Stage::NotKept);
    updater.restart(Version(0, 0, 2));
    updater.look_now();
    std::thread::sleep(Duration::from_millis(100));
    until(&updater, |s| *s == Stage::NotKept);
    assert!(lock(&updater.shared.at_hand).is_none());
    // An answer that nobody believes says nothing about that.
    p.put(&written(0, "0.0.2", &package), &package);
    updater.look_now();
    std::thread::sleep(Duration::from_millis(100));
    until(&updater, |s| *s == Stage::Failed);
    updater.restart(Version(0, 0, 2));
    std::thread::sleep(Duration::from_millis(100));
    assert!(updater.stage() == Stage::Failed && lock(&updater.shared.at_hand).is_none());
    std::fs::remove_dir(&half).unwrap();
    p.put(&Written { paused: true, ..written(2, "0.0.2", &package) }, &package);
    updater.look_now();
    until(&updater, |s| *s == Stage::Current);
    p.put(&written(3, "0.0.2", &package), &package);
    updater.look_now();
    until(&updater, is_ready("0.0.2"));
    stop(updater);
}

/// The server is asked while the player presses the button that starts the version it shows.
#[test]
fn a_press_is_for_the_version_that_was_shown() {
    let p = player("pressed");
    let (package, next) = (noise(10_000), noise(20_000));
    p.put(&written(1, "0.0.2", &package), &package);
    let press_meanwhile = |serial: u64, written: &Written, package: &[u8]| {
        let updater = p.start("0.0.1", true);
        updater.set_quiet(true);
        until(&updater, is_ready("0.0.2"));
        until_asked(&p);
        std::thread::sleep(Duration::from_millis(50));
        p.server.prank(Prank::Late(Duration::from_millis(200)));
        p.put(&Written { serial, ..written.clone() }, package);
        updater.refresh();
        until_asked(&p);
        updater.restart(Version(0, 0, 2));
        updater
    };
    // Fewer players are to get it by now, and this one has asked.
    let updater = press_meanwhile(2, &Written { share: 0, ..written(2, "0.0.2", &package) }, &package);
    until(&updater, |s| matches!(s, Stage::Restarting { version: Version(0, 0, 2) }));
    stop(updater);
    // Another one is out by now, and nobody has asked for that.
    let updater = press_meanwhile(3, &written(3, "0.0.3", &next), &next);
    until(&updater, is_ready("0.0.3"));
    std::thread::sleep(Duration::from_millis(50));
    assert!(is_ready("0.0.3")(&updater.stage()) && lock(&updater.shared.at_hand).is_none());
    let memory = Memory::open(&p.folder.0.join("updates"));
    assert!(!memory.unwrap().is_wanted(), "nor does it come before the others for that");
    stop(updater);
}

/// The button was pressed in the menus. What the player has begun since then goes on.
#[test]
fn a_match_that_has_begun_is_not_left() {
    let p = player("match");
    let package = noise(10_000);
    p.put(&written(1, "0.0.2", &package), &package);
    let updater = p.start("0.0.1", true);
    updater.set_quiet(true);
    until(&updater, is_ready("0.0.2"));
    updater.restart(Version(0, 0, 2));
    until(&updater, |s| matches!(s, Stage::Restarting { .. }));
    while lock(&updater.shared.at_hand).is_none() {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!updater.shared.is_leaving(), "nobody has started anything yet");
    assert!(!updater.leaves(false));
    assert!(is_ready("0.0.2")(&updater.stage()), "{:?}", updater.stage());
    assert!(!updater.leaves(true), "it has to be pressed again");
    // Pressed in a match, it does nothing, then or later.
    updater.set_quiet(false);
    updater.restart(Version(0, 0, 2));
    std::thread::sleep(Duration::from_millis(50));
    updater.set_quiet(true);
    std::thread::sleep(Duration::from_millis(50));
    assert!(!updater.leaves(true) && is_ready("0.0.2")(&updater.stage()));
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
        updater.set_in_sight(true);
        updater.set_quiet(false);
        assert!(!updater.leaves(false));
    });
    assert!(began.elapsed() < Duration::from_millis(5));
    drop(held);
    stop(updater);
}
