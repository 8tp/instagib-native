//! docs/RELEASES.md, "Lost, or somebody else may have it", played through with keys made for it: a
//! thief who has a key of ours and may write to our server.
#![cfg(unix)]

mod shop;

use aim_release::publish::Found;
use aim_update::channel::Written;
use aim_update::testing::Signer;
use shop::Shop;

const THEIRS: &str = "bad0bad";

/// The thief's next version: a program of theirs, signed with this key.
fn theirs(shop: &Shop, key: &Signer, serial: u64) -> Vec<u8> {
    let mut written: Written = shop.out().written("test");
    (written.version, written.serial, written.share, written.paused) = ("9.9.9".into(), serial, 100, false);
    written.packages.iter_mut().for_each(|p| p.build = THEIRS.into());
    key.seal(&written)
}

fn takes(what: Result<Option<(String, String)>, String>) -> String {
    match what {
        Ok(Some((version, build))) => format!("{version} {build}"),
        Ok(None) => "nothing".into(),
        Err(why) => why,
    }
}

/// The release key is stolen and the bucket too.
#[test]
fn the_spare_ends_a_stolen_release_key() {
    let shop = Shop::new("stolen");
    shop.release("0.0.2").unwrap();
    let (mut early, mut late) = (shop.player("early", "0.0.2"), shop.player("late", "0.0.2"));

    let bad = theirs(&shop, &shop.release, u64::MAX);
    shop.show(bad.clone());
    let Found::Differs(why) = shop.check() else { panic!("the timer sees nothing") };
    assert!(why.contains("does not know") && why.contains("9.9.9"), "{why}");
    assert_eq!(takes(early.read(&shop.shown())), format!("9.9.9 {THEIRS}"), "until we notice");

    // With the release key there is nothing to be done, and the tool says so.
    let pause = |key: &Signer, mend| shop.sign(key, mend, |desk| desk.pause(true));
    assert!(pause(&shop.release, false).unwrap_err().contains("does not know"));
    assert!(pause(&shop.release, true).unwrap_err().contains("used up"));

    // The pause is of our own version, and not of what the thief has put there.
    pause(&shop.spare, true).unwrap();
    shop.publish().unwrap();
    let out = shop.out();
    assert_eq!((out.serial, out.paused, out.version.to_string()), (1, true, "0.0.2".into()));
    assert!(out.packages().iter().all(|p| p.build != THEIRS));
    assert_eq!(takes(early.read(&shop.shown())), "nothing");

    // Whoever has seen the spare's is out of the thief's reach; the others are not, as long as the
    // thief can write to the server. So that door is the first to be closed.
    assert!(takes(early.read(&bad)).contains("has been replaced"));
    assert_eq!(takes(late.read(&bad)), format!("9.9.9 {THEIRS}"));

    shop.sign_release(&shop.spare, false, "0.0.3").unwrap();
    shop.publish().unwrap();
    for player in [&mut early, &mut late] {
        assert_eq!(takes(player.read(&shop.shown())), format!("0.0.3 {}", shop::COMMIT));
        assert!(takes(player.read(&bad)).contains("has been replaced"));
    }
    assert!(shop.sign_release(&shop.release, false, "0.0.4").unwrap_err().contains("the spare key has signed"));
    assert!(matches!(shop.check(), Found::Same(_)));
}

/// The spare is stolen: it outranks the release key, so only the spare itself can answer.
#[test]
fn a_stolen_spare_is_answered_with_the_spare() {
    let shop = Shop::new("stolen-spare");
    shop.release("0.0.2").unwrap();
    let mut player = shop.player("spare", "0.0.2");
    let bad = theirs(&shop, &shop.spare, 7);
    shop.show(bad.clone());
    assert!(matches!(shop.check(), Found::Differs(_)));
    assert_eq!(takes(player.read(&bad)), format!("9.9.9 {THEIRS}"));
    assert!(shop.sign_release(&shop.release, true, "0.0.3").unwrap_err().contains("the spare key has signed"));

    // This release carries new keys.
    shop.sign_release(&shop.spare, true, "0.0.3").unwrap();
    shop.publish().unwrap();
    assert_eq!(shop.out().serial, 8);
    assert_eq!(takes(player.read(&shop.shown())), format!("0.0.3 {}", shop::COMMIT));
    assert!(takes(player.read(&bad)).contains("older than one seen before"));

    // Such a thief can also use up the serials, and then nobody reaches these players again.
    shop.show(theirs(&shop, &shop.spare, u64::MAX));
    assert!(shop.sign_release(&shop.spare, true, "0.0.4").unwrap_err().contains("used up"));
}
