//! What is signed, what goes up, in which order, and what is refused.
#![cfg(unix)]

mod shop;

use std::path::Path;
use std::time::Duration;

use aim_release::desk::{Desk, To};
use aim_release::parcel::Parcel;
use aim_release::publish::{Found, Publisher, status};
use aim_release::record::{Record, Signed};
use aim_release::{builds, tried};
use aim_update::Version;
use aim_update::channel::{self, Written};
use aim_update::live::Live;
use aim_update::testing::{Folder, Signer};
use aim_update::trust::Trust;
use shop::{COMMIT, DATE, Shop, head, name, pack};

#[test]
fn the_channel_goes_up_last_and_says_what_is_there() {
    let shop = Shop::new("order");
    assert_eq!(status(&shop.live).unwrap(), "the server shows nothing");
    shop.release("0.0.2").unwrap();
    let [windows, mac] = ["windows-x64", "macos-arm64"].map(|system| name("0.0.2", system, "zip"));
    let linux = name("0.0.2", "linux-x64", "tar.gz");
    let (setup, image) = (name("0.0.2", "windows-x64-setup", "exe"), name("0.0.2", "macos-arm64-image", "dmg"));
    assert_eq!(shop.done(), [windows, mac, linux, setup, image, "channel.json".into()]);
    let out = shop.out();
    assert_eq!((out.serial, out.share, out.paused, out.version.to_string()), (1, 10, false, "0.0.2".into()));
    assert_eq!(out.package("linux-x64").unwrap().build, COMMIT);
    let said = status(&shop.live).unwrap();
    assert!(said.contains("serial 1 of the release key p256-") && said.matches(", there").count() == 5, "{said}");

    shop.release("0.0.3").unwrap();
    assert_eq!((shop.out().serial, shop.out().version.to_string()), (2, "0.0.3".into()));
}

#[test]
fn nothing_goes_up_by_signing() {
    let shop = Shop::new("two-steps");
    shop.sign_release(&shop.release, false, "0.0.2").unwrap();
    assert!(shop.done().is_empty() && shop.bucket.server.shelf().files.is_empty());
    // The packages lie there a while, and the record belongs to it.
    let file = shop.parcel().join(name("0.0.2", "windows-x64", "zip"));
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, "another program").unwrap();
    assert!(shop.publish().unwrap_err().contains("is not the file that was signed"));
    std::fs::write(&file, bytes).unwrap();
    let record = shop.folder.0.join("record.json");
    std::fs::rename(&record, record.with_extension("away")).unwrap();
    assert!(shop.publish().unwrap_err().contains("the record does not know"));
    assert!(shop.done().is_empty());
}

#[test]
fn a_version_that_is_not_newer_stays_here() {
    let shop = Shop::new("newer");
    shop.release("0.0.3").unwrap();
    let before = shop.out();
    for old in ["0.0.3", "0.0.2"] {
        assert!(shop.release(old).unwrap_err().contains("is not newer"));
    }
    assert_eq!(shop.out(), before);
}

#[test]
fn what_broke_off_can_be_done_again() {
    let shop = Shop::new("again");
    shop.bucket.left.set(2);
    assert!(shop.release("0.0.2").unwrap_err().contains("the line broke"));
    assert!(!shop.bucket.server.shelf().files.contains_key(shop::CHANNEL), "nobody hears of half of it");
    shop.bucket.left.set(100);
    shop.done();
    shop.publish().unwrap();
    assert_eq!(shop.done().len(), 4, "the two that are there stay as they are");
    shop.publish().unwrap();
    assert!(shop.done().is_empty(), "once more is nothing more");
}

#[test]
fn a_name_is_never_given_to_another_file() {
    let shop = Shop::new("name");
    shop.sign_release(&shop.release, false, "0.0.2").unwrap();
    let file = shop.folder.0.join("0.0.2").join(name("0.0.2", "windows-x64", "zip"));
    let same_size = vec![7; std::fs::metadata(file).unwrap().len() as usize];
    let path = format!("/test/0.0.2-{COMMIT}/{}", name("0.0.2", "windows-x64", "zip"));
    for other in [vec![7; 100], same_size] {
        shop.bucket.server.shelf().files.insert(path.clone(), other);
        assert!(shop.publish().unwrap_err().contains("has this name already"));
    }
    assert!(shop.done().is_empty());
}

