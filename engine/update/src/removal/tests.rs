use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use super::*;
#[cfg(not(target_os = "macos"))]
use crate::testing::failed;
use crate::testing::{Folder, app, install};

/// The player's folder, as far as it matters here, and another disk with files of theirs.
fn player(name: &str) -> (Folder, PathBuf, PathBuf) {
    let folder = Folder::new(name);
    let (data, disk) = (folder.0.join("Instagib Arena"), folder.0.join("disk"));
    for path in [data.join("looks/one"), data.join("tapes"), disk.join("sub")] {
        fs::create_dir_all(path).unwrap();
    }
    for file in [data.join("settings.json"), data.join("looks/one/a.png"), disk.join("mine.txt"), disk.join("sub/b")] {
        fs::write(file, "x").unwrap();
    }
    (folder, data, disk)
}

#[track_caller]
fn is_whole(disk: &Path) {
    assert!(disk.join("mine.txt").exists() && disk.join("sub/b").exists());
}

/// `None`: this account may not make one.
fn link(at: &Path, to: &Path, how: &str) -> Option<()> {
    #[cfg(unix)]
    let done = std::os::unix::fs::symlink(to, at).is_ok() || how.is_empty();
    #[cfg(windows)]
    let done = if how == "junction" {
        // `cmd` takes a slash for the start of a switch.
        let [at, to] = [at, to].map(|path| path.components().collect::<PathBuf>());
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(at).arg(to).output().unwrap();
        println!("{}{}", String::from_utf8_lossy(&made.stdout), String::from_utf8_lossy(&made.stderr));
        made.status.success()
    } else {
        std::os::windows::fs::symlink_dir(to, at).is_ok()
    };
    // Wine knows none. On Windows every account may make one.
    assert!(done || how != "junction" || std::env::var_os("WINEPREFIX").is_some());
    if !done {
        println!("not tried: a {how}");
    }
    done.then_some(())
}

/// A player who has moved their replays to another disk loses none of them.
#[test]
fn what_a_link_leads_to_stays() {
    for how in ["junction", "link"] {
        let (folder, data, disk) = player(&format!("wipe-{how}"));
        fs::remove_dir(data.join("tapes")).unwrap();
        let Some(()) = link(&data.join("tapes"), &disk, how) else { continue };
        let Some(()) = link(&data.join("looks/one/deep"), &disk, how) else { continue };
        wipe(&data).unwrap();
        assert!(!data.exists());
        is_whole(&disk);
        // The whole folder is one.
        let Some(()) = link(&data, &disk, how) else { continue };
        wipe(&data).unwrap();
        assert!(fs::symlink_metadata(&data).is_err());
        is_whole(&disk);
        // One that leads nowhere.
        let Some(()) = link(&data, &disk, how) else { continue };
        fs::rename(&disk, folder.0.join("gone")).unwrap();
        wipe(&data).unwrap();
        assert!(fs::symlink_metadata(&data).is_err());
    }
}

/// Somebody puts the link there while the folder goes, over and over.
#[test]
fn a_folder_that_becomes_a_link_meanwhile_loses_nothing() {
    let (folder, data, disk) = player("wipe-race");
    let (tapes, side) = (data.join("tapes"), folder.0.join("side"));
    fs::create_dir(&side).unwrap();
    let Some(()) = link(&side.join("link"), &disk, "junction") else { return };
    let (stop, swaps) = (AtomicBool::new(false), AtomicU32::new(0));
    let swap = || {
        while !stop.load(Relaxed) {
            let _ = fs::create_dir_all(&tapes).and_then(|()| fs::write(tapes.join("a"), "x"));
            let _ = fs::rename(&tapes, side.join("was"));
            if fs::rename(side.join("link"), &tapes).is_ok() {
                swaps.fetch_add(1, Relaxed);
                std::thread::yield_now();
                let _ = fs::rename(&tapes, side.join("link"));
            }
            let _ = fs::remove_dir_all(side.join("was"));
            if fs::symlink_metadata(side.join("link")).is_err() {
                let _ = link(&side.join("link"), &disk, "junction");
            }
        }
    };
    // On Windows each new link takes a program.
    let often = if cfg!(windows) { 3 } else { 21 };
    let is_there = std::thread::scope(|s| {
        s.spawn(swap);
        let start = std::time::Instant::now();
        let mut is_there = true;
        // A busy computer takes longer to come to as many.
        let goes_on = |swaps| start.elapsed() < Duration::from_secs(if swaps < often { 60 } else { 4 });
        while is_there && goes_on(swaps.load(Relaxed)) {
            // Once, as `wipe` does it many times.
            let _ = remove(&tapes);
            is_there = disk.join("mine.txt").exists() && disk.join("sub/b").exists();
        }
        stop.store(true, Relaxed);
        is_there
    });
    assert!(is_there, "a file on the other disk is gone");
    assert!(swaps.load(Relaxed) >= often, "{swaps:?}");
}

