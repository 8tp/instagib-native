//! The version before, wherever it waits, and what may have become of it until it is wanted.

mod player;

use std::path::{Path, PathBuf};

use aim_update::testing::{PROGRAM, install};
use player::{Player, each, patiently, program, start};

/// 0.0.3 is in since the app was closed, and nobody has started it yet.
fn with(name: &str, mood: &str) -> Player {
    let p = Player::new(name);
    p.put(1, "0.0.3", mood);
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    assert_eq!(p.whole().as_deref(), Some("0.0.3"), "{}", p.story());
    p
}

/// Where the version before lies while the new one is in its place: a copy beside it, on Windows the one in the
/// player's folder too, and on a Mac the app that went out for the new one.
fn all_places(p: &Player) -> Vec<PathBuf> {
    let copy = p.staging().join("old").join(PROGRAM);
    let other = match () {
        () if cfg!(windows) => Some(p.own().join(PROGRAM)),
        () if cfg!(target_os = "macos") => Some(p.staging().join("new").join(PROGRAM)),
        () => None,
    };
    [copy].into_iter().chain(other).collect()
}

const FAILS: [&str; 2] = ["0.0.3 fails", "0.0.3 failed"];
const STUCK: [&str; 3] = ["0.0.3 has no way back", "0.0.3 fails", "0.0.3 failed"];
const GOES_BACK: [&str; 3] = ["0.0.3 steps back", "0.0.2 good", "0.0.2 closes"];
const BACK_AT_ONCE: [&str; 4] = ["0.0.3 fails", "0.0.3 failed", "0.0.2 good", "0.0.2 closes"];

/// There is an app all the same, which knows that the version before can't come back. And once it can, it does.
#[test]
fn a_way_back_that_fails_leaves_an_app_that_opens() {
    // What waits there is of another version.
    let p = with("no-way", "fails");
    let before = std::fs::read(&all_places(&p)[0]).unwrap();
    let put = |bytes: &[u8]| all_places(&p).iter().for_each(|place| patiently(|| std::fs::write(place, bytes)));
    put(&program("0.0.1", "good"));
    p.play(&[]);
    assert_eq!(p.starts(), FAILS);
    for _ in 0..4 {
        p.play(&[]);
        assert_eq!(p.starts(), STUCK);
    }
    assert!(p.log().ends_with("done\n"), "nobody has called it: {}", p.story());
    put(&before);
    p.play(&[]);
    assert_eq!(p.starts(), GOES_BACK, "{}", p.story());
    p.is_clean("0.0.2");

    // Something else is in the way that goes.
    let p = with("no-way-now", "fails");
    let lock = std::fs::File::create(p.data().join("updates/lock")).unwrap();
    lock.lock().unwrap();
    p.play(&[]);
    assert_eq!(p.starts(), FAILS.into_iter().chain(STUCK).collect::<Vec<_>>());
    drop(lock);
    p.play(&[]);
    assert_eq!(p.starts(), GOES_BACK, "{}", p.story());
    p.is_clean("0.0.2");
}

/// Ended by a virus scanner each time: it starts, and that is all it does. No new file can be made beside the
/// journal either, or nothing can be counted at all, and then it isn't even started.
#[test]
fn a_way_back_that_dies_each_time_leaves_an_app_that_opens() {
    each(&["", "journal.half", "count"], |&taken| {
        let p = with(&format!("way-dies-{taken}"), "fails");
        let in_the_way = p.staging().join(taken);
        if taken == "count" {
            patiently(|| std::fs::remove_file(&in_the_way));
        }
        if !taken.is_empty() {
            std::fs::create_dir(&in_the_way).unwrap();
        }
        let play = || {
            p.play_until("undoing");
            p.starts()
        };
        assert_eq!(play(), FAILS, "{taken}");
        if taken == "count" {
            (0..5).for_each(|_| assert_eq!(play(), FAILS));
            std::fs::remove_dir(&in_the_way).unwrap();
            p.play(&[]);
            assert_eq!(p.starts(), BACK_AT_ONCE, "{}", p.story());
            return p.is_clean("0.0.2");
        }
        (0..2).for_each(|_| assert_eq!(play(), ["0.0.3 steps back"], "{taken}"));
        (0..3).for_each(|_| assert_eq!(play(), STUCK, "{taken}"));
    });
}