#[test]
fn share_and_pause_change_one_word_each() {
    let shop = Shop::new("word");
    assert!(shop.change(|desk| desk.share(100)).unwrap_err().contains("nothing is out"));
    shop.release("0.0.2").unwrap();
    shop.done();
    let first = shop.out();
    // The same release each time, but for its number and that word.
    let like_first = |serial, share, paused| {
        let mut now = shop.out();
        assert_eq!((now.serial, now.share, now.paused), (serial, share, paused));
        (now.serial, now.share, now.paused) = (first.serial, first.share, first.paused);
        assert_eq!(now, first);
    };
    let said = shop.change(|desk| desk.share(100)).unwrap();
    assert!(said.contains("share    10% -> 100%") && said.contains("version  0.0.2\n"), "{said}");
    like_first(2, 100, false);
    shop.change(|desk| desk.pause(true)).unwrap();
    like_first(3, 100, true);
    assert!(shop.change(|desk| desk.pause(true)).unwrap_err().contains("already"));
    shop.change(|desk| desk.pause(false)).unwrap();
    like_first(4, 100, false);
    assert_eq!(shop.done(), ["channel.json"; 3]);
}

#[test]
fn a_release_can_say_that_older_versions_do_not_fit_the_server() {
    let shop = Shop::new("needed");
    shop.release("0.0.2").unwrap();
    assert_eq!(shop.out().least, Version::default());
    let builds = shop.build("0.0.3", COMMIT);
    let said = shop.change(|desk| desk.release(&head("0.0.3"), builds, To { share: 10, needed: true }, DATE.into()));
    assert!(said.as_ref().is_ok_and(|s| s.contains("all versions -> 0.0.3 and later")), "{said:?}");
    assert!(said.as_ref().is_ok_and(|s| s.contains("goes out for 10 of 100 players -> for everybody")), "{said:?}");
    // It stays so, with each word that changes and with the next version.
    shop.change(|desk| desk.share(50)).unwrap();
    shop.release("0.0.4").unwrap();
    assert_eq!((shop.out().version, shop.out().least), (Version(0, 0, 4), Version(0, 0, 3)));
}

#[test]
fn two_people_do_not_undo_each_other() {
    let shop = Shop::new("two");
    shop.release("0.0.2").unwrap();
    shop.sign(&shop.release, false, |desk| desk.share(50)).unwrap();
    let waiting = shop.folder.0.join("waiting");
    std::fs::rename(shop.parcel(), &waiting).unwrap();
    shop.change(|desk| desk.pause(true)).unwrap();
    std::fs::remove_dir_all(shop.parcel()).unwrap();
    std::fs::rename(&waiting, shop.parcel()).unwrap();
    assert!(shop.publish().unwrap_err().contains("somebody else"));
    assert!(shop.out().paused);
}

/// The server alone does not say what we did: an old channel of ours can be back there, from a copy of
/// the bucket or by somebody's hand, and apps have seen the later ones.
#[test]
fn the_next_serial_is_higher_than_every_one_we_ever_signed() {
    let shop = Shop::new("serial");
    let mut player = shop.player("serial", "0.0.1");
    shop.release("0.0.2").unwrap();
    let early = shop.shown();
    shop.change(|desk| desk.share(50)).unwrap();
    shop.change(|desk| desk.pause(true)).unwrap();
    player.read(&shop.shown()).unwrap();
    shop.show(early);
    for why in [
        shop.release("0.0.3").unwrap_err(),
        shop.change(|desk| desk.pause(false)).unwrap_err(),
        match shop.check() {
            Found::Differs(why) => why,
            other => panic!("{other:?}"),
        },
    ] {
        assert!(
            why.contains("the server shows serial 1") && why.contains("serial 3") && why.contains("put it back"),
            "{why}"
        );
    }
    // After a look at it: from the record, over both.
    shop.sign_release(&shop.release, true, "0.0.3").unwrap();
    shop.publish().unwrap();
    assert_eq!(shop.out().serial, 4);
    assert_eq!(player.read(&shop.shown()).unwrap().unwrap().0, "0.0.3");
    assert!(matches!(shop.check(), Found::Same(_)));
}

#[test]
fn what_was_signed_and_never_went_up_keeps_its_number() {
    let shop = Shop::new("unused");
    shop.release("0.0.2").unwrap();
    shop.sign(&shop.release, false, |desk| desk.share(50)).unwrap();
    shop.change(|desk| desk.pause(true)).unwrap();
    assert_eq!(shop.out().serial, 3, "2 is on a signed file somewhere");
}