/// Of `Licences.txt` the app knows its folder, and so what else is to go.
#[test]
fn a_removal_that_did_not_get_through_can_be_tried_again() {
    let (folder, data, _) = player("removal-again");
    let program = install(&folder.0, "program", b"x");
    let app = app(&data, "0.0.2");
    let home = Home::of(&program, &app.updates()).unwrap();
    let new = home.staging().join("new");
    fs::create_dir_all(&new).unwrap();
    fs::write(new.join("held"), "x").unwrap();
    // On Windows what the way back needs goes once the program has gone.
    let part = if cfg!(windows) { Part::Way } else { Part::Copy };
    let go = || Removal::begin(&app, &program).unwrap().clear(&[part]);
    #[cfg(windows)]
    {
        Removal::begin(&app, &program).unwrap().clear(&[Part::Copy]).unwrap();
        assert!(new.join("held").exists(), "the program may not go at all, and not run");
        use std::os::windows::fs::OpenOptionsExt;
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(new.join("held")).unwrap();
        (0..2).for_each(|_| assert!(go().is_err() && home.root().join(LICENCES).exists()));
        drop(held);
    }
    go().unwrap();
    // The sign-in may still stay, and with it the app.
    assert!(!home.staging().exists() && (BUNDLE || home.root().join(LICENCES).exists()));
    finish(&app, &program).unwrap();
    assert_eq!(home.root().join(LICENCES).exists(), cfg!(windows), "there the remover takes it");
}

/// A link that comes between the look and the listing.
#[cfg(windows)]
#[test]
fn a_link_is_not_listed() {
    let (_folder, data, disk) = player("wipe-inside");
    fs::remove_dir(data.join("tapes")).unwrap();
    let Some(()) = link(&data.join("tapes"), &disk, "junction") else { return };
    assert!(remove_inside(&data.join("tapes")).unwrap_err().to_string().contains("a link by now"));
    is_whole(&disk);
}

/// It is said, and everything else has gone all the same.
#[test]
fn a_file_that_somebody_holds_is_named() {
    let (_folder, data, _) = player("wipe-held");
    let file = data.join("looks/one/held.txt");
    fs::write(&file, "x").unwrap();
    #[cfg(windows)]
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap()
    };
    #[cfg(unix)]
    let rights = |mode| {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(file.parent().unwrap(), fs::Permissions::from_mode(mode)).unwrap();
    };
    #[cfg(unix)]
    rights(0o500);
    let why = wipe(&data);
    let is_held = file.exists();
    #[cfg(windows)]
    drop(held);
    #[cfg(unix)]
    if is_held {
        rights(0o700);
    }
    // Nothing is closed to the superuser.
    if is_held {
        let why = why.unwrap_err().to_string();
        if cfg!(windows) {
            assert!(why.contains("looks"), "{why}");
            assert!(!data.join("settings.json").exists() && !data.join("tapes").exists());
        }
        wipe(&data).unwrap();
    }
    assert!(!data.exists());
    wipe(&data).unwrap();
}

#[test]
fn a_file_that_is_held_for_a_moment_is_waited_for() {
    let (_folder, data, _) = player("wipe-moment");
    let lock = File::create(data.join("lock")).unwrap();
    lock.lock().unwrap();
    std::thread::scope(|s| {
        s.spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(lock);
        });
        assert!(take(&data.join("lock")).unwrap().is_some());
    });
    let [lock, other] = [(); 2].map(|()| File::open(data.join("lock")).unwrap());
    lock.lock().unwrap();
    assert!(other.try_lock().is_err() && take(&data.join("lock")).is_none(), "somebody stays");
    assert!(take(&data.join("none")).unwrap().is_none(), "nobody was ever there");
}

#[test]
fn what_the_updater_keeps_goes_and_the_rest_stays() {
    let (folder, data, _) = player("removal");
    let program = install(&folder.0, "program", b"x");
    let app = app(&data, "0.0.2");
    let home = Home::of(&program, &app.updates()).unwrap();
    let begin = || Removal::begin(&app, &program);
    // Of an app that has never looked for a new version there is nothing.
    begin().unwrap().clear(&[Part::Player]).unwrap();
    home.make_own().unwrap();
    for lock in [home.staging().join("lock"), app.updates().join("lock")] {
        fs::create_dir_all(lock.parent().unwrap()).unwrap();
        let held = File::create(&lock).unwrap();
        held.lock().unwrap();
        assert!(begin().is_none(), "{}", lock.display());
        assert!(home.own().exists());
    }
    begin().unwrap().clear(&[Part::Player]).unwrap();
    assert!(!app.updates().exists() && !home.staging().exists() && data.join("settings.json").exists());
    let licences = home.root().join(LICENCES);
    assert_eq!(licences.exists(), !BUNDLE, "the app that stays can change itself");
    begin().unwrap().clear(&[Part::Copy]).unwrap();
    assert!(program.exists() && licences.exists() == !BUNDLE);
}

