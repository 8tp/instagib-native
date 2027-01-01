use std::path::Path;
use std::sync::Arc;

use ig_pack::Pack;

use super::*;
use crate::bank::Bank;
use crate::intro::Intro;
use crate::mixer::Mixer;
use crate::speaker::mixer;

const RATE: usize = 48_000;

fn both(map: &str) -> (Speaker, Mixer) {
    let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sounds.pack")).unwrap();
    let bank = Bank::read(&Pack::read(&file).unwrap()).unwrap();
    let (mut speaker, mut mixer) = mixer(Arc::new(bank), RATE as u32);
    speaker.map(map);
    speaker.calm(true);
    speaker.volume(1.0, 1.0, 1.0);
    hear(&mut mixer, 0.5);
    (speaker, mixer)
}

/// How loud it is over so many seconds.
fn hear(mixer: &mut Mixer, seconds: f32) -> f32 {
    let mut out = vec![0.0; (seconds * RATE as f32) as usize * 2];
    out.chunks_mut(256).for_each(|c| mixer.render(c, 2));
    (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt()
}

#[test]
fn every_sound_there_is_a_name_for_is_heard() {
    let (mut speaker, mut mixer) = both("deepend");
    let mut scene = Scene::default();
    let here = [1.0, 0.0, 0.0];
    use Splash::*;
    for what in [In, InBig, Out, Swim, Wade, Shot, Plume] {
        scene.water(&mut speaker, what, here, 1.0);
        assert!(hear(&mut mixer, 0.2) > 1e-4, "{what:?}");
        hear(&mut mixer, 1.5);
    }
    for what in [House::Through, House::Stir, House::Out, House::Strike] {
        scene.house(&mut speaker, what, here, 1.0);
        assert!(hear(&mut mixer, 0.3) > 1e-4, "{what:?}");
        hear(&mut mixer, 1.5);
    }
    for kind in ["shattered", "splat", "frostbite", "signal", "denied", "bite", "ducks", "swallowed", "curtains"] {
        scene.parting(&mut speaker, kind);
        assert!(hear(&mut mixer, 0.5) > 1e-4, "{kind}");
        scene.back(&mut speaker, 0.0);
        hear(&mut mixer, 0.5);
    }
    scene.parting(&mut speaker, "red");
    assert!(scene.camera.is_empty(), "that one is our death alone");
}

#[test]
fn the_camera_ends_with_us_back_but_a_fresh_death_does_not() {
    let (mut speaker, mut mixer) = both("causeway");
    let mut scene = Scene::default();
    scene.death(&mut speaker, 1.0, 10.0);
    hear(&mut mixer, 0.4);
    scene.zoom(&mut speaker, 0.6);
    scene.burst(&mut speaker);
    hear(&mut mixer, 0.1);
    scene.back(&mut speaker, 10.5);
    hear(&mut mixer, 0.15);
    assert!(hear(&mut mixer, 0.3) > 1e-3, "the blow still rings");
    let old = scene.fallen;
    assert!(old.is_some());
    scene.back(&mut speaker, 11.5);
    hear(&mut mixer, 0.12);
    assert!(hear(&mut mixer, 0.3) < 1e-4);
}

#[test]
fn only_the_nearest_battles_are_heard() {
    let mut scene = Scene::default();
    let mut near = |x: f32, now: f64| scene.near([x, 0.0, 0.0], x, now);
    assert!(near(10.0, 0.0) && near(20.0, 0.0) && near(30.0, 0.0), "three of them");
    assert!(!near(40.0, 1.0), "further than all of these");
    assert!(near(15.0, 1.0), "nearer than the furthest, which goes");
    assert!(!near(30.0, 1.5) && near(21.0, 1.5), "gone, and known");
    assert!(near(40.0, 9.0), "the others are over");
}

#[test]
fn under_water_all_but_the_interface_is_dull() {
    let (mut speaker, mut mixer) = both("causeway");
    let mut scene = Scene::default();
    let mut loud = |mixer: &mut Mixer, sound: Sound, pool: Pool| {
        speaker.play(sound, Play { gain: 0.5, pool, ..Play::default() });
        let heard = hear(mixer, 0.3);
        hear(mixer, 1.5);
        heard
    };
    let dry = [loud(&mut mixer, Sound::Whip, Pool::Impact), loud(&mut mixer, Sound::Hit, Pool::Hud)];
    let (mut other, _) = both("causeway");
    scene.under(&mut other, true);
    assert!(scene.under);
    speaker.dive(true);
    hear(&mut mixer, 0.3);
    let mut loud = |mixer: &mut Mixer, sound: Sound, pool: Pool| {
        speaker.play(sound, Play { gain: 0.5, pool, ..Play::default() });
        let heard = hear(mixer, 0.3);
        hear(mixer, 1.5);
        heard
    };
    let wet = [loud(&mut mixer, Sound::Whip, Pool::Impact), loud(&mut mixer, Sound::Hit, Pool::Hud)];
    assert!(wet[0] < dry[0] * 0.5, "{dry:?} {wet:?}");
    assert!((wet[1] / dry[1] - 1.0).abs() < 0.15, "{dry:?} {wet:?}");
}

/// With the recordings, where they are: the pump follows the water, and an intro makes room for a word.
#[test]
fn the_recordings_that_go_on() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/recorded");
    if !folder.join("sfx").is_dir() {
        return;
    }
    let (mut speaker, mut mixer) = both("deepend");
    speaker.recordings(folder);
    speaker.fetch(&["water"]);
    let (mut scene, mut intro) = (Scene::default(), Intro::default());
    intro.load(&mut speaker, "hat", true);
    speaker.settle();
    let well = [3.0, 0.0, 0.0];
    scene.pump(&mut speaker, well, 1.0, 0.0);
    hear(&mut mixer, 1.0);
    let rises = hear(&mut mixer, 2.0);
    scene.pump(&mut speaker, well, 0.0, 0.5);
    hear(&mut mixer, 1.0);
    let drains = hear(&mut mixer, 2.0);
    assert!((0.2..0.5).contains(&(drains / rises)), "{drains} of {rises}");
    scene.pump(&mut speaker, well, 0.0, 0.0);
    hear(&mut mixer, 2.0);
    assert!(hear(&mut mixer, 0.5) < 1e-4);

    let second = |speaker: &mut Speaker, mixer: &mut Mixer, intro: &mut Intro, word: f32| {
        intro.begin(speaker, ("hat", true), true, false, word, 0.0);
        assert_eq!(intro.playing.len(), 2);
        hear(mixer, 0.2);
        let first = hear(mixer, 0.6);
        intro.step(speaker, 0.81);
        hear(mixer, 0.2);
        let then = hear(mixer, 0.6);
        intro.end(speaker, 0.05);
        hear(mixer, 2.0);
        [first, then]
    };
    let plain = second(&mut speaker, &mut mixer, &mut intro, 0.0);
    let under = second(&mut speaker, &mut mixer, &mut intro, 0.8);
    assert!((under[0] / plain[0] - UNDER).abs() < 0.08, "{plain:?} {under:?}");
    assert!((under[1] / plain[1] - 1.0).abs() < 0.08, "{plain:?} {under:?}");
}

const UNDER: f32 = 0.5;

#[test]
fn a_replay_runs_slower_but_not_its_announcer() {
    let (mut speaker, mut mixer) = both("causeway");
    // The hum of the coils has one take, and is never out of tune.
    let mut ends = |speaker: &mut Speaker, pool: Pool| {
        speaker.play(Sound::Hum, Play { pool, ..Play::default() });
        (1..).find(|_| hear(&mut mixer, 0.05) < 1e-6).unwrap() as f32 * 0.05
    };
    let usual = ends(&mut speaker, Pool::Own);
    speaker.replay(Some(0.5), 0.1);
    ends(&mut speaker, Pool::Own);
    let (slow, word) = (ends(&mut speaker, Pool::Own), ends(&mut speaker, Pool::Voice));
    assert!((slow / usual - 2f32.powf(0.4)).abs() < 0.1, "{usual} {slow}");
    assert!((word - usual).abs() < 1.0, "only its echo is longer: {word} {usual}");
}
