//! What somebody without a key can try: from the server, from the disk, from another account.

mod player;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use aim_update::channel::Written;
use aim_update::testing::{PROGRAM, Prank, Signer, package};
use player::{Player, each, program, release, start};

/// A program that takes the place of 0.0.3, packed the way we do it.
fn theirs() -> Vec<u8> {
    package(&[(PROGRAM, &program("0.0.3", "theirs")), ("new.txt", b"0.0.3")])
}

/// The journal says that a program should be started. It is the one that the version before has left, in a
/// folder of ours, or none at all.
#[test]
fn a_journal_starts_no_program_of_somebody_else() {
    // `--self-check` tells anybody the version and the build.
    let write = |p: &Player, helper: &std::path::Path| {
        std::fs::create_dir_all(p.data().join("updates")).unwrap();
        std::fs::create_dir_all(p.staging()).unwrap();
        let journal = serde_json::json!({
            "from": { "version": "0.0.1", "build": "abcdef1" }, "to": { "version": "0.0.2", "build": "abcdef2" },
            "state": "failed", "starts": 0, "shown": false, "helper": helper, "files": [], "added": [],
        });
        let file = p.staging().join("journal.json");
        std::fs::write(&file, serde_json::to_vec(&journal).unwrap()).unwrap();
        // On many a Linux whatever is new is open to a group, and such a one is not even read.
        #[cfg(unix)]
        for path in [p.staging(), file] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
    };
    each(&["beside", "above", "named", "staging", "own", "link"], |&place| {
        let p = Player::new(&format!("journal-{place}"));
        // An app of ours that would say so when it is started.
        let other = p.folder.0.join("theirs").join(PROGRAM);
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::write(&other, program("0.0.1", "good")).unwrap();
        std::fs::set_permissions(&other, std::fs::metadata(&p.program).unwrap().permissions()).unwrap();
        // The one place where the version before this one would wait.
        let wanted = if cfg!(windows) { p.own() } else { p.staging().join("old") };
        let named = match place {
            "beside" => other.clone(),
            "above" => p.staging().join("../../../theirs").join(PROGRAM),
            "named" => PROGRAM.into(),
            // In our folders, and not what we put there.
            "staging" => p.staging().join("else").join(PROGRAM),
            "own" => p.own().join("more").join(PROGRAM),
            _ => wanted.join(PROGRAM),
        };
        write(&p, &named);
        match place {
            "staging" | "own" => {
                std::fs::create_dir_all(named.parent().unwrap()).unwrap();
                std::fs::copy(&other, &named).unwrap();
            }
            #[cfg(unix)]
            "link" => std::os::unix::fs::symlink(p.folder.0.join("theirs"), &wanted).unwrap(),
            // One that nobody needs a right for.
            #[cfg(windows)]
            "link" => {
                let _ = std::fs::remove_dir_all(&wanted);
                std::fs::create_dir_all(wanted.parent().unwrap()).unwrap();
                let mut link = std::process::Command::new("cmd");
                link.args(["/c", "mklink", "/J"]).arg(&wanted).arg(p.folder.0.join("theirs"));
                if !link.status().unwrap().success() {
                    // Wine knows none. On Windows every account may make one.
                    assert!(std::env::var_os("WINEPREFIX").is_some());
                    return;
                }
            }
            _ => {}
        }
        p.play(&[]);
        assert_eq!(p.starts(), ["0.0.2 has no way back", "0.0.2 good", "0.0.2 closes"], "{place}: {}", p.log());
        assert!(p.log().is_empty(), "{place}: nobody was called: {}", p.log());
        p.is_clean("0.0.2");
    });
}

/// The same with a helper where ours would be, in a folder that others can write to.
#[cfg(unix)]
#[test]
fn a_folder_that_others_can_write_to_is_not_believed() {
    use std::os::unix::fs::PermissionsExt;
    let p = Player::new("journal-open");
    p.put(1, "0.0.3", "fails");
    p.play(&[]);
    p.starts();
    let rights = |mode| std::fs::set_permissions(p.staging(), std::fs::Permissions::from_mode(mode)).unwrap();
    rights(0o777);
    p.play(&[]);
    assert_eq!(p.starts(), ["0.0.3 fails", "0.0.3 failed"], "it runs for itself: {}", p.log());
    assert_eq!(p.whole().as_deref(), Some("0.0.3"));
}