/// A new version has yet to show that it runs, and a virus scanner has taken the one before out of its folder. The
/// other copy of that one lies with the player's settings, which go, while the program may stay after all.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_last_copy_of_the_version_before_does_not_go_with_the_settings() {
    let (folder, data, _) = player("removal-last");
    let (program, before) = (install(&folder.0, "program", b"new"), install(&folder.0, "before", b"before"));
    let app = app(&data, "0.0.2");
    let home = Home::of(&program, &app.updates()).unwrap();
    home.make_own().unwrap();
    fs::copy(&before, helper::place(&home)).unwrap();
    let was = before.parent().unwrap();
    failed(home.staging(), ["0.0.1", "a"], ["0.0.2", "b"], was, serde_json::json!({}));
    let waits = swap::old(home.staging()).join(crate::home::PROGRAM);
    // It cannot be put there, and then nothing may go.
    fs::create_dir_all(&waits).unwrap();
    assert!(swap::keep_beside(&home).is_err() && helper::place(&home).exists());
    fs::remove_dir(&waits).unwrap();
    let removal = Removal::begin(&app, &program).unwrap();
    if cfg!(windows) {
        removal.keep_way_back().unwrap();
        removal.clear(&[Part::Copy, Part::Player]).unwrap();
        assert!(!app.updates().exists());
    } else {
        // Elsewhere the program goes at once, and nobody gets it back.
        removal.keep_way_back().unwrap();
        assert!(!waits.exists());
        swap::keep_beside(&home).unwrap();
    }
    assert_eq!(fs::read(&waits).unwrap(), b"before");
    // One that is no good is not kept.
    fs::write(&waits, "another").unwrap();
    swap::keep_beside(&home).unwrap();
    assert_eq!(fs::read(&waits).unwrap(), if cfg!(windows) { &b"another"[..] } else { b"before" });
}

/// Two copies of the app work with one folder of the player's. The second one is unplugged, or has a new
/// version in it that has yet to run.
#[test]
fn a_copy_that_goes_takes_nothing_of_another() {
    let (folder, data, _) = player("removal-two");
    let app = app(&data, "0.0.2");
    let [(program, one), (_, two)] = ["one", "two"].map(|name| {
        let program = install(&folder.0, name, b"x");
        let home = Home::of(&program, &app.updates()).unwrap();
        home.make_own().unwrap();
        fs::write(home.own().join("journal.json"), "x").unwrap();
        (program, home)
    });
    let (known, loaded) = (app.updates().join("state.json"), app.updates().join("ab.package"));
    [&known, &loaded].into_iter().for_each(|file| fs::write(file, "x").unwrap());
    Removal::begin(&app, &program).unwrap().clear(&[Part::Copy]).unwrap();
    assert_eq!(one.own().exists(), cfg!(windows), "there the program goes first");
    Removal::begin(&app, &program).unwrap().clear(&[Part::Way]).unwrap();
    assert!(!one.own().exists() && !one.staging().exists() && !loaded.exists());
    assert!(two.own().join("journal.json").exists(), "the way back of the other one");
    assert!(known.exists(), "which channels there were");
}

/// Whatever has the name of a file of ours: a folder of the player's stays.
#[test]
fn of_a_file_only_a_file_goes() {
    let (folder, _, disk) = player("removal-file");
    let file = folder.0.join("session.json");
    fs::write(&file, "x").unwrap();
    wipe_file(&file).unwrap();
    wipe_file(&file).unwrap();
    assert!(!file.exists() && wipe_file(&disk).is_err());
    is_whole(&disk);
}

/// The one that puts a new version in place waits for the app to close, and has no lock yet.
#[cfg(windows)]
#[test]
fn a_helper_that_only_waits_is_seen() {
    use std::os::windows::fs::OpenOptionsExt;
    let (folder, data, _) = player("removal-waits");
    let program = install(&folder.0, "program", b"x");
    let app = app(&data, "0.0.2");
    let home = Home::of(&program, &app.updates()).unwrap();
    home.make_own().unwrap();
    fs::write(helper::place(&home), "x").unwrap();
    // As Windows holds a program that runs: nobody else may write to it.
    let runs = fs::OpenOptions::new().read(true).share_mode(1).open(helper::place(&home)).unwrap();
    assert!(Removal::begin(&app, &program).is_none());
    drop(runs);
    Removal::begin(&app, &program).unwrap().clear(&[Part::Player]).unwrap();
}
