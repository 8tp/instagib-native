use super::*;
use crate::music::stream::made_of;

const RATE: f32 = 48_000.0;

fn two() -> (Board, Pair) {
    let (mut board, pair) = pair(Arc::new(AtomicU32::new(48_000)), 1.0);
    board.made_for = 48_000;
    board.turn(Knob::Level, 1.0, 0.0);
    (board, pair)
}

fn tone(hz: f32) -> impl Fn(u64) -> f32 + Copy {
    move |i| ((i as f32 * hz / RATE).fract() * std::f32::consts::TAU).sin() * 0.5
}

/// The left ear of the next samples.
fn hear(pair: &mut Pair, samples: usize, out: &mut Vec<f32>) {
    for _ in 0..samples / BLOCK {
        let mut part = [[0.0; 2]; BLOCK];
        pair.orders(RATE);
        pair.add(&mut part, RATE);
        out.extend(part.map(|v| v[0]));
    }
}

/// The sharpest bend in it. A click is one of half the height of what it cuts off; these tones by
/// themselves bend by less than 0.001 and their fades add little.
fn sharpest(heard: &[f32]) -> f32 {
    heard.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max)
}

#[test]
fn the_next_song_begins_on_the_very_sample() {
    for (from, at) in [(0.0, 0.5), (0.0, 0.50001), (100.0, 100.7213)] {
        let (mut board, mut pair) = two();
        let (a, _a) = made_of(from, 48_000, 60_000, tone(200.0));
        let (b, _b) = made_of(0.0, 48_000, 60_000, tone(300.0));
        board.send(Order::Load(0, a));
        board.send(Order::Load(1, b));
        board.fade(0, 1.0, 0.02);
        board.play(0);
        board.cross(0, at, 0.2);
        hear(&mut pair, 48_000, &mut Vec::new());
        let taken = pair.decks.each_ref().map(|d| d.stream.as_ref().unwrap().taken);
        let goal = ((at - f64::from(from)) * 48_000.0).round() as u64;
        assert_eq!(taken, [750 * 64, 750 * 64 - goal]);
        assert!(board.crossed(0) && !board.crossed(0));
    }
}

#[test]
fn two_that_change_over_are_as_loud_as_one() {
    let (mut board, mut pair) = two();
    // Noise, for two tones would beat.
    let noise = |seed: u64| move |i: u64| ((i.wrapping_mul(seed) >> 20) % 2001) as f32 / 2000.0 - 0.5;
    let (a, _a) = made_of(0.0, 48_000, 65_000, noise(0x9E37_79B9_7F4A_7C15));
    let (b, _b) = made_of(0.0, 48_000, 65_000, noise(0xD1B5_4A32_D192_ED03));
    board.send(Order::Load(0, a));
    board.send(Order::Load(1, b));
    board.fade(0, 1.0, 0.01);
    board.play(0);
    board.cross(0, 0.3, 0.6);
    let mut heard = Vec::new();
    hear(&mut pair, 62_000, &mut heard);
    let loud = |part: &[f32]| (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt();
    let whole = loud(&heard[4800..14_000]);
    for part in heard[4800..].as_chunks::<4800>().0 {
        let off = 20.0 * (loud(part) / whole).log10();
        assert!(off.abs() < 0.6, "{off} dB");
    }
}

#[test]
fn whatever_is_done_to_them_they_never_click() {
    let (mut board, mut pair) = two();
    let mut heard = Vec::new();
    let (mut feeds, mut made) = (Vec::new(), [0u64; 2]);
    let mut x = 7u32;
    for k in 0..400 {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let (i, what) = ((x >> 8) as usize % 2, (x >> 16) % 8);
        match what {
            // Another song, also over one that is heard.
            0 | 1 => {
                let (song, feed) = made_of(0.0, 48_000, 60_000, tone(150.0 + 20.0 * i as f32));
                board.send(Order::Load(i, song));
                feeds.push(feed);
                made[i] += 1;
                board.fade(i, 1.0, 0.1);
                board.play(i);
            }
            2 => board.pause(i),
            3 => board.play(i),
            4 => board.send(Order::Drop(i)),
            5 => board.fade(i, (x >> 20) as f32 % 2.0, 0.05),
            6 => board.cross(i, 0.01 * f64::from(k % 50), 0.08),
            _ => board.stay(),
        }
        hear(&mut pair, 64 * (1 + (x >> 24) as usize % 40), &mut heard);
    }
    assert!(made.iter().all(|n| *n > 10) && heard.iter().any(|v| v.abs() > 0.4));
    let worst = sharpest(&heard);
    assert!(worst < 0.004, "{worst}");
}

#[test]
fn a_disk_that_is_too_slow_makes_a_pause_and_no_click() {
    let (mut board, mut pair) = two();
    let (song, mut feed) = made_of(0.0, 48_000, 10_000, tone(200.0));
    board.send(Order::Load(0, song));
    board.fade(0, 1.0, 0.02);
    board.play(0);
    let mut heard = Vec::new();
    hear(&mut pair, 24_000, &mut heard);
    assert!(heard[12_000..].iter().all(|v| *v == 0.0), "it waits");
    feed.give(10_000, 10_000, tone(200.0));
    hear(&mut pair, 6400, &mut heard);
    assert!(heard[28_000..].iter().any(|v| v.abs() > 0.4), "it goes on");
    feed.over();
    hear(&mut pair, 12_800, &mut heard);
    assert!(pair.decks[0].stream.as_ref().unwrap().flow.ended());
    // The end of a file is where the file ends; ours end in silence.
    assert!(sharpest(&heard[..30_000]) < 0.004, "{}", sharpest(&heard[..30_000]));
}

/// What the real songs sound like in each place, and one that changes over into the next, for a
/// comparison with the web's own decks: `IG_SOUNDS=/some/folder cargo test -p ig-audio -- --ignored`.
#[test]
#[ignore = "writes files, and needs the recordings"]
fn write_the_songs_down() {
    use crate::music::{Place, player::Desk};
    let to = PathBuf::from(std::env::var("IG_SOUNDS").unwrap());
    let songs = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/recorded/music"));
    let hear = |place: Place, level: f32, from: f32, cross: Option<f64>| {
        let (mut board, mut pair) = two();
        board.turn(Knob::Level, 0.0, 0.0);
        pair.orders(RATE);
        board.at(songs.clone());
        Board::load(&mut board, 0, "big-yellow", from, None);
        Board::load(&mut board, 1, "double-jump", 0.0, None);
        std::thread::sleep(std::time::Duration::from_millis(400));
        board.turn(Knob::Level, level, 0.0);
        board.room(place);
        board.fade(0, 1.0, 0.02);
        board.play(0);
        if let Some(at) = cross {
            board.cross(0, at, 3.5);
        }
        let mut bytes = Vec::new();
        for k in 0..8 * 48_000 / BLOCK {
            let mut part = [[0.0; 2]; BLOCK];
            pair.orders(RATE);
            pair.add(&mut part, RATE);
            bytes.extend(part.iter().flatten().flat_map(|v| v.to_le_bytes()));
            if k % 75 == 0 {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        bytes
    };
    let turn = crate::music::player::turn_of(112.0, 130.0);
    for (name, bytes) in [
        ("m-menu", hear(Place::Menu, 0.35, 0.0, None)),
        ("m-match", hear(Place::Match, 0.105, 0.0, None)),
        ("m-after", hear(Place::After, 0.245, 0.0, None)),
        ("m-cross", hear(Place::Match, 0.35, turn as f32 - 2.0, Some(turn))),
    ] {
        std::fs::write(to.join(format!("{name}.f32")), bytes).unwrap();
    }
}