/// It lies there no more: the version that is there starts.
#[test]
fn a_way_back_that_is_gone_leaves_an_app_that_opens() {
    let p = Player::new("way-gone");
    p.put(1, "0.0.3", "ended");
    (0..3).for_each(|_| p.play(&[]));
    p.starts();
    for place in all_places(&p) {
        patiently(|| std::fs::remove_file(&place));
    }
    for _ in 0..5 {
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.3 has no way back", "0.0.3 ended"]);
    }
}

/// Where it lies twice, one is enough. In the place of the other there is nothing, or what was left of somebody
/// else's way back, or the very version that does not run.
#[test]
fn a_version_before_that_lies_there_twice_comes_back_by_either() {
    let places = if cfg!(any(windows, target_os = "macos")) { 2 } else { 0 };
    let all = (0..places).flat_map(|n| ["gone", "0.0.1", "0.0.3"].map(|what| (n, what)));
    each(&all.collect::<Vec<_>>(), |&(n, what)| {
        let p = with(&format!("twice-{n}-{what}"), "fails");
        let place = all_places(&p).remove(n);
        match what {
            // On a Mac all of that app.
            "gone" if cfg!(target_os = "macos") => std::fs::remove_dir_all(place.ancestors().nth(3).unwrap()).unwrap(),
            "gone" => patiently(|| std::fs::remove_file(&place)),
            version => patiently(|| std::fs::write(&place, program(version, "fails"))),
        }
        p.play(&[]);
        assert_eq!(p.starts(), BACK_AT_ONCE, "{n}, {what}: {}", p.story());
        p.is_clean("0.0.2");
    });
}

/// A virus scanner holds the program that knows the way back for more starts than the way back is tried. None
/// of them was a try.
#[cfg(unix)]
#[test]
fn a_way_back_that_was_never_started_is_not_used_up() {
    use std::os::unix::fs::PermissionsExt;
    let p = with("way-held", "fails");
    let rights = |mode| {
        let set = |place| std::fs::set_permissions(place, std::fs::Permissions::from_mode(mode)).unwrap();
        all_places(&p).iter().for_each(set);
    };
    rights(0o600);
    (0..5).for_each(|_| p.play(&[]));
    assert!(p.starts().iter().all(|start| start.starts_with("0.0.3")) && p.log().ends_with("done\n"), "{}", p.story());
    rights(0o755);
    p.play(&[]);
    assert_eq!(p.starts(), GOES_BACK, "{}", p.story());
    p.is_clean("0.0.2");
}

/// Somebody else is at work on the app for more starts than the way back is tried. None of them was a try either.
#[test]
fn a_way_back_that_was_held_up_is_not_used_up() {
    let p = with("way-busy", "ended");
    (0..2).for_each(|_| p.play(&[]));
    assert_eq!(p.starts(), ["0.0.3 ended"; 2]);
    let lock = std::fs::File::create(p.staging().join("lock")).unwrap();
    lock.lock().unwrap();
    for _ in 0..4 {
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.3 steps back", "0.0.3 has no way back", "0.0.3 ended"], "{}", p.story());
    }
    drop(lock);
    p.play(&[]);
    assert_eq!(p.starts(), GOES_BACK, "{}", p.story());
    p.is_clean("0.0.2");
}

/// The program itself is held, for more starts than the way back is tried: on a Mac nobody may change the folder it is
/// in, on Windows somebody has it open. Each time the helper is there, and can do nothing.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn a_way_back_that_finds_the_program_held_is_not_used_up() {
    let p = with("way-stopped", "ended");
    (0..2).for_each(|_| p.play(&[]));
    assert_eq!(p.starts(), ["0.0.3 ended"; 2]);
    #[cfg(target_os = "macos")]
    let hold = |on: bool| {
        use std::os::unix::fs::PermissionsExt;
        let folder = p.home().parent().unwrap();
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(if on { 0o555 } else { 0o755 })).unwrap();
    };
    #[cfg(windows)]
    let (mut held, open) = (None, || {
        use std::os::windows::fs::OpenOptionsExt;
        // It can be read and started, and that is all.
        patiently(|| std::fs::File::options().read(true).share_mode(1).open(&p.program))
    });
    #[cfg(windows)]
    let mut hold = |on: bool| held = on.then(&open);
    hold(true);
    for _ in 0..4 {
        p.play(&[]);
        let starts = p.starts();
        assert!(starts.iter().all(|start| start.starts_with("0.0.3")), "{starts:?}");
        assert!(starts.contains(&"0.0.3 steps back".into()), "{starts:?}: {}", p.story());
    }
    hold(false);
    p.play(&[]);
    assert_eq!(p.starts(), GOES_BACK, "{}", p.story());
    p.is_clean("0.0.2");
}

