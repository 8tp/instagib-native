use super::*;
use crate::bank::{Sound, Sting};
use crate::speaker::{Far, Speaker, mixer};
use ig_pack::Pack;

const NEAR: Far = Far { near: 6.0, falls: 0.85, ends: 140.0 };

fn both(map: &str) -> (Speaker, Mixer) {
    let file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sounds.pack")).unwrap();
    let bank = Bank::read(&Pack::read(&file).unwrap()).unwrap();
    let (mut speaker, mixer) = mixer(Arc::new(bank), 48_000);
    speaker.map(map);
    speaker.volume(1.0, 1.0, 1.0);
    (speaker, mixer)
}

/// How loud each ear is over so many seconds, and the loudest sample.
fn hear(mixer: &mut Mixer, seconds: f32) -> ([f32; 2], f32) {
    let mut out = vec![0.0; (seconds * 48_000.0) as usize * 2];
    out.chunks_mut(256).for_each(|c| mixer.render(c, 2));
    let sum = out.chunks(2).fold([0.0; 2], |s, v| [s[0] + v[0] * v[0], s[1] + v[1] * v[1]]);
    let peak = out.iter().fold(0.0f32, |p, v| p.max(v.abs()));
    (sum.map(|s| (s / out.len() as f32 * 2.0).sqrt()), peak)
}

#[test]
fn a_shot_on_the_right_is_louder_there() {
    let (mut speaker, mut mixer) = both("reactor");
    speaker.listen([0.0; 3], 0.0);
    let how = Play { gain: 0.25, at: Some(([15.0, 0.0, 0.0], NEAR)), pool: Pool::Rail, ..Play::default() };
    speaker.play(Sound::FireFar, how);
    let ([left, right], _) = hear(&mut mixer, 0.5);
    // A head is not a wall: the lows are only 3 dB louder on this side.
    assert!(right > 1.3 * left && left > 0.0, "{left} {right}");
    // The same place with our back to it.
    speaker.listen([0.0; 3], std::f32::consts::PI);
    speaker.play(Sound::FireFar, how);
    let ([left, right], _) = hear(&mut mixer, 0.5);
    assert!(left > 1.3 * right, "{left} {right}");
}

#[test]
fn far_away_is_softer_and_further_is_silent() {
    let loud = |way: f32| {
        let (mut speaker, mut mixer) = both("causeway");
        mixer.beds = [None; 4];
        speaker.listen([0.0; 3], 0.0);
        let at = Some(([0.0, 0.0, -way], NEAR));
        speaker.play(Sound::FireFar, Play { at, pool: Pool::Rail, ..Play::default() });
        let mut out = [0.0; 24_000];
        mixer.orders();
        mixer.beds = [None; 4];
        mixer.render(&mut out, 2);
        out.iter().map(|v| v * v).sum::<f32>()
    };
    let [near, mid, gone] = [5.0, 60.0, 141.0].map(loud);
    assert!(near > 8.0 * mid && mid > 0.0 && gone == 0.0, "{near} {mid} {gone}");
}

#[test]
fn everything_at_once_stays_within_the_limits() {
    let (mut speaker, mut mixer) = both("reactor");
    for _ in 0..200 {
        for pool in [Pool::Own, Pool::Rail, Pool::Impact, Pool::Body, Pool::Others, Pool::Hud] {
            speaker.play(Sound::Fire, Play { pool, ..Play::default() });
            speaker.play(Sound::GibHead, Play { pool, echo: 0.3, ..Play::default() });
        }
        speaker.play(Sound::Sting(Sting::Victory), Play { pool: Pool::Voice, ..Play::default() });
        let (_, peak) = hear(&mut mixer, 0.01);
        assert!(peak <= 0.891, "{peak}");
        let playing = |p| mixer.voices.iter().flatten().filter(|v| v.how.pool == p && v.falls == 0.0).count();
        assert!(playing(Pool::Own) <= 3 && playing(Pool::Voice) <= 1);
    }
    let (loud, _) = hear(&mut mixer, 6.0);
    assert!(loud[0] > 0.0);
    assert!(mixer.voices.iter().all(Option::is_none), "all of them come to an end");
}

#[test]
fn every_map_has_its_own_floor_and_air() {
    for map in ["causeway", "reactor", "lounge", "nuketown", "containeryard", "derrick", "library"] {
        let (mut speaker, mut mixer) = both(map);
        hear(&mut mixer, 3.0);
        let (air, _) = hear(&mut mixer, 2.0);
        // About -44 dB, as the web game has it.
        assert!((0.001..0.03).contains(&air[0]), "{map}: {air:?}");
        speaker.play(Sound::Step, Play { gain: 0.16, pool: Pool::Body, ..Play::default() });
        let (step, _) = hear(&mut mixer, 0.2);
        assert!(step[0] > air[0], "{map}: a step {step:?} over {air:?}");
    }
}

/// Nobody takes anything from the queue while no device is open. What holds is there afterwards,
/// and what should have been heard meanwhile is not.
#[test]
fn without_a_device_nothing_that_matters_is_lost() {
    let (mut speaker, mut mixer) = both("causeway");
    for _ in 0..2000 {
        speaker.play(Sound::Fire, Play::default());
    }
    speaker.volume(0.5, 0.4, 0.3);
    speaker.listen([1.0, 2.0, 3.0], 4.0);
    speaker.map("reactor");
    speaker.drop_all(1.0);
    mixer.forget();
    mixer.render(&mut [0.0; 128], 2);
    assert!(mixer.voices.iter().all(Option::is_none));
    assert_eq!((mixer.wanted, mixer.ears), ([0.5, 0.4, 0.3], Listener { at: [1.0, 2.0, 3.0], yaw: 4.0 }));
    assert_eq!(mixer.beds[0].map(|b| b.clip), speaker.bed("reactor"));
    assert!(mixer.drop.1.is_some());
    speaker.drop_all(0.0);
    mixer.render(&mut [0.0; 128], 2);
    assert!(mixer.drop.1.is_none());
    speaker.play(Sound::Fire, Play::default());
    mixer.render(&mut [0.0; 128], 2);
    assert_eq!(mixer.voices.iter().flatten().count(), 1);
}