#[test]
fn what_the_server_swaps_does_not_go_in() {
    each(&["spoilt", "program", "key", "signature", "system", "elsewhere"], |&how| {
        let p = Player::new(&format!("swap-{how}"));
        let (channel, bytes) = release(1, "0.0.3", "good");
        p.server.put(&p.signer, &channel, &bytes);
        let path = format!("/test/{}", channel.packages[0].path);
        let mut other = Written { serial: 2, ..channel.clone() };
        match how {
            "spoilt" => p.server.prank(Prank::Spoilt),
            "program" => drop(p.server.shelf().files.insert(path, theirs())),
            "key" => p.server.put(&Signer::new(9), &other, &theirs()),
            "signature" => {
                // Another payload under the signature of the real one.
                let read = |bytes: Vec<u8>| serde_json::from_slice::<serde_json::Value>(&bytes).unwrap();
                let (real, mut forged) = (read(p.signer.seal(&channel)), read(Signer::new(9).seal(&other)));
                for part in ["signature", "keyId"] {
                    forged[part] = real[part].clone();
                }
                let forged = serde_json::to_vec(&forged).unwrap();
                p.server.shelf().files.insert("/test/channel.json".into(), forged);
            }
            "system" => {
                // Ours, and for a computer this is not.
                other.packages.iter_mut().for_each(|p| p.system = "amiga-68k".into());
                p.server.put(&p.signer, &other, &bytes);
            }
            _ => p.server.prank(Prank::Redirect(format!("{}/test/elsewhere.zip", p.server.origin))),
        }
        p.play(&[]);
        p.is_clean("0.0.2");
        let kept = std::fs::read_dir(p.data().join("updates")).unwrap().flatten().map(|e| e.path());
        let kept: Vec<_> = kept.filter(|p| p.extension().is_some_and(|e| e == "package" || e == "part")).collect();
        assert!(kept.is_empty(), "{how}: {kept:?}");
    });
}

/// It lies in the player's folder from the moment it was fetched until the app closes.
#[test]
fn a_package_that_changes_while_it_is_put_in_place_stays_out() {
    let rounds: Vec<u32> = (0..16).collect();
    each(&rounds, |round| {
        let p = Player::new(&format!("while-{round}"));
        let (channel, bytes) = release(1, "0.0.3", "good");
        p.server.put(&p.signer, &channel, &bytes);
        let mut theirs = theirs();
        theirs.resize(bytes.len(), 0);
        p.has_fetched(&channel, &bytes);
        let (file, done) = (p.package_file(&bytes), AtomicBool::new(false));
        std::thread::scope(|s| {
            s.spawn(|| {
                let next = file.with_extension("next");
                for now in [&theirs, &bytes].into_iter().cycle() {
                    if done.load(Ordering::Relaxed) {
                        break;
                    }
                    let _ = std::fs::write(&next, now).and_then(|()| std::fs::rename(&next, &file));
                    std::thread::sleep(Duration::from_micros(u64::from(round % 2) * 300));
                }
            });
            start(p.helper("quit")).end();
            done.store(true, Ordering::Relaxed);
        });
        assert!(p.whole().is_some(), "{}", p.log());
        let now = std::fs::read(&p.program).unwrap();
        assert!(!now.trim_ascii_end().ends_with(b"theirs"), "{}", p.log());
    });
}

/// What holds without a date in the channel: an app takes the newest it has seen. The server can
/// show an older one of ours to an app that has not, and no more than that.
#[test]
fn an_older_channel_of_ours_reaches_only_who_has_not_seen_a_newer_one() {
    each(&[true, false], |&has_looked| {
        let p = Player::new(&format!("older-{has_looked}"));
        let (channel, bytes) = release(1, "0.0.3", "good");
        p.server.put(&p.signer, &channel, &bytes);
        let before = p.server.shelf().files["/test/channel.json"].clone();
        p.server.put(&p.signer, &Written { serial: 2, paused: true, ..channel }, &bytes);
        if has_looked {
            p.play(&[]);
        }
        p.server.shelf().files.insert("/test/channel.json".into(), before);
        p.play(&[]);
        assert_eq!(p.whole().as_deref(), Some(if has_looked { "0.0.2" } else { "0.0.3" }), "{}", p.log());
    });
    // Never back to a version before the player's own.
    let p = Player::new("older-version");
    p.put(1, "0.0.1", "good");
    p.play(&[]);
    p.is_clean("0.0.2");
}
