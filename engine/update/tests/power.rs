//! The helper ends at any moment, and the power goes again while that is being mended.

mod player;

use std::time::Instant;

use player::{Player, each, release, start};

/// A few starts later the version is there, or the one before, and nothing lies about.
#[track_caller]
fn heals(p: &Player, version: &str, what: &str) {
    for _ in 0..5 {
        p.play(&[]);
        assert!(p.whole().is_some(), "{what}: no whole program: {}", p.story());
        if p.whole().as_deref() == Some(version) && !p.staging().exists() {
            break;
        }
    }
    println!("{what}: {:?}", p.starts());
    p.is_clean(version);
}

#[test]
fn the_helper_can_end_at_any_moment() {
    let player = |name: &str| {
        let p = Player::new(name);
        let (channel, bytes) = release(1, "0.0.3", "good");
        p.server.put(&p.signer, &channel, &bytes);
        p.has_fetched(&channel, &bytes);
        p
    };
    let p = player("end-time");
    let began = Instant::now();
    start(p.helper("quit")).end();
    let whole = began.elapsed();
    assert_eq!(p.whole().as_deref(), Some("0.0.3"), "{}", p.story());
    let rounds: Vec<u32> = (0..32).collect();
    each(&rounds, |round| {
        let p = player(&format!("end-{round}"));
        let mut helper = start(p.helper(if round % 4 == 3 { "open" } else { "quit" }));
        let after = whole.mul_f64(1.3 * f64::from(*round) / 32.0);
        std::thread::sleep(after);
        helper.cut();
        helper.end();
        assert!(p.whole().is_some(), "after {after:?}: no whole program");
        heals(&p, "0.0.3", &format!("ended after {after:?}, at {:?}", p.log().lines().last()));
    });
}

#[test]
fn the_power_goes_again_while_it_mends() {
    let mac = cfg!(target_os = "macos");
    let there: &[&str] = if mac {
        &["unpacked", "checked", "prepared", "journal", "swapped"]
    } else {
        &["unpacked", "checked", "prepared", "journal", "file", "program"]
    };
    let back: &[&str] =
        if mac { &["undoing", "swapped back", "undone"] } else { &["undoing", "file back", "program back", "undone"] };
    let then = |first: &'static str| there.iter().chain(back).map(move |second| (first, *second));
    let pairs: Vec<_> = there.iter().flat_map(|first| then(first)).collect();
    // On a Mac a fall is a message of the system to whoever sits there.
    let bad = if mac { "fails" } else { "crash" };
    let all: Vec<_> = pairs.iter().flat_map(|p| [(*p, "good", "0.0.3"), (*p, bad, "0.0.2")]).collect();
    each(&all, |&((first, second), mood, version)| {
        let p = Player::new(&format!("twice-{first}-{}-{mood}", second.replace(' ', "-")));
        p.put(1, "0.0.3", mood);
        for step in [first, second] {
            p.play_until(step);
            assert!(p.whole().is_some(), "{first}, {second}: no whole program");
        }
        heals(&p, version, &format!("{mood}, {first}, {second}"));
    });
}

/// The app lies on another disk than the player's folder, so it cannot change places with a copy
/// there.
#[cfg(target_os = "macos")]
#[test]
fn an_app_on_another_disk_changes_as_well() {
    let play = |p: &Player, step: Option<&str>| {
        let mut command = p.command(&[]);
        command.env("AIM_TRIAL_APART", "1");
        if let Some(step) = step {
            command.env("AIM_TRIAL_DIE", step);
        }
        start(command).end();
    };
    each(&["", "copied", "swapped"], |&step| {
        let p = Player::new(&format!("apart-{step}"));
        p.put(1, "0.0.3", "good");
        play(&p, Some(step).filter(|s| !s.is_empty()));
        assert!(p.whole().is_some());
        (0..4).for_each(|_| play(&p, None));
        p.is_clean("0.0.3");
        // And back, which takes no room on that disk: the old one still lies there, and nothing is copied.
        p.put(2, "0.0.4", "fails");
        play(&p, None);
        assert_eq!(p.whole().as_deref(), Some("0.0.4"), "{}", p.story());
        (0..2).for_each(|_| play(&p, Some("copied")));
        p.is_clean("0.0.3");
        assert!(p.stage().contains("GivenUp"), "{}", p.stage());
    });
}

/// The one that waited beside the app is gone: then it is copied after all.
#[cfg(target_os = "macos")]
#[test]
fn a_way_back_over_two_disks_has_a_second_one() {
    let p = Player::new("apart-gone");
    p.put(1, "0.0.3", "fails");
    let play = || {
        let mut command = p.command(&[]);
        command.env("AIM_TRIAL_APART", "1");
        start(command).end();
    };
    play();
    let app = p.home().file_name().unwrap().to_str().unwrap();
    std::fs::remove_dir_all(p.home().with_file_name(format!(".{app}-change")).join("app")).unwrap();
    (0..2).for_each(|_| play());
    p.is_clean("0.0.2");
}
