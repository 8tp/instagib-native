//! What a full mix costs on the audio thread, in buffers of 128 samples: thirty voices all over a map,
//! an announcer's line, the map's air and both of the music's decks. `cargo run --release -p ig-audio
//! --example cost -- map "voices music"`; fewer words leave that out. Nothing is heard.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ig_audio::{Announcer, Bank, Far, Mode, Music, Place, Play, Pool, Say, Scene, Sound, Wishes, Word};
use ig_pack::Pack;

const RATE: u32 = 48_000;
const BUFFER: usize = 128;
const SECONDS: usize = 30;
const FAR: Far = Far { near: 6.0, falls: 0.85, ends: 140.0 };
/// Of every pool as many as it takes, and some that last.
const ALL: [(Sound, Pool, usize); 7] = [
    (Sound::Fire, Pool::Own, 3),
    (Sound::Death, Pool::Blow, 3),
    (Sound::Ready, Pool::Hud, 4),
    (Sound::FireFar, Pool::Rail, 5),
    (Sound::GibFar, Pool::Impact, 5),
    (Sound::BoostFar, Pool::Others, 8),
    (Sound::Land, Pool::Body, 4),
];

fn main() {
    let map = std::env::args().nth(1).unwrap_or_else(|| "backrooms".into());
    let parts = std::env::args().nth(2).unwrap_or_else(|| "voices music".into());
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let file = std::fs::read(assets.join("recorded.pack")).expect("the recordings");
    let bank = Bank::read(&Pack::read(&file).expect("a pack")).expect("a bank");
    let (mut speaker, mut mixer) = ig_audio::mixer(Arc::new(bank), RATE);
    speaker.recordings(assets.join("recorded"));
    speaker.volume(0.7, 1.0, 1.0);
    speaker.map(&map);
    let mut music = Music::new(&mut speaker, &[]).expect("the songs");
    music.wishes(Wishes { mode: Mode::All, volume: 0.5, shuffle: true, tunes: true }, 0.7, 1.0);
    music.place(Some(Place::Menu), "");
    let (mut announcer, mut scene) = (Announcer::new(&mut speaker), Scene::default());
    let mut costs = Vec::with_capacity(SECONDS * RATE as usize / BUFFER);
    let began = Instant::now();
    let mut out = [0.0; BUFFER * 2];
    for n in 0..SECONDS * RATE as usize / BUFFER {
        let now = n as f64 * BUFFER as f64 / f64::from(RATE);
        // Frames come 94 times a second, as the audio does: the decks are filled by a thread of their own.
        if n % 4 == 0 {
            while began.elapsed().as_secs_f64() < now {
                std::thread::sleep(Duration::from_millis(1));
            }
            let turn = now as f32 * 2.0;
            speaker.listen([turn.sin() * 9.0, 2.0, turn.cos() * 9.0], turn);
            announcer.step(&mut speaker);
            scene.under(&mut speaker, now % 8.0 > 6.0);
            scene.pump(&mut speaker, [1.0, 0.0, 1.0], 1.0, 0.0);
            if parts.contains("music") {
                music.step(&mut speaker);
            }
        }
        // All of them over and over, so that no pool ever gets empty.
        if n % 75 == 0 && parts.contains("voices") {
            for (i, (sound, pool, many)) in ALL.into_iter().enumerate() {
                for k in 0..many {
                    let at = [(i * 7 + k * 5) as f32 - 20.0, 1.0, (k * 9) as f32 - 15.0];
                    let at = matches!(pool, Pool::Rail | Pool::Impact | Pool::Others).then_some((at, FAR));
                    speaker.play(sound, Play { gain: 0.3, echo: 0.2, at, pool, ..Play::default() });
                }
            }
        }
        if n % 1500 == 0 {
            announcer.say(&mut speaker, Word::ALL[n / 1500 % Word::ALL.len()], Say::default());
            // To the next song, so that both decks are heard.
            music.skip();
        }
        let start = Instant::now();
        mixer.render(&mut out, 2);
        costs.push((start.elapsed().as_secs_f64() * 1000.0) as f32);
    }
    costs.sort_by(f32::total_cmp);
    let at = |share: f32| costs[((costs.len() - 1) as f32 * share) as usize];
    let mean = costs.iter().sum::<f32>() / costs.len() as f32;
    println!(
        "{map}, {parts}: mean {mean:.4} ms, half {:.4}, 99 in 100 {:.4}, 999 in 1000 {:.4}",
        at(0.5),
        at(0.99),
        at(0.999)
    );
}