/// Somebody has the journal open each time the new version is done with it.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn a_version_that_runs_stays_though_nobody_can_take_its_journal_away() {
    let p = with("kept-journal", "good");
    let journal = p.staging().join("journal.json");
    #[cfg(target_os = "macos")]
    let hold = |on: bool| {
        let flag = if on { "uchg" } else { "nouchg" };
        assert!(std::process::Command::new("/usr/bin/chflags").arg(flag).arg(&journal).status().unwrap().success());
    };
    #[cfg(windows)]
    let (mut held, open) = (None, || {
        use std::os::windows::fs::OpenOptionsExt;
        // Others may read it, and that is all.
        std::fs::File::options().read(true).share_mode(1).open(&journal).unwrap()
    });
    #[cfg(windows)]
    let mut hold = |on: bool| held = on.then(&open);
    hold(true);
    (0..4).for_each(|_| p.play(&[]));
    hold(false);
    assert_eq!(p.starts(), [["0.0.3 good", "0.0.3 closes"]; 4].concat(), "{}", p.story());
    p.play(&[]);
    p.is_clean("0.0.3");
}

/// No new file can be made beside the journal, at any start. One that dies each time goes all the same, and one
/// that the player closes quickly each time stays.
#[test]
fn starts_are_counted_where_the_journal_cannot_be_written() {
    each(&["ended", "fails", "quick"], |&mood| {
        let p = with(&format!("uncounted-{mood}"), mood);
        std::fs::create_dir(p.staging().join("journal.half")).unwrap();
        if mood == "quick" {
            (0..5).for_each(|_| p.play(&[]));
            assert_eq!(p.starts(), [["0.0.3 quick", "0.0.3 closes"]; 5].concat(), "{}", p.story());
            return;
        }
        (0..3).for_each(|_| p.play(&[]));
        assert_eq!(p.starts().last().unwrap(), "0.0.2 closes", "{}", p.story());
        p.is_clean("0.0.2");
    });
}

/// The player puts it into another folder of the same disk.
fn moves(p: &mut Player) -> PathBuf {
    let (from, name) = (p.home().to_path_buf(), p.home().file_name().unwrap().to_owned());
    std::fs::create_dir(p.folder.0.join("elsewhere")).unwrap();
    let to = p.folder.0.join("elsewhere").join(name);
    patiently(|| std::fs::rename(&from, &to));
    let before = std::mem::replace(&mut p.program, to.join(PROGRAM));
    if !cfg!(windows) {
        p.program = p.program.canonicalize().unwrap();
    }
    before
}

/// The same player opens another copy of the app, and the server has nothing for it.
fn plays_another(p: &Player, other: &Path, envs: &[(&str, &str)]) {
    let channel = std::mem::take(&mut p.server.shelf().files);
    let first = p.command(&[]);
    let mut command = std::process::Command::new(other);
    command.args(first.get_args()).envs(first.get_envs().filter_map(|(k, v)| Some((k, v?)))).envs(envs.iter().copied());
    start(command).end();
    p.server.shelf().files = channel;
}

/// Between the change and its first start the player puts the app somewhere else, and meanwhile opens another
/// copy, which clears up after apps that are there no more. That copy lies somewhere else, or where the app was.
#[test]
fn an_app_that_was_moved_keeps_its_way_back() {
    let all = ["good", "fails"]
        .into_iter()
        .flat_map(|mood| ["Instagib Arena two", "Instagib Arena"].map(|name| (mood, name)));
    each(&all.collect::<Vec<_>>(), |&(mood, name)| {
        let mut p = with(&format!("moved-{mood}-{}", name.len()), mood);
        moves(&mut p);
        let other = install(&p.folder.0, name, &program("0.0.2", "good"));
        for _ in 0..2 {
            plays_another(&p, &other, &[]);
            assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
        }
        (0..2).for_each(|_| p.play(&[]));
        p.is_clean(if mood == "good" { "0.0.3" } else { "0.0.2" });
        assert_eq!(std::fs::read(&other).unwrap(), program("0.0.2", "good"));
    });
}