#[test]
fn the_check_tells_what_is_out_from_what_we_put_there() {
    let shop = Shop::new("check");
    assert!(matches!(shop.check(), Found::Same(_)));
    shop.release("0.0.2").unwrap();
    let ours = shop.shown();
    assert!(matches!(shop.check(), Found::Same(_)));
    let differs = |what: &str| match shop.check() {
        Found::Differs(why) => assert!(why.contains(what), "{what}: {why}"),
        other => panic!("{what}: {other:?}"),
    };
    // The channel went up, and this computer fell asleep before it was written down.
    shop.sign(&shop.release, false, |desk| desk.share(100)).unwrap();
    shop.show(std::fs::read(shop.parcel().join("channel.json")).unwrap());
    differs("run it again");
    shop.publish().unwrap();
    assert!(matches!(shop.check(), Found::Same(_)));

    shop.show(ours);
    differs("put it back");
    shop.publish().unwrap();
    assert!(matches!(shop.check(), Found::Same(_)), "the last one may simply go up again");

    let path = format!("/test/{}", shop.out().packages()[0].path);
    shop.show(b"<html>".to_vec());
    differs("no channel");
    shop.publish().unwrap();
    let package = shop.bucket.server.shelf().files.remove(&path).unwrap();
    differs("is gone");
    shop.bucket.server.shelf().files.insert(path, package);
    // Players run an installer as it comes, and no app of ours looks at it first.
    for installer in shop.out().packages().iter().filter(|p| builds::is_installer(&p.system)) {
        let path = format!("/test/{}", installer.path);
        let ours = shop.bucket.server.shelf().files[&path].clone();
        let mut other = ours.clone();
        *other.last_mut().unwrap() ^= 1;
        shop.bucket.server.shelf().files.insert(path.clone(), other);
        differs("is not the file we signed");
        shop.bucket.server.shelf().files.insert(path, ours);
    }
    assert!(matches!(shop.check(), Found::Same(_)));
    shop.bucket.server.shelf().files.remove(shop::CHANNEL);
    differs("no channel");
}

/// To an app the key says which channels are over, so to us it is no small thing who has signed.
#[test]
fn the_same_words_under_another_key_are_another_channel() {
    let shop = Shop::new("other-key");
    shop.release("0.0.2").unwrap();
    let ours = shop.shown();
    shop.show(shop.spare.seal_bytes(&channel::payload(&ours).unwrap()));
    let Found::Differs(why) = shop.check() else { panic!("the timer sees nothing") };
    assert!(why.contains("does not know") && why.contains("of the spare key"), "{why}");
    assert!(shop.change(|desk| desk.pause(true)).unwrap_err().contains("does not know"));
    // Nor is it ours because a parcel has the same words.
    shop.show(ours);
    shop.sign_release(&shop.release, false, "0.0.3").unwrap();
    let file = shop.parcel().join("channel.json");
    let sealed = shop.spare.seal_bytes(&channel::payload(&std::fs::read(&file).unwrap()).unwrap());
    std::fs::write(&file, sealed).unwrap();
    assert!(shop.publish().unwrap_err().contains("something else was signed here since"));
    let slip = shop.parcel().join("plan.json");
    let text = std::fs::read_to_string(&slip).unwrap();
    std::fs::write(&slip, text.replacen(&shop.release.key().id(), &shop.spare.key().id(), 1)).unwrap();
    assert!(shop.publish().unwrap_err().contains("the record does not know"));
}

