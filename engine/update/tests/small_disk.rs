//! The disk is full. `tools/try-small-disk.sh` gives this a disk of its own: it fills it.

mod player;

use std::io::Write;
use std::path::{Path, PathBuf};

use player::{Player, release, start};

const KB: usize = 1024;

/// Writes until nothing more goes in, and gives back so much. What it gives back is a file of its
/// own: a full Mac disk can delete a file, but not shorten one.
fn fill(folder: &Path, leave: usize) -> PathBuf {
    let (file, reserve) = (folder.join("filler"), folder.join("reserve"));
    std::fs::write(&reserve, vec![7; leave]).unwrap();
    let mut to = std::fs::File::create(&file).unwrap();
    let mut size = 0;
    for block in [vec![7; 256 * KB], vec![7; 4 * KB]] {
        while to.write_all(&block).and_then(|()| to.sync_data()).is_ok() {
            size += block.len();
            assert!(size < 256 << 20, "this is no small disk: tools/try-small-disk.sh");
        }
    }
    std::fs::remove_file(reserve).unwrap();
    file
}

/// With room again, a few starts bring the new version, and nothing half is left.
#[track_caller]
fn heals(p: &Player, filler: &Path, what: &str) {
    assert!(p.whole().is_some(), "{what}: no whole program: {}", p.story());
    std::fs::remove_file(filler).unwrap();
    for _ in 0..4 {
        if p.whole().as_deref() == Some("0.0.3") && !p.staging().exists() {
            break;
        }
        p.play(&[]);
    }
    assert_eq!(p.whole().as_deref(), Some("0.0.3"), "{what}: {}", p.story());
    p.is_clean("0.0.3");
}

/// A new version that dies at each start, and a disk that is full since it went in: that it died is counted
/// all the same, and the one before it comes back.
#[test]
#[ignore = "wants a small disk: tools/try-small-disk.sh"]
fn a_full_disk_does_not_keep_a_version_that_dies() {
    let p = Player::new("full-dies");
    p.put(1, "0.0.3", "ended");
    std::fs::write(p.data().join("settings.json"), r#"{"version":1}"#).unwrap();
    p.play(&[]);
    assert_eq!(p.whole().as_deref(), Some("0.0.3"), "{}", p.story());
    let filler = fill(&p.folder.0, 0);
    assert!(std::fs::write(p.folder.0.join("more"), [7; 4 * KB]).is_err(), "it is full");
    (0..3).for_each(|_| p.play(&[]));
    assert_eq!(p.whole().as_deref(), Some("0.0.2"), "{}", p.story());
    std::fs::remove_file(filler).unwrap();
    let _ = std::fs::remove_file(p.folder.0.join("more"));
    p.play(&[]);
    p.is_clean("0.0.2");
    assert!(p.stage().contains("GivenUp"), "{}", p.stage());
}

#[test]
#[ignore = "wants a small disk: tools/try-small-disk.sh"]
fn a_full_disk_leaves_the_app_as_it_was() {
    let (channel, bytes) = release(1, "0.0.3", "good");
    for leave in [0, 64, 600, 1500] {
        let p = Player::new(&format!("full-load-{leave}"));
        p.server.put(&p.signer, &channel, &bytes);
        let filler = fill(&p.folder.0, leave * KB);
        start(p.command(&[])).end();
        assert_eq!(p.whole().as_deref(), Some("0.0.2"), "{leave} KB free while it fetches");
        heals(&p, &filler, &format!("{leave} KB free while it fetches"));
    }
    let program = std::fs::metadata(&Player::new("full-size").program).unwrap().len() as usize / KB;
    let mut stopped = 0;
    for leave in (0..program + 1500).step_by(250) {
        let p = Player::new(&format!("full-change-{leave}"));
        p.server.put(&p.signer, &channel, &bytes);
        p.has_fetched(&channel, &bytes);
        for name in ["settings.json", "history.json"] {
            std::fs::write(p.data().join(name), vec![b' '; 200_000]).unwrap();
        }
        let filler = fill(&p.folder.0, leave * KB);
        start(p.helper("quit")).end();
        stopped += u32::from(p.whole().as_deref() == Some("0.0.2"));
        heals(&p, &filler, &format!("{leave} KB free while they change places"));
    }
    assert!(stopped > 3, "the disk was never full");
}