/// Another copy lies where the app was, and at this moment nobody can read whom the way back is for.
#[cfg(target_os = "macos")]
#[test]
fn a_way_back_that_may_be_for_another_app_is_left_alone() {
    let mut p = with("whose", "fails");
    let (apps, aside) = (p.staging().join("apps"), p.staging().join("aside"));
    std::fs::rename(&apps, &aside).unwrap();
    std::fs::create_dir(&apps).unwrap();
    moves(&mut p);
    let other = install(&p.folder.0, "Instagib Arena", &program("0.0.2", "good"));
    (0..2).for_each(|_| plays_another(&p, &other, &[]));
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes", "0.0.2 good", "0.0.2 closes"]);
    std::fs::remove_dir(&apps).unwrap();
    std::fs::rename(&aside, &apps).unwrap();
    plays_another(&p, &other, &[]);
    p.starts();
    (0..2).for_each(|_| p.play(&[]));
    p.is_clean("0.0.2");
}

/// The same version to the last byte, unpacked somewhere by the player, has nothing to go back to. It neither
/// takes the way back of the one that was moved, nor does that one lose it.
#[test]
fn a_twin_of_an_app_that_was_moved_does_not_take_its_way_back() {
    each(&["Instagib Arena two", "Instagib Arena"], |&name| {
        let mut p = with(&format!("twin-{}", name.len()), "ended");
        (0..2).for_each(|_| p.play(&[]));
        assert_eq!(p.starts(), ["0.0.3 ended"; 2]);
        moves(&mut p);
        let twin = install(&p.folder.0, name, &program("0.0.3", "ended"));
        (0..4).for_each(|_| plays_another(&p, &twin, &[]));
        assert_eq!(p.starts(), ["0.0.3 ended"; 4], "{name}: {}", p.story());
        p.play(&[]);
        assert_eq!(p.starts(), GOES_BACK, "{name}: {}", p.story());
        p.is_clean("0.0.2");
        assert_eq!(std::fs::read(&twin).unwrap(), program("0.0.3", "ended"));
    });
}

/// Somebody is still at work on the one that was moved, so its way back can't be put aside. The copy in its place
/// runs, and says nothing of it.
#[cfg(target_os = "macos")]
#[test]
fn a_twin_that_runs_does_not_end_the_way_back_of_the_one_that_was_moved() {
    let mut p = with("twin-busy", "fails");
    let lock = std::fs::File::create(p.staging().join("lock")).unwrap();
    lock.lock().unwrap();
    let journal = p.staging().join("journal.json");
    moves(&mut p);
    let twin = install(&p.folder.0, "Instagib Arena", &program("0.0.3", "good"));
    (0..2).for_each(|_| plays_another(&p, &twin, &[]));
    assert!(journal.exists(), "{}", p.story());
    drop(lock);
    plays_another(&p, &twin, &[]);
    assert!(!journal.exists() && p.starts() == [["0.0.3 good", "0.0.3 closes"]; 3].concat());
    p.play(&[]);
    assert_eq!(p.starts(), BACK_AT_ONCE, "{}", p.story());
    p.is_clean("0.0.2");
}

/// The app lies on another disk than the player's folder, where nobody can tell one that was moved from one that
/// is not plugged in.
#[cfg(target_os = "macos")]
#[test]
fn an_app_that_was_moved_on_another_disk_keeps_its_way_back() {
    let apart = [("AIM_TRIAL_APART", "1")];
    let mut p = Player::new("moved-apart");
    p.put(1, "0.0.3", "fails");
    let play = |p: &Player| {
        let mut command = p.command(&[]);
        command.envs(apart);
        start(command).end();
    };
    play(&p);
    assert_eq!(p.whole().as_deref(), Some("0.0.3"), "{}", p.story());
    p.starts();
    moves(&mut p);
    let other = install(&p.folder.0, "Instagib Arena", &program("0.0.2", "good"));
    plays_another(&p, &other, &apart);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    (0..2).for_each(|_| play(&p));
    assert_eq!(p.starts().last().unwrap(), "0.0.2 closes", "{}", p.story());
    assert_eq!(p.whole().as_deref(), Some("0.0.2"));
}