/// The record lies in the repository. Whoever gets a line into it must not get that line signed.
#[test]
fn a_record_that_was_changed_leads_to_no_signature() {
    let shop = Shop::new("changed-record");
    shop.release("0.0.2").unwrap();
    let file = shop.folder.0.join("record.json");
    let good = std::fs::read_to_string(&file).unwrap();
    let (ours, theirs) = (shop.out().written("").packages[0].sha256.clone(), "cd".repeat(32));
    // What a person reads in it says one thing, and what was signed another.
    std::fs::write(&file, good.replace(&ours, &theirs)).unwrap();
    assert!(Record::open(&file).err().unwrap().contains("does not say what was signed"));
    // All of it fits, and no key of ours has signed it. The check of what the server shows is left out after
    // a theft, so that is not what keeps it away.
    let mut written = shop.out().written("test");
    written.packages[0].sha256 = theirs;
    let mut envelope: serde_json::Value = serde_json::from_slice(&Signer::new(9).seal(&written)).unwrap();
    envelope["keyId"] = shop.release.key().id().into();
    let forged = Signed::new(envelope.to_string().as_bytes()).unwrap();
    let all = serde_json::json!({ "signed": [forged], "published": forged.mark });
    std::fs::write(&file, all.to_string()).unwrap();
    // A release goes on from it as well: which versions fit the server, and who may sign.
    assert!(shop.sign_release(&shop.release, true, "0.0.3").unwrap_err().contains("cannot be gone on from"));
    for change in [|desk: &Desk| desk.share(50), |desk: &Desk| desk.pause(true), |desk: &Desk| desk.pause(false)] {
        for key in [&shop.release, &shop.spare] {
            assert!(shop.sign(key, true, change).unwrap_err().contains("cannot be gone on from"));
        }
    }
    // The last one was taken out of it, as if nothing had ever gone to players.
    let mut all: serde_json::Value = serde_json::from_str(&good).unwrap();
    all["signed"] = serde_json::json!([]);
    std::fs::write(&file, all.to_string()).unwrap();
    assert!(Record::open(&file).err().unwrap().contains("is not in it"));
}

/// Two things were prepared for the same place, and the signature of the first comes back late.
#[test]
fn a_late_signature_does_not_go_up_as_something_else() {
    let shop = Shop::new("late");
    shop.release("0.0.2").unwrap();
    shop.done();
    shop.sign_release(&shop.release, false, "0.0.3").unwrap();
    let [late, slip] = ["channel.json", "plan.json"].map(|name| std::fs::read(shop.parcel().join(name)).unwrap());
    shop.sign(&shop.release, false, |desk| desk.share(50)).unwrap();
    let here = |name: &str, bytes: &[u8]| std::fs::write(shop.parcel().join(name), bytes).unwrap();
    here("channel.json", &late);
    assert!(shop.publish().unwrap_err().contains("something else was signed here since"));
    // By hand, past that: players would be led to packages that are nowhere.
    here("plan.json", &slip);
    assert!(shop.publish().unwrap_err().contains("was never published"));
    assert!(shop.done().is_empty() && shop.out().version == Version(0, 0, 2));

    // A share is about packages that are out, and one of them may be gone.
    shop.sign(&shop.release, false, |desk| desk.share(50)).unwrap();
    let path = format!("/test/{}", shop.out().packages()[0].path);
    let package = shop.bucket.server.shelf().files.remove(&path).unwrap();
    assert!(shop.publish().unwrap_err().contains("is gone from the server"));
    shop.bucket.server.shelf().files.insert(path, package);
    shop.publish().unwrap();
    assert_eq!(shop.out().share, 50);
}

/// One file of five was lost, and the version in the four others has to be stopped at once.
#[test]
fn a_pause_goes_up_whatever_is_gone() {
    let shop = Shop::new("pause-gone");
    shop.release("0.0.2").unwrap();
    let path = format!("/test/{}", shop.out().packages()[4].path);
    let image = shop.bucket.server.shelf().files.remove(&path).unwrap();
    shop.change(|desk| desk.pause(true)).unwrap();
    assert!(shop.out().paused);
    // Also by the spare, when the release key is not to be believed any more.
    shop.sign(&shop.spare, true, |desk| desk.pause(true)).unwrap();
    shop.publish().unwrap();
    // And nobody is led to what is not there.
    shop.sign(&shop.spare, false, |desk| desk.pause(false)).unwrap();
    assert!(shop.publish().unwrap_err().contains("is gone from the server"));
    assert!(shop.out().paused && matches!(shop.check(), Found::Differs(_)));
    shop.bucket.server.shelf().files.insert(path, image);
    shop.publish().unwrap();
    assert!(!shop.out().paused);
}

/// Between the look at it and the yes there is a person, and time.
#[test]
fn what_was_looked_at_is_what_goes_up() {
    let shop = Shop::new("looked-at");
    shop.sign_release(&shop.release, false, "0.0.2").unwrap();
    let parcel = Parcel::open(&shop.parcel(), shop.trust()).unwrap();
    let ours = std::fs::read(shop.parcel().join("channel.json")).unwrap();
    for entry in std::fs::read_dir(shop.parcel()).unwrap() {
        std::fs::write(entry.unwrap().path(), "something else").unwrap();
    }
    let publisher = Publisher { live: &shop.live, outside: &shop.bucket, nap: Duration::ZERO };
    publisher.publish(&parcel, &mut shop.record(), &mut |_| {}).unwrap();
    assert!(shop.shown() == ours && matches!(shop.check(), Found::Same(_)));
}

