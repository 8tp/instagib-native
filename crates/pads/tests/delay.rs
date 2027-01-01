//! Which way of reading adds less: a thread of its own, or a look once a frame on the game's. For a person
//! to read: `cargo test --release -p ig-pads --test delay -- --ignored --nocapture`

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aim_pad::{Button as Real, Id, What};
use aim_rt::clock::now_ns;
use aim_rt::thread::{Role, prepare_process, prioritize};
use aim_rt::wait::Waiter;
use aim_sdl::{Pads, made};
use ig_pads::assist::Near;
use ig_pads::{Act, Controllers, For, Look, Play, Press};

#[derive(Default)]
struct Seen(Vec<u64>);

impl Play for Seen {
    fn look(&self) -> Look {
        Look::default()
    }
    fn near(&self, _: &mut dyn FnMut(&Near)) {}
    fn turn(&mut self, _: f64, _: f64) {}
    fn walk(&mut self, _: [f64; 2]) {}
    fn press(&mut self, _: Press, down: bool, at: u64) {
        if down {
            self.0.push(at);
        }
    }
    fn act(&mut self, _: Act) {}
    fn let_go(&mut self) {}
}

/// When the hand pressed, written down for the frame that sees it.
static PRESSED: AtomicU64 = AtomicU64::new(0);
const PRESSES: u32 = 250;

/// Presses about forty times a second, never in step with the frames.
fn hand(pad: Id) {
    let mut wait = Waiter::new();
    let mut next = now_ns() + 50_000_000;
    for n in 0..PRESSES {
        next += 20_000_000 + u64::from(n * 7919 % 9973) * 1000;
        wait.until(next);
        PRESSED.store(now_ns(), Ordering::SeqCst);
        made::button(pad, Real::South, true);
        wait.until(now_ns() + 9_000_000);
        made::button(pad, Real::South, false);
    }
}

fn plug() -> Id {
    loop {
        if let Some(pad) = made::plug("Xbox Wireless Controller", 0x045e, 0x0b13, false) {
            return pad;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn say(name: &str, all: &mut [f64]) {
    all.sort_unstable_by(f64::total_cmp);
    let at = |part: f64| all[((all.len() - 1) as f64 * part) as usize];
    println!("  {name}: middle {:.3} ms, 99 % {:.3} ms, most {:.3} ms", at(0.5), at(0.99), at(1.0));
}

/// `look`: what a frame does first. It says when each press it has just heard of is supposed to have been.
fn frames(mut look: impl FnMut(&mut Vec<u64>), hand: std::thread::JoinHandle<()>) {
    let (mut took, mut off, mut late) = (Vec::new(), Vec::new(), Vec::new());
    let (mut wait, mut next, mut heard, mut last) = (Waiter::new(), now_ns(), Vec::new(), now_ns());
    while !hand.is_finished() {
        next += 1_000_000_000 / 144;
        wait.until(next);
        let begun = now_ns();
        look(&mut heard);
        took.push((now_ns() - begun) as f64 / 1e6);
        for at in heard.drain(..) {
            let pressed = PRESSED.load(Ordering::SeqCst);
            off.push((at as f64 - pressed as f64).abs() / 1e6);
            // It was there before the frame before this one began, which should have seen it.
            late.push(if pressed < last { (begun - last) as f64 / 1e6 } else { 0.0 });
        }
        last = begun;
    }
    println!("  {} of {PRESSES} presses, in {} frames", off.len(), took.len());
    say("what it takes of a frame", &mut took);
    say("how far off the moment of a press is", &mut off);
    let missed = late.iter().filter(|l| **l > 0.0).count();
    println!("  seen one frame later than it could have been: {missed}");
}

#[test]
#[ignore = "a measurement"]
fn a_thread_against_a_look_once_a_frame() {
    prepare_process();
    prioritize(Role::Game);
    println!("a thread of its own, which looks every millisecond");
    let mut pads = Controllers::default();
    pads.listen();
    let pad = plug();
    let mut game = Seen::default();
    // It has to be touched once.
    for n in 0..60 {
        made::button(pad, Real::East, n == 30);
        std::thread::sleep(Duration::from_millis(5));
        pads.hear(now_ns(), For::Play);
        pads.play(&mut game);
    }
    game.0.clear();
    frames(
        |heard| {
            pads.hear(now_ns(), For::Play);
            pads.play(&mut game);
            heard.append(&mut game.0);
        },
        std::thread::spawn(move || hand(pad)),
    );
    drop(pads);

    println!("a look at the beginning of every frame");
    let begun = now_ns();
    let mut pads = Pads::new().unwrap();
    println!("  SDL takes {:.1} ms to start, on the game's thread", (now_ns() - begun) as f64 / 1e6);
    let pad = plug();
    while !matches!(pads.next().map(|e| e.what), Some(What::Here)) {}
    let offset = now_ns() as i64 - pads.now() as i64;
    frames(
        |heard| {
            while let Some(event) = pads.next() {
                if event.what == What::Button(Real::South, true) {
                    heard.push((event.at as i64 + offset) as u64);
                }
            }
        },
        std::thread::spawn(move || hand(pad)),
    );
}
