//! The whole way of a new version with real programs: found, fetched, put in place, started, and
//! back again when it does not run.

mod player;

use std::time::Duration;

use aim_update::channel::Written;
use aim_update::testing::{PROGRAM, Signer, install, written};
use player::{Player, each, patiently, program, release, start};

#[test]
fn a_new_version_goes_in_when_the_app_closes() {
    let p = Player::new("quit");
    p.put(1, "0.0.3", "good");
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"], "nothing starts by itself");
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 good", "0.0.3 closes"], "{}", p.log());
    p.is_clean("0.0.3");
    assert!(p.stage().contains("Current") && p.stage().contains("Faster"), "what is new: {}", p.stage());
    // It has shown that it runs, so it is there to stay.
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 good", "0.0.3 closes"]);
    p.is_clean("0.0.3");
}

#[test]
fn the_button_brings_it_back_as_the_new_version() {
    let p = Player::new("restart");
    p.put(1, "0.0.3", "good");
    p.play(&["restart"]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes", "0.0.3 good", "0.0.3 closes"], "{}", p.log());
    p.is_clean("0.0.3");
}

/// It says that it cannot run, falls over, or shows nothing.
#[test]
fn a_version_that_does_not_run_gives_the_place_back_at_once() {
    // On a Mac a fall is a message of the system to whoever sits there.
    let moods: &[&str] = if cfg!(target_os = "macos") { &["fails", "hangs"] } else { &["fails", "hangs", "crash"] };
    each(moods, |&mood| {
        let p = Player::new(&format!("back-{mood}"));
        p.put(1, "0.0.3", mood);
        p.play(&["restart"]);
        let mut starts = p.starts();
        starts.retain(|s| s != "0.0.3 failed");
        let all = ["0.0.2 good", "0.0.2 closes", &format!("0.0.3 {mood}"), "0.0.2 good", "0.0.2 closes"];
        assert_eq!(starts, all, "{mood}: {}", p.log());
        p.is_clean("0.0.2");
        assert!(p.stage().contains("GivenUp"), "{}", p.stage());
        // Not again by itself, and a later one all the same.
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
        p.put(2, "0.0.4", "good");
        p.play(&["restart"]);
        assert_eq!(p.starts().last().unwrap(), "0.0.4 closes");
        p.is_clean("0.0.4");
    });
}

/// The app stays, and says so. Three presses are not three faults of the version either.
#[test]
fn a_button_that_cannot_do_it_leaves_the_app_where_it_is() {
    let p = Player::new("button");
    p.put(1, "0.0.3", "good");
    let app = start(p.command(&["slow", "restart"]));
    p.until(|| p.stage().contains("Ready"));
    if cfg!(windows) {
        std::fs::write(p.data().join("updates/copies"), "in the way").unwrap();
    } else {
        std::fs::rename(&p.program, p.folder.0.join("away")).unwrap();
    }
    p.until(|| p.stage().contains("Out") && p.stage().contains("tried: true"));
    app.end();
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    if !cfg!(windows) {
        std::fs::rename(p.folder.0.join("away"), &p.program).unwrap();
    }
    p.play(&["restart"]);
    p.is_clean("0.0.3");
}

/// Minimised or behind a locked screen for longer than anybody looks on, and then in sight.
#[test]
fn a_window_that_nobody_sees_is_not_taken_back() {
    let p = Player::new("unseen");
    p.put(1, "0.0.3", "unseen");
    p.play(&["restart"]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes", "0.0.3 unseen", "0.0.3 closes"], "{}", p.log());
    p.is_clean("0.0.3");
}

/// The window came, and then nothing moves any more, whether somebody looks on or not.
#[test]
fn a_version_that_stands_still_goes_back_by_itself() {
    each(&[true, false], |&watched| {
        let p = Player::new(&format!("still-{watched}"));
        p.put(1, "0.0.3", "freezes");
        p.play(if watched { &["restart"] } else { &[] });
        if !watched {
            p.play(&[]);
        }
        let all = ["0.0.2 good", "0.0.2 closes", "0.0.3 freezes", "0.0.2 good", "0.0.2 closes"];
        assert_eq!(p.starts(), all, "{watched}: {}", p.log());
        p.is_clean("0.0.2");
        assert!(p.stage().contains("GivenUp"), "{}", p.stage());
    });
}

/// It never gets as far as its first turn, or goes round and the window in front of the player stays black.
/// Neither is a window that nobody sees.
#[test]
fn a_version_without_a_picture_goes_back_by_itself() {
    each(&[("stuck", true), ("stuck", false), ("dark", true), ("dark", false)], |&(mood, watched)| {
        let p = Player::new(&format!("{mood}-{watched}"));
        p.put(1, "0.0.3", mood);
        p.play(if watched { &["restart"] } else { &[] });
        if !watched {
            p.play(&[]);
        }
        let all = ["0.0.2 good", "0.0.2 closes", &format!("0.0.3 {mood}"), "0.0.2 good", "0.0.2 closes"];
        assert_eq!(p.starts(), all, "{mood}, {watched}: {}", p.log());
        p.is_clean("0.0.2");
        assert!(p.stage().contains("GivenUp"), "{}", p.stage());
    });
}

/// Nobody can say whether the window can be seen, and the player closes it after a while without a picture.
#[test]
fn a_window_that_is_closed_black_twice_goes_back() {
    let p = Player::new("blind");
    p.put(1, "0.0.3", "blind");
    (0..3).for_each(|_| p.play(&[]));
    let closed = ["0.0.3 blind", "0.0.3 closes"];
    assert_eq!(p.starts()[2..], closed.repeat(2), "{}", p.log());
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 steps back", "0.0.2 good", "0.0.2 closes"], "{}", p.log());
    p.is_clean("0.0.2");
}

/// The player presses the button and begins a match, or presses it in one. What lies here goes in later.
#[test]
fn nobody_is_taken_out_of_a_match() {
    let p = Player::new("match");
    p.put(1, "0.0.3", "good");
    p.play(&["match"]);
    assert_eq!(p.starts(), ["0.0.2 good"], "{}", p.log());
    assert!(p.stage().contains("after the match: Ready"), "{}", p.stage());
    assert!(p.log().is_empty(), "nobody was called: {}", p.log());
    (0..2).for_each(|_| p.play(&[]));
    p.is_clean("0.0.3");
}

/// Put in place when the app closed, so that nobody looks on when it is first started.
#[test]
fn a_version_that_does_not_run_goes_back_later_too() {
    let p = Player::new("later-fails");
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed", "0.0.2 good", "0.0.2 closes"], "{}", p.log());
    p.is_clean("0.0.2");
    // One that is only gone, with nobody to say why, gets a second chance.
    let p = Player::new("later-ended");
    p.put(1, "0.0.3", "ended");
    (0..3).for_each(|_| p.play(&[]));
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes", "0.0.3 ended", "0.0.3 ended"], "{}", p.log());
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 steps back", "0.0.2 good", "0.0.2 closes"], "{}", p.log());
    p.is_clean("0.0.2");
}

/// Closed before anything was to be seen, or ended with the computer: no sign of a fault.
#[test]
fn a_player_who_closes_quickly_keeps_the_new_version() {
    for open in [&["restart"][..], &[]] {
        let p = Player::new(&format!("quick-{}", open.len()));
        p.put(1, "0.0.3", "quick");
        p.play(open);
        (0..4).for_each(|_| p.play(&[]));
        let starts = p.starts();
        assert!(starts[2..].iter().all(|s| s.starts_with("0.0.3")), "{starts:?} {}", p.log());
    }
    let p = Player::new("shut-down");
    p.put(1, "0.0.3", "ended");
    p.play(&["restart"]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes", "0.0.3 ended"], "and it is not opened again");
}

#[test]
fn a_package_that_is_not_what_the_channel_says_never_moves_in() {
    each(&["liar", "mute"], |&mood| {
        let p = Player::new(&format!("odd-{mood}"));
        p.put(1, "0.0.3", mood);
        p.play(&["restart"]);
        let same = ["0.0.2 good", "0.0.2 closes", "0.0.2 good", "0.0.2 closes"];
        assert_eq!(p.starts(), same, "{mood}: {}", p.log());
        p.is_clean("0.0.2");
        assert!(p.stage().contains("GivenUp"), "{}", p.stage());
        assert!(p.packages().is_empty(), "{mood}: it takes up room for nothing");
    });
    // Changed on the disk after it was checked.
    let p = Player::new("odd-changed");
    p.put(1, "0.0.3", "good");
    let app = start(p.command(&["slow"]));
    p.until(|| !p.packages().is_empty());
    let package = p.packages().remove(0);
    let mut bytes = std::fs::read(&package).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(&package, bytes).unwrap();
    app.end();
    assert!(p.log().contains("not the signed file"), "{}", p.log());
    p.is_clean("0.0.2");
}

/// A virus scanner that reads it first says nothing about it. What lies here is used again.
#[test]
fn a_version_that_is_slow_to_answer_is_tried_again() {
    let p = Player::new("late");
    p.put(1, "0.0.3", "late");
    p.play(&[]);
    assert!(p.log().contains("takes too long"), "{}", p.log());
    p.is_clean("0.0.2");
    let downloads = p.packages();
    assert_eq!(downloads.len(), 1);
    p.play(&[]);
    assert!(p.log().contains("takes too long"), "{}", p.log());
    assert!(!p.stage().contains("GivenUp"), "{}", p.stage());
    assert_eq!(p.packages(), downloads);
    // The third time was the last one of this version.
    p.play(&[]);
    p.play(&[]);
    assert!(p.stage().contains("Out"), "{}", p.stage());
    p.put(2, "0.0.4", "good");
    (0..2).for_each(|_| p.play(&[]));
    p.is_clean("0.0.4");
}

/// Between the download and the end of the app the server may have other news.
#[test]
fn the_server_has_the_last_word() {
    each(&["paused", "fewer", "gone", "newer", "foreign"], |&news| {
        let p = Player::new(&format!("word-{news}"));
        p.put(1, "0.0.3", "good");
        let next = release(2, "0.0.4", "good");
        let app = start(p.command(&["slow"]));
        p.until(|| p.stage().contains("Ready"));
        let package = std::fs::read(&p.program).unwrap();
        match news {
            "paused" => {
                let paused = Written { paused: true, ..written(2, "0.0.3", &package) };
                p.server.put(&p.signer, &paused, &package);
            }
            // It has come by itself, and is not for this player now.
            "fewer" => p.server.put(&p.signer, &Written { share: 0, ..release(2, "0.0.3", "good").0 }, &next.1),
            "gone" => p.server.shelf().files.clear(),
            "newer" => p.server.put(&p.signer, &next.0, &next.1),
            _ => p.server.put(&Signer::new(9), &written(2, "0.0.3", &package), &package),
        }
        app.end();
        assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
        assert!(p.log().lines().last() != Some("done"), "{news}: {}", p.log());
        p.is_clean("0.0.2");
    });
}

/// The power goes at each step, there and back, and the player starts the app again.
#[test]
fn no_moment_is_a_bad_one_for_the_power_to_go() {
    let there: &[&str] = if cfg!(target_os = "macos") {
        &["unpacked", "checked", "prepared", "journal", "swapped"]
    } else {
        &["unpacked", "checked", "prepared", "journal", "file", "program"]
    };
    each(there, |&step| {
        let p = Player::new(&format!("cut-{step}"));
        p.put(1, "0.0.3", "good");
        p.play_until(step);
        assert!(p.log().lines().last() != Some("done"), "{step} was never reached: {}", p.log());
        p.starts();
        for _ in 0..3 {
            p.play(&[]);
            let starts = p.starts();
            assert!(starts[0].ends_with("good") && starts[1].ends_with("closes"), "{step}: {starts:?}");
        }
        p.is_clean("0.0.3");
    });
    let back: &[&str] = if cfg!(target_os = "macos") {
        &["undoing", "swapped back", "undone"]
    } else {
        &["undoing", "file back", "program back", "undone"]
    };
    each(back, |&step| {
        let p = Player::new(&format!("cut-{}", step.replace(' ', "-")));
        p.put(1, "0.0.3", "fails");
        p.play(&[]);
        p.play_until(step);
        assert!(p.log().lines().last() != Some("done"), "{step} was never reached: {}", p.log());
        p.starts();
        p.play(&[]);
        assert_eq!(p.starts().last().unwrap(), "0.0.2 closes", "{step}: {}", p.log());
        p.is_clean("0.0.2");
        assert!(p.stage().contains("GivenUp"), "{step}: {}", p.stage());
    });
}

/// Whoever closes the app and wants to go on after all.
#[test]
fn the_app_can_be_started_again_at_any_moment() {
    each(&["0", "5", "20", "40", "80", "120", "200", "400"], |wait| {
        let p = Player::new(&format!("again-{wait}"));
        p.put(1, "0.0.3", "good");
        let mut first = start(p.command(&[]));
        first.app.wait().unwrap();
        std::thread::sleep(Duration::from_millis(wait.parse().unwrap()));
        p.play(&[]);
        first.end();
        assert_eq!(p.failures(), 0, "{wait}: a player who comes back is no fault: {}", p.log());
        let starts = p.starts();
        assert!(!starts.iter().any(|s| s.contains("already")), "{wait}: {starts:?}");
        assert_eq!(starts.len(), 4, "{wait}: {starts:?} {}", p.log());
        p.play(&[]);
        p.play(&[]);
        assert_eq!(p.starts().last().unwrap(), "0.0.3 closes", "{wait}: {}", p.log());
        p.is_clean("0.0.3");
    });
}

/// Two players of one computer, or a player with two folders, close at the same time.
#[test]
fn of_two_that_close_together_one_puts_it_in_place() {
    let p = Player::new("two");
    p.put(1, "0.0.3", "good");
    let other = p.folder.0.join("other");
    std::fs::create_dir(&other).unwrap();
    let (one, two) = (start(p.command(&[])), start(p.command_in(&other, &[])));
    one.end();
    two.end();
    (0..2).for_each(|_| p.play(&[]));
    assert_eq!(p.starts().last().unwrap(), "0.0.3 closes", "{}", p.log());
    p.is_clean("0.0.3");
}

#[test]
fn settings_a_new_version_wrote_do_not_stay_behind_it() {
    let p = Player::new("settings");
    std::fs::write(p.data().join("settings.json"), r#"{"version":1,"mine":true}"#).unwrap();
    std::fs::write(p.data().join("history.json"), "[1]").unwrap();
    p.put(1, "0.0.3", "writes");
    p.play(&["restart"]);
    p.is_clean("0.0.2");
    let settings = std::fs::read_to_string(p.data().join("settings.json")).unwrap();
    assert_eq!(settings, r#"{"version":1,"mine":true}"#);
    assert_eq!(std::fs::read_to_string(p.data().join("updates/kept/0.0.3/settings.json")).unwrap(), r#"{"version":2}"#);
}

/// A folder of the system: the player is told, and nothing is fetched or tried.
#[cfg(unix)]
#[test]
fn where_it_may_not_write_it_only_says_that_there_is_one() {
    use std::os::unix::fs::PermissionsExt;
    let p = Player::new("closed");
    p.put(1, "0.0.3", "good");
    let place = if cfg!(target_os = "macos") { p.home().parent().unwrap() } else { p.home() };
    let rights = |mode| std::fs::set_permissions(place, std::fs::Permissions::from_mode(mode)).unwrap();
    rights(0o555);
    let is_closed = std::fs::create_dir(place.join("mine")).is_err();
    p.play(&["restart"]);
    rights(0o755);
    if is_closed {
        assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
        assert!(p.stage().contains("Out"), "{}", p.stage());
        assert!(!p.server.shelf().asked.iter().any(|(path, _)| path.ends_with(".zip")));
        p.is_clean("0.0.2");
    }
}

/// The version before can't come back. There is an app all the same, which knows that and doesn't try
/// the same again in this start.
#[test]
fn a_way_back_that_fails_leaves_an_app_that_opens() {
    // The program that knows the way back is of another version: that stays so.
    let p = Player::new("no-way");
    let helper = |p: &Player| if cfg!(windows) { p.own() } else { p.staging().join("old") }.join(PROGRAM);
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    patiently(|| std::fs::write(helper(&p), program("0.0.1", "good")));
    p.play(&[]);
    let stays = ["0.0.3 has no way back", "0.0.3 fails", "0.0.3 failed"];
    assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed"].into_iter().chain(stays).collect::<Vec<_>>());
    assert!(p.log().contains("not the version before"), "{}", p.log());
    for _ in 0..2 {
        std::fs::remove_file(p.data().join("updates/last.txt")).unwrap_or_default();
        p.play(&[]);
        assert_eq!(p.starts(), stays);
        assert!(p.log().is_empty(), "nobody tries it again: {}", p.log());
    }

    // Something is in the way that goes: the version stays for one start, and the next one goes back.
    let p = Player::new("no-way-now");
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    let lock = std::fs::File::create(p.data().join("updates/lock")).unwrap();
    lock.lock().unwrap();
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed"].into_iter().chain(stays).collect::<Vec<_>>());
    drop(lock);
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 steps back", "0.0.2 good", "0.0.2 closes"], "{}", p.log());
    p.is_clean("0.0.2");
}

/// Damaged, or ended by a virus scanner each time: it starts, and that is all it does.
#[test]
fn a_way_back_that_dies_each_time_leaves_an_app_that_opens() {
    let p = Player::new("way-dies");
    let helper = if cfg!(windows) { p.own() } else { p.staging().join("old") }.join(PROGRAM);
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    if cfg!(windows) {
        patiently(|| std::fs::copy(r"C:\Windows\System32\where.exe", &helper));
    } else {
        std::fs::write(&helper, "#!/bin/sh\nexit 1\n").unwrap();
    }
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed"]);
    for _ in 0..2 {
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.3 steps back"]);
    }
    for _ in 0..2 {
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.3 has no way back", "0.0.3 fails", "0.0.3 failed"]);
    }
}

/// It lies there and doesn't even start: the version that is there does.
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

/// Where the version before lies while the new one is in its place: a copy beside it, on Windows the one in the
/// player's folder too, and on a Mac the app that went out for the new one.
fn all_places(p: &Player) -> Vec<std::path::PathBuf> {
    let copy = p.staging().join("old").join(PROGRAM);
    let other = match () {
        () if cfg!(windows) => Some(p.own().join(PROGRAM)),
        () if cfg!(target_os = "macos") => Some(p.staging().join("new").join(PROGRAM)),
        () => None,
    };
    [copy].into_iter().chain(other).collect()
}

/// Where it lies twice, one is enough.
#[test]
fn a_version_before_that_lies_there_twice_comes_back_by_either() {
    let places = all_places(&Player::new("twice")).len();
    each(&(0..places).collect::<Vec<_>>(), |&n| {
        if places == 1 {
            return;
        }
        let p = Player::new(&format!("twice-{n}"));
        p.put(1, "0.0.3", "fails");
        p.play(&[]);
        p.starts();
        let gone = all_places(&p).remove(n);
        // On a Mac all of that app.
        let gone = if cfg!(target_os = "macos") { gone.ancestors().nth(3).unwrap().to_path_buf() } else { gone };
        patiently(|| if gone.is_dir() { std::fs::remove_dir_all(&gone) } else { std::fs::remove_file(&gone) });
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed", "0.0.2 good", "0.0.2 closes"], "{n}: {}", p.log());
        p.is_clean("0.0.2");
    });
}

/// A virus scanner holds the program that knows the way back for more starts than the way back is tried. None
/// of them was a try.
#[cfg(unix)]
#[test]
fn a_way_back_that_was_never_started_is_not_used_up() {
    use std::os::unix::fs::PermissionsExt;
    let p = Player::new("way-held");
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    let helper = p.staging().join("old").join(PROGRAM);
    let rights = |mode| std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(mode)).unwrap();
    rights(0o600);
    (0..5).for_each(|_| p.play(&[]));
    assert!(p.starts().iter().all(|start| start.starts_with("0.0.3")) && p.log().ends_with("done\n"), "{}", p.log());
    rights(0o755);
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 steps back", "0.0.2 good", "0.0.2 closes"], "{}", p.log());
    p.is_clean("0.0.2");
}

/// No new file can be made beside the journal, at any start. One that dies each time goes all the same.
#[test]
fn starts_are_counted_where_the_journal_cannot_be_written() {
    each(&["ended", "fails"], |&mood| {
        let p = Player::new(&format!("uncounted-{mood}"));
        p.put(1, "0.0.3", mood);
        p.play(&[]);
        p.starts();
        std::fs::create_dir(p.staging().join("journal.half")).unwrap();
        (0..3).for_each(|_| p.play(&[]));
        assert_eq!(p.starts().last().unwrap(), "0.0.2 closes", "{}", p.log());
        p.is_clean("0.0.2");
    });
}

/// Between the change and its first start the player puts the app somewhere else, and meanwhile opens another
/// copy, which clears up after apps that are there no more.
#[test]
fn an_app_that_was_moved_keeps_its_way_back() {
    each(&["good", "fails"], |&mood| {
        let mut p = Player::new(&format!("moved-{mood}"));
        p.put(1, "0.0.3", mood);
        p.play(&[]);
        p.starts();
        let other = install(&p.folder.0, "Instagib Arena two", &program("0.0.2", "good"));
        let (from, name) = (p.home().to_path_buf(), p.home().file_name().unwrap().to_owned());
        std::fs::create_dir(p.folder.0.join("elsewhere")).unwrap();
        let to = p.folder.0.join("elsewhere").join(name);
        patiently(|| std::fs::rename(&from, &to));
        p.program = to.join(PROGRAM);
        if !cfg!(windows) {
            p.program = p.program.canonicalize().unwrap();
        }
        let channel = std::mem::take(&mut p.server.shelf().files);
        let mut command = p.command(&[]);
        let first = std::mem::replace(&mut command, std::process::Command::new(&other));
        command.args(first.get_args()).envs(first.get_envs().filter_map(|(k, v)| Some((k, v?))));
        start(command).end();
        assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
        p.server.shelf().files = channel;
        (0..2).for_each(|_| p.play(&[]));
        p.is_clean(if mood == "good" { "0.0.3" } else { "0.0.2" });
    });
}

/// On a Mac the app that went out is the one that comes back, if it can be read. If not, its copy does, and
/// nothing is thrown away before that one lies there whole.
#[cfg(target_os = "macos")]
#[test]
fn an_app_that_cannot_be_read_now_is_not_thrown_away() {
    use std::os::unix::fs::PermissionsExt;
    let p = Player::new("unread");
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    let (itself, copy) = (p.staging().join("new").join(PROGRAM), p.staging().join("old").join("Contents/Info.plist"));
    let rights = |path: &std::path::Path, mode| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    rights(&itself, 0);
    rights(&copy, 0);
    p.play(&[]);
    assert!(p.starts().last().unwrap().starts_with("0.0.3") && itself.exists() && copy.exists(), "{}", p.log());
    rights(&copy, 0o644);
    p.play(&[]);
    assert_eq!(p.starts().last().unwrap(), "0.0.2 closes", "{}", p.log());
    p.is_clean("0.0.2");
}

/// The program that knows the way back runs from somewhere else than it waits: on Windows always, and there a
/// virus scanner may have taken the other one. It brings itself back then, and does not say that all is well
/// while the version that does not run is still there.
#[test]
fn a_version_before_that_was_taken_away_comes_back_all_the_same() {
    let p = Player::new("taken");
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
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
    // It cannot be put there again either, for a folder has its name.
    std::fs::create_dir(&waits).unwrap();
    back();
    assert!(p.log().lines().last() != Some("done") && p.staging().join("journal.json").exists(), "{}", p.log());
    std::fs::remove_dir(&waits).unwrap();
    back();
    p.is_clean("0.0.2");
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    assert!(p.stage().contains("GivenUp"), "{}", p.stage());
}

/// Somebody holds the journal when the new version starts. It runs or does not, and either way nobody who
/// cannot read it takes away what the way back needs.
#[test]
fn what_cannot_be_read_now_takes_no_way_back() {
    each(&["good", "fails"], |&mood| {
        let p = Player::new(&format!("unclear-{mood}"));
        p.put(1, "0.0.3", mood);
        p.play(&[]);
        p.starts();
        let helper = if cfg!(windows) { p.own() } else { p.staging().join("old") }.join(PROGRAM);
        let (journal, aside) = (p.staging().join("journal.json"), p.staging().join("aside"));
        patiently(|| std::fs::rename(&journal, &aside));
        // Whoever reads a folder as a file gets an error, for the superuser too.
        std::fs::create_dir(&journal).unwrap();
        (0..2).for_each(|_| p.play(&[]));
        assert_eq!(p.starts().first().unwrap(), &format!("0.0.3 {mood}"), "it opens all the same");
        assert!(aside.exists() && p.staging().join("old").join(PROGRAM).exists() && helper.exists(), "{}", p.log());
        std::fs::remove_dir(&journal).unwrap();
        std::fs::rename(&aside, &journal).unwrap();
        (0..2).for_each(|_| p.play(&[]));
        p.is_clean(if mood == "good" { "0.0.3" } else { "0.0.2" });
    });
}

/// Nobody can say what is in it. The version that is there shows first that it runs, and then clears up.
#[test]
fn a_damaged_journal_goes_when_the_version_runs() {
    let p = Player::new("torn");
    p.put(1, "0.0.3", "good");
    p.play(&[]);
    p.starts();
    std::fs::write(p.staging().join("journal.json"), "{").unwrap();
    let app = start(p.command(&["stays"]));
    p.until(|| !p.staging().exists());
    std::fs::write(p.data().join("close"), "").unwrap();
    app.end();
    p.is_clean("0.0.3");
}

/// By a setup program, say, while 0.0.3 has yet to show that it runs. Until the one that is there now has
/// shown it, 0.0.2 can still be got out of here, and that is put there by hand as well.
#[test]
fn a_version_put_there_by_hand_ends_nothing_before_it_runs() {
    let by_hand = |name: &str, bytes: Vec<u8>| {
        let p = Player::new(&format!("by-hand-{name}"));
        p.put(1, "0.0.3", "good");
        p.play(&[]);
        let half = p.program.with_extension("half");
        std::fs::write(&half, bytes).unwrap();
        std::fs::set_permissions(&half, std::fs::metadata(&p.program).unwrap().permissions()).unwrap();
        patiently(|| std::fs::rename(&half, &p.program));
        p.starts();
        p
    };
    let p = by_hand("back", program("0.0.2", "good"));
    p.put(2, "0.0.2", "good");
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"], "{}", p.log());
    assert!(p.whole().as_deref() == Some("0.0.2") && !p.staging().exists(), "{}", p.log());
    each(&["good", "fails", "ended"], |&mood| {
        let p = by_hand(mood, program("0.0.4", mood));
        (0..3).for_each(|_| p.play(&[]));
        let starts = p.starts();
        assert!(starts.iter().all(|s| s.starts_with("0.0.4")), "{starts:?} {}", p.log());
        assert_eq!(p.whole().as_deref(), Some("0.0.4"), "{}", p.log());
        let old = std::fs::read(p.staging().join("old").join(PROGRAM)).ok();
        assert_eq!(old, (mood != "good").then(|| program("0.0.2", "good")), "{mood}: {}", p.log());
    });
}

/// A stick, or a drive on the network: whatever is written there, nobody can say later whose it is.
#[test]
fn where_no_journal_would_be_believed_nothing_is_changed() {
    let play = |p: &Player, forgets: &str| {
        let mut command = p.command(&["restart"]);
        command.env("AIM_TRIAL_FORGETS", forgets);
        start(command).end();
    };
    let p = Player::new("forgets");
    p.put(1, "0.0.3", "good");
    play(&p, "all");
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    assert!(p.stage().contains("Out") && p.stage().contains("tried: false"), "{}", p.stage());
    assert!(!p.server.shelf().asked.iter().any(|(path, _)| path.ends_with(".zip")), "and nothing is fetched");
    p.is_clean("0.0.2");
    // One that says so only when it is too late to ask: no file has moved yet, and after three times
    // the player does it by hand.
    let p = Player::new("forgets-later");
    p.put(1, "0.0.3", "good");
    for _ in 0..3 {
        play(&p, "journal.json");
        assert!(p.log().contains("does not come back"), "{}", p.log());
        p.is_clean("0.0.2");
    }
    play(&p, "journal.json");
    assert!(p.stage().contains("Out") && p.stage().contains("tried: true"), "{}", p.stage());
}