/// Who has 0.0.2 can't be told anything by a key that came later.
#[test]
fn a_key_that_players_do_not_have_yet_signs_nothing() {
    let shop = Shop::new("late-key");
    shop.release("0.0.2").unwrap();
    let next = Signer::new(3);
    let record = shop.record();
    let before = [vec![shop.release.key(), shop.spare.key()]];
    let trust = Trust::after(&before, vec![shop.spare.key(), next.key()], &shop.bucket.server.origin);
    let live = Live::new(trust, "0.0.1".parse().unwrap());
    let desk = |signer: &Signer| {
        let desk = Desk { live: &live, record: &record, key: signer.key(), mend: true };
        desk.release(&head("0.0.3"), shop.build("0.0.3", COMMIT), To { share: 10, needed: false }, DATE.into())
    };
    let why = desk(&next).err().unwrap();
    assert!(why.contains(&next.key().id()) && why.contains(&shop.spare.key().id()) && why.contains("0.0.2"), "{why}");
    assert_eq!(desk(&shop.spare).unwrap().after.keys, [shop.spare.public(), next.public()]);
}

fn find(folder: &Folder, marks: &[&str]) -> Result<Vec<builds::Build>, String> {
    builds::find(&folder.0, "0.0.2", COMMIT, marks, shop::image)
}

#[test]
fn a_package_of_another_commit_is_none() {
    let folder = Folder::new("shop-foreign");
    pack(&folder.0, "0.0.2", "1111111");
    assert!(find(&folder, &[]).unwrap_err().contains("was not built from"));
    std::fs::remove_file(folder.0.join(name("0.0.2", "windows-x64", "zip"))).unwrap();
    assert!(find(&folder, &[]).is_err(), "all three or none");
}

/// Whoever changes the build computer could leave the packages alone, which every app checks.
#[test]
fn an_installer_with_another_program_is_none() {
    let shop = Shop::new("installers");
    let folder = shop.folder.0.join("0.0.2");
    pack(&folder, "0.0.2", COMMIT);
    assert_eq!(shop.find("0.0.2").unwrap().len(), 5);
    let program = format!("a program {COMMIT} of 0.0.2");
    let other = program.replace("0.0.2", "0.0.3");
    let setup = folder.join(name("0.0.2", "windows-x64-setup", "exe"));
    std::fs::write(&setup, shop::setup(&[shop::BESIDE, other.as_bytes()])).unwrap();
    assert!(shop.find("0.0.2").unwrap_err().contains("Instagib Arena.exe is not the one in the package"));
    std::fs::write(&setup, shop::setup(&[shop::BESIDE, program.as_bytes()])).unwrap();
    std::fs::write(folder.join(name("0.0.2", "macos-arm64-image", "dmg")), &other).unwrap();
    assert!(shop.find("0.0.2").unwrap_err().contains("MacOS/Instagib Arena is not the one in the package"));
}

/// The game would not know its own folder by it, and never change again.
#[test]
fn a_package_without_what_belongs_in_it_is_none() {
    for (n, (system, end, _, beside)) in builds::SYSTEMS.into_iter().enumerate() {
        let shop = Shop::new(&format!("missing-{system}"));
        let folder = shop.folder.0.join("0.0.2");
        pack(&folder, "0.0.2", COMMIT);
        assert_eq!(shop.find("0.0.2").unwrap().len(), 5);
        let top = ["Instagib Arena", "Instagib Arena.app", "Instagib"][n];
        let (file, missing) = (folder.join(name("0.0.2", system, end)), *beside.last().unwrap());
        std::fs::remove_file(folder.join("made").join(top).join(missing)).unwrap();
        std::fs::remove_file(&file).unwrap();
        let words = if end == "zip" { &["zip", "-qr"][..] } else { &["tar", "cz", "--no-xattrs", "-f"] };
        let mut packer = std::process::Command::new(words[0]);
        packer.args(&words[1..]).arg(&file).arg(top).current_dir(folder.join("made")).env("COPYFILE_DISABLE", "1");
        assert!(packer.status().unwrap().success());
        let why = shop.find("0.0.2").unwrap_err();
        assert!(why.contains(&format!("has no {missing} in it")), "{why}");
    }
}

