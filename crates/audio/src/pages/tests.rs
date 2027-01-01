use std::sync::Arc;

use ig_pack::Pack;

use super::*;
use crate::bank::Bank;
use crate::mixer::Mixer;
use crate::speaker::mixer;

/// Without the recordings, as it is for whoever builds it from the public repository.
fn page() -> (Pages, Speaker, Mixer) {
    let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sounds.pack")).unwrap();
    let bank = Bank::read(&Pack::read(&file).unwrap()).unwrap();
    let (mut speaker, mut mixer) = mixer(Arc::new(bank), 48_000);
    speaker.volume(1.0, 1.0, 1.0);
    loud(&mut mixer, 1.0);
    (Pages::default(), speaker, mixer)
}

/// The loudest there is within so many seconds.
fn loud(mixer: &mut Mixer, seconds: f32) -> f32 {
    let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
    out.chunks_mut(256).for_each(|c| mixer.render(c, 2));
    out.iter().fold(0.0, |p, v| p.max(v.abs()))
}

#[test]
fn every_name_is_heard_without_the_recordings() {
    let (mut pages, mut speaker, mut mixer) = page();
    let book = speaker.book();
    let mut now = 0.0;
    for name in book.pages.keys().chain(book.aliases.keys()) {
        now += 10.0;
        pages.play_at(&mut speaker, name, 1.0, now);
        assert!(loud(&mut mixer, 1.0) > 0.003, "{name} is silent");
        loud(&mut mixer, 2.0);
    }
    assert!(pages.unknown.is_empty());
    pages.play_at(&mut speaker, "no-such-thing", 1.0, 0.0);
    assert!(loud(&mut mixer, 0.5) < 1e-4 && pages.unknown.len() == 1);
}

#[test]
fn what_the_tables_name_is_there() {
    let (_, mut speaker, _) = page();
    let book = speaker.book();
    for (name, cue) in &book.pages {
        assert!(!cue.made.is_empty(), "{name}");
        assert!(cue.made.iter().all(|(_, clip)| speaker.made(clip).is_some()), "{name}");
        assert!(cue.file.as_ref().is_none_or(|f| book.files.contains_key(f)), "{name}");
    }
    for (name, file) in &book.files {
        assert_eq!(speaker.made(&format!("made.{name}")).is_some(), file.made, "{name}");
    }
    for (game, machine) in &book.corner.games {
        for (name, says) in &machine.says {
            // Whoever sits at a machine must not hear a page's sound for one of its moments.
            let taken = book.pages.contains_key(name) || book.aliases.contains_key(name);
            assert!(!taken && !book.files.contains_key(name), "{game} says {name}");
            let hits = says.iter().flat_map(|(_, steps)| steps).flat_map(|(_, is)| &is.hits);
            assert!(hits.into_iter().all(|h| book.corner.files.contains_key(&h.file)), "{game}: {name}");
        }
    }
}

#[test]
fn the_same_sound_keeps_its_distance() {
    let (mut pages, mut speaker, mut mixer) = page();
    let gap = speaker.book().pages["reelTick"].gap;
    assert!(gap > 0.0);
    let mut heard = |now: f64| {
        pages.play_at(&mut speaker, "reelTick", 0.0, now);
        let is = loud(&mut mixer, 0.02) > 1e-4;
        loud(&mut mixer, 1.0);
        is
    };
    assert_eq!([0.0, gap * 0.9, gap * 1.1].map(&mut heard), [true, false, true]);
}

#[test]
fn a_held_sound_rises_and_ends() {
    let (mut pages, mut speaker, mut mixer) = page();
    pages.play_at(&mut speaker, "xpFill+", 0.0, 0.0);
    assert!(loud(&mut mixer, 0.5) > 1e-3);
    let speed = |s: &Speaker| s.held(Hold::Bar).map(|h| h.speed);
    assert_eq!(speed(&speaker), Some(FROM));
    pages.play_at(&mut speaker, "xp-fill+", 1.0, 0.5);
    assert!((speed(&speaker).unwrap() - TO).abs() < 1e-4);
    pages.play_at(&mut speaker, "xpFill-", 0.0, 1.0);
    loud(&mut mixer, 0.5);
    assert!(loud(&mut mixer, 0.5) < 1e-4);
    // Whoever held it forgot about it.
    pages.play_at(&mut speaker, "xpFill+", 0.5, 2.0);
    pages.play_at(&mut speaker, "xpFill+", 0.5, 2.0 + LONGEST + 1.0);
    assert_eq!(speed(&speaker), None);
}

#[test]
fn switched_off_only_a_call_is_heard() {
    let (mut pages, mut speaker, mut mixer) = page();
    pages.quiet(true);
    pages.play_at(&mut speaker, "uiClick", 0.0, 0.0);
    pages.play_at(&mut speaker, "xpFill+", 0.5, 0.0);
    assert!(loud(&mut mixer, 1.0) < 1e-4);
    pages.play_at(&mut speaker, "uiClick!", 0.0, 1.0);
    assert!(loud(&mut mixer, 1.0) > 1e-3);
}

#[test]
fn a_machine_keeps_its_mood_and_the_hall_is_silent_without_its_recordings() {
    let (mut pages, mut speaker, mut mixer) = page();
    let hear = |pages: &mut Pages, speaker: &mut Speaker, name: &str| pages.play_at(speaker, name, 0.0, 1.0);
    hear(&mut pages, &mut speaker, "sit/double");
    for name in ["bet", "run", "special", "stop", "dark", "whoosh"] {
        hear(&mut pages, &mut speaker, name);
    }
    assert!(pages.corner.counting(), "a jackpot counts until it is paid");
    hear(&mut pages, &mut speaker, "final");
    assert!(!pages.corner.counting());
    hear(&mut pages, &mut speaker, "sit/");
    assert!(pages.unknown.is_empty(), "{:?}", pages.unknown);
    assert!(loud(&mut mixer, 1.0) < 0.9);
}