/// The copy in the player's folder is not whole any more, and the app lies on another disk: the one beside it is.
#[cfg(target_os = "macos")]
#[test]
fn the_app_beside_the_new_one_is_known_as_the_version_before() {
    let p = Player::new("apart-other");
    p.put(1, "0.0.3", "fails");
    let play = || {
        let mut command = p.command(&[]);
        command.env("AIM_TRIAL_APART", "1");
        start(command).end();
    };
    play();
    p.starts();
    std::fs::remove_file(p.staging().join("old").join(PROGRAM)).unwrap();
    assert!(p.staging().join("new").join(PROGRAM).exists(), "the version that does not run lies there too");
    play();
    assert_eq!(p.starts(), BACK_AT_ONCE, "{}", p.story());
    p.is_clean("0.0.2");
}

/// An app with its program and without its list of contents is none for macOS, and would never be changed again. One
/// whose program may not be run does not open.
#[cfg(target_os = "macos")]
#[test]
fn what_comes_back_is_whole() {
    use std::os::unix::fs::PermissionsExt;
    let lacks = ["list", "right to run", "what is in the list"];
    let all = ["new", "old"].into_iter().flat_map(|place| lacks.map(|lacks| (place, lacks)));
    each(&all.collect::<Vec<_>>(), |&(spoilt, lacks)| {
        let p = with(&format!("half-{spoilt}-{}", lacks.len()), "fails");
        let list = "Contents/Info.plist";
        let whole = std::fs::read(p.staging().join("old").join(list)).unwrap();
        let app = p.staging().join(spoilt);
        match lacks {
            "list" => std::fs::remove_file(app.join(list)),
            "right to run" => std::fs::set_permissions(app.join(PROGRAM), std::fs::Permissions::from_mode(0o644)),
            // It is as long as it was.
            _ => std::fs::write(app.join(list), vec![0; whole.len()]),
        }
        .unwrap();
        p.play(&[]);
        assert_eq!(p.starts(), BACK_AT_ONCE, "{spoilt}: {}", p.story());
        p.is_clean("0.0.2");
        assert_eq!(std::fs::read(p.home().join(list)).unwrap(), whole);
    });
}

/// On a Mac the app that went out is the one that comes back, if it can be read. If not, its copy does, and
/// nothing is thrown away before that one lies there whole.
#[cfg(target_os = "macos")]
#[test]
fn an_app_that_cannot_be_read_now_is_not_thrown_away() {
    use std::os::unix::fs::PermissionsExt;
    let p = with("unread", "fails");
    let (itself, copy) = (p.staging().join("new").join(PROGRAM), p.staging().join("old").join(PROGRAM));
    let rights = |path: &Path, mode| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    rights(&itself, 0);
    rights(&copy, 0);
    p.play(&[]);
    assert!(p.starts().last().unwrap().starts_with("0.0.3") && itself.exists() && copy.exists(), "{}", p.story());
    rights(&copy, 0o755);
    p.play(&[]);
    assert_eq!(p.starts().last().unwrap(), "0.0.2 closes", "{}", p.story());
    p.is_clean("0.0.2");
}

/// The program that knows the way back runs from somewhere else than it waits: on Windows always, and there a
/// virus scanner may have taken the other one. It brings itself back then, and does not say that all is well
/// while the version that does not run is still there.
#[test]
fn a_version_before_that_was_taken_away_comes_back_all_the_same() {
    let p = with("taken", "fails");
    let waits = p.staging().join("old").join(PROGRAM);
    let helper = p.folder.0.join("elsewhere").join(PROGRAM.rsplit('/').next().unwrap());
    std::fs::create_dir(helper.parent().unwrap()).unwrap();
    std::fs::copy(&waits, &helper).unwrap();
    let back = || {
        let mut command = std::process::Command::new(&helper);
        command.args(["--finish-update", "undo", "quit"]).arg(p.data()).arg(&p.program).arg(p.data());
        command.env("AIM_TRIAL", format!("{} {}", p.server.origin, p.signer.public()));
        start(command).end();
    };
    patiently(|| std::fs::remove_file(&waits));
    if cfg!(target_os = "macos") {
        std::fs::remove_file(p.staging().join("new").join(PROGRAM)).unwrap();
    }
    // It cannot be put there again either, for a folder has its name.
    std::fs::create_dir(&waits).unwrap();
    back();
    assert!(p.log().lines().last() != Some("done") && p.staging().join("journal.json").exists(), "{}", p.story());
    std::fs::remove_dir(&waits).unwrap();
    back();
    p.is_clean("0.0.2");
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    assert!(p.stage().contains("GivenUp"), "{}", p.stage());
}