/// The remover asks the app which files came with it.
#[test]
fn a_file_the_app_does_not_know_goes_into_no_package() {
    let shop = Shop::new("unknown-file");
    let folder = shop.folder.0.join("0.0.2");
    pack(&folder, "0.0.2", COMMIT);
    std::fs::write(folder.join("made/Instagib Arena/more.dll"), "x").unwrap();
    let args = ["-qr", &format!("../{}", name("0.0.2", "windows-x64", "zip")), "Instagib Arena"];
    let zip = std::process::Command::new("zip").args(args).current_dir(folder.join("made")).status().unwrap();
    assert!(zip.success());
    assert!(shop.find("0.0.2").unwrap_err().contains("has more.dll in it"));
}

#[test]
fn a_program_that_trusts_others_is_none() {
    let folder = Folder::new("shop-trial");
    pack(&folder.0, "0.0.2", &format!("{COMMIT} AIM_TRIAL"));
    assert!(find(&folder, &[]).unwrap_err().contains("is a trial build"));
    let folder = Folder::new("shop-keys");
    pack(&folder.0, "0.0.2", &format!("{COMMIT} key-one"));
    assert!(find(&folder, &["key-one"]).is_ok());
    assert!(find(&folder, &["key-one", "key-two"]).unwrap_err().contains("other keys"));
}

#[test]
fn a_release_needs_a_tried_updater_on_every_system() {
    let shop = Shop::new("tried");
    let folder = Folder::new("shop-tried");
    let builds = shop.build("0.0.2", COMMIT);
    let sha = |system: &str| builds.iter().find(|b| b.package.system == system).unwrap().package.sha256.clone();
    let say = |system: &str, commit: &str, package: &str, from: &str| {
        let text = format!(r#"{{"commit":"{commit}","package":"{package}","from":{from}}}"#);
        std::fs::write(folder.0.join(format!("tried-{system}.json")), text).unwrap();
    };
    let check = |out: Option<&Written>| tried::check(&folder.0, "bbbbbbb", &builds, out);
    assert!(check(None).unwrap_err().contains("try-release.sh"));
    ["windows-x64", "macos-arm64"].iter().for_each(|system| say(system, "bbbbbbb", &sha(system), "null"));
    assert!(check(None).unwrap_err().contains("tried-linux-x64.json"));
    say("linux-x64", "bbbbbbb", &sha("linux-x64"), "null");
    check(None).unwrap();
    // Packed again since, from the same commit.
    say("linux-x64", "bbbbbbb", &sha("windows-x64"), "null");
    assert!(check(None).unwrap_err().contains("about another package"));

    shop.release("0.0.2").unwrap();
    let out = shop.out().written("");
    say("linux-x64", "bbbbbbb", &sha("linux-x64"), "null");
    assert!(check(Some(&out)).unwrap_err().contains("taken by no version"));
    builds::SYSTEMS.iter().for_each(|(system, ..)| say(system, "bbbbbbb", &sha(system), &format!("{COMMIT:?}")));
    check(Some(&out)).unwrap();
    say("macos-arm64", "ccccccc", &sha("macos-arm64"), &format!("{COMMIT:?}"));
    assert!(check(Some(&out)).unwrap_err().contains("is about ccccccc"));
}

#[test]
fn a_key_no_app_has_signs_nothing() {
    let shop = Shop::new("foreign-key");
    shop.release("0.0.2").unwrap();
    assert!(shop.sign(&Signer::new(9), false, |desk| desk.pause(true)).is_err());
}

/// AIM_BUILDS="FOLDER VERSION COMMIT": what the pack scripts made.
#[test]
#[ignore = "wants real packages"]
fn real_packages_open() {
    let text = std::env::var("AIM_BUILDS").unwrap();
    let words: Vec<&str> = text.split(' ').collect();
    let marks = Trust::ours().marks();
    let marks: Vec<&str> = marks.iter().map(String::as_str).collect();
    let open = aim_release::installer::open_image;
    let builds = builds::find(Path::new(words[0]), words[1], words[2], &marks, open).unwrap();
    builds.iter().for_each(|b| println!("{} {} {}", b.package.size, b.package.sha256, b.package.path));
}
