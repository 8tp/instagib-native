//! Others who are there at the same time: the player who comes back, another account, a second
//! folder. Nothing of that is a fault of the new version, and nothing of it is counted.

mod player;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aim_update::testing::PROGRAM;
use player::{Player, each, release, start};

/// The lock an app holds while it runs.
fn running(p: &Player) -> std::fs::File {
    let mut how = std::fs::File::options();
    how.create(true).truncate(false).write(true).open(p.data().join("running")).unwrap()
}

fn with_a_package(name: &str, mood: &str) -> Player {
    let p = Player::new(name);
    let (channel, bytes) = release(1, "0.0.3", mood);
    p.server.put(&p.signer, &channel, &bytes);
    p.has_fetched(&channel, &bytes);
    p
}

#[test]
fn a_player_who_comes_back_quickly_every_time_still_gets_it() {
    // Its own check takes a second, in which the player is there again.
    let p = with_a_package("back", "sleepy");
    for _ in 0..4 {
        let _ = std::fs::remove_file(p.data().join("updates/last.txt"));
        let helper = start(p.helper("quit"));
        p.until(|| p.log().contains("Install in"));
        let app = running(&p);
        while app.try_lock().is_err() {
            std::thread::sleep(Duration::from_micros(100));
        }
        helper.end();
        assert!(p.log().contains("the app is there again"), "{}", p.story());
        assert_eq!((p.failures(), p.whole().as_deref()), (0, Some("0.0.2")));
    }
    // It goes in when the player has closed the app, and shows with the next start that it runs.
    (0..2).for_each(|_| p.play(&[]));
    p.is_clean("0.0.3");
}

/// The process of an app lives on for a moment after its window has gone, and both wait for that.
#[test]
fn of_the_player_and_the_helper_who_wait_either_may_be_first() {
    let first = Mutex::new([0, 0]);
    each(&(0..24).collect::<Vec<u64>>(), |round| {
        let p = with_a_package(&format!("race-{round}"), "good");
        let old = running(&p);
        old.try_lock().unwrap();
        let mut helper = start(p.helper("quit"));
        let over = AtomicBool::new(false);
        std::thread::scope(|s| {
            // As `patient` in the app's `os/front.rs`.
            s.spawn(|| {
                let second = running(&p);
                std::thread::sleep(Duration::from_millis(round % 25));
                while second.try_lock().is_err() {
                    std::thread::sleep(Duration::from_millis(25));
                }
                while !over.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            std::thread::sleep(Duration::from_millis(300 + round % 7 * 3));
            drop(old);
            let end = Instant::now() + Duration::from_millis(600);
            while Instant::now() < end && !p.log().contains("Install in") {
                std::thread::sleep(Duration::from_millis(2));
            }
            let goes_on = p.log().contains("Install in");
            first.lock().unwrap()[usize::from(goes_on)] += 1;
            if !goes_on {
                // It would wait for twenty seconds.
                let _ = helper.app.kill();
            }
            helper.end();
            over.store(true, Ordering::Relaxed);
        });
        assert_eq!(p.failures(), 0, "{}", p.story());
    });
    let [player, helper] = first.into_inner().unwrap();
    println!("first: the player {player} times, the helper {helper} times");
}

/// Two accounts share the app and not the lock. Windows replaces no program that somebody has open.
#[test]
fn an_app_that_another_account_has_open_is_changed_later() {
    let p = with_a_package("account", "good");
    let other = p.folder.0.join("other");
    std::fs::create_dir(&other).unwrap();
    let theirs = start(p.command_in(&other, &["stays"]));
    p.until(|| other.join("starts.txt").exists());
    for _ in 0..4 {
        start(p.helper("quit")).end();
    }
    assert_eq!(p.failures(), 0, "{}", p.story());
    if cfg!(windows) {
        assert_eq!(p.whole().as_deref(), Some("0.0.2"));
        assert!(p.log().contains("the app is there again"), "{}", p.story());
    }
    std::fs::write(other.join("close"), "").unwrap();
    theirs.end();
    (0..3).for_each(|_| p.play(&[]));
    p.is_clean("0.0.3");
}

/// A helper that ends while it starts the new version's own check leaves that one standing there.
#[test]
fn a_program_that_never_goes_is_no_obstacle() {
    let p = with_a_package("stands", "good");
    let stands = p.staging().join("new").join(PROGRAM);
    std::fs::create_dir_all(stands.parent().unwrap()).unwrap();
    std::fs::copy(&p.program, &stands).unwrap();
    std::fs::write(&stands, player::program("0.0.3", "late")).unwrap();
    let mut late = std::process::Command::new(&stands);
    late.arg("--self-check").env("AIM_TRIAL", format!("{} {}", p.server.origin, p.signer.public()));
    let mut late = start(late);
    std::thread::sleep(Duration::from_millis(500));
    assert!(late.app.try_wait().unwrap().is_none(), "it stands there");
    start(p.helper("quit")).end();
    assert_eq!((p.whole().as_deref(), p.failures()), (Some("0.0.3"), 0), "{}", p.story());
    late.cut();
    late.end();
    (0..2).for_each(|_| p.play(&[]));
    p.is_clean("0.0.3");
}

/// On a Mac each account works in a folder of its own, and one app may be everybody's.
#[cfg(target_os = "macos")]
#[test]
fn an_app_that_somebody_else_has_changed_meanwhile_stays_theirs() {
    let p = with_a_package("changed", "sleepy");
    let theirs = aim_update::testing::install(&p.folder.0, "theirs", &player::program("0.0.4", "good"));
    let helper = start(p.helper("quit"));
    // Then the new one takes a second to say who it is.
    p.until(|| p.staging().join("new").exists());
    let app = |program: &std::path::Path| program.ancestors().nth(3).unwrap().to_path_buf();
    std::fs::rename(app(&p.program), p.folder.0.join("before")).unwrap();
    std::fs::rename(app(&theirs), app(&p.program)).unwrap();
    helper.end();
    assert!(p.log().contains("another version is here by now"), "{}", p.story());
    assert_eq!((p.whole().as_deref(), p.failures()), (Some("0.0.4"), 0));
}

/// Two copies of the app work with one player's folder. The one that is new and does not run finds its
/// own way back, whatever the other one does meanwhile.
#[test]
fn two_copies_of_the_app_keep_apart() {
    let p = with_a_package("copies", "fails");
    let other = aim_update::testing::install(&p.folder.0, "Instagib Arena two", &player::program("0.0.2", "good"));
    // The app itself does it, for only that notes whose the folder with the way back is.
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    assert_eq!(p.whole().as_deref(), Some("0.0.3"), "{}", p.story());
    p.server.shelf().files.clear();
    let mut command = p.command(&[]);
    let named: Vec<_> = command.get_args().map(std::ffi::OsString::from).collect();
    let envs: Vec<_> = command.get_envs().filter_map(|(k, v)| Some((k.to_owned(), v?.to_owned()))).collect();
    command = std::process::Command::new(&other);
    command.args(named).envs(envs);
    start(command).end();
    assert_eq!(p.starts(), ["0.0.2 good", "0.0.2 closes"]);
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed", "0.0.2 good", "0.0.2 closes"], "{}", p.story());
    p.is_clean("0.0.2");
}
