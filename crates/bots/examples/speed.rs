//! What the bots cost: the map of the ground, made once a match, and 15 bots thinking, one by one and as a
//! whole tick of the match; and how often a tick asks for memory.
//!
//!     cargo run --release -p ig-bots --example speed [map …]

#[path = "../../sim/tests/kit/mod.rs"]
mod kit;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use ig_bots::hill::HillWays;
use ig_bots::{Nav, PLAYER, Squad, Target, World};
use ig_sim::constants::TICK_DT;
use ig_sim::spawns::Memory;
use kit::{Dice, arena};

const MAPS: [&str; 11] = [
    "causeway",
    "reactor",
    "lounge",
    "nuketown",
    "containeryard",
    "derrick",
    "deepend",
    "library",
    "backrooms",
    "training",
    "plaza",
];
const LEVELS: [f64; 15] = [1.0, 0.5, 0.0, -1.0, 1.0, 0.5, 0.0, 1.0, 0.5, 1.0, 0.0, 0.5, 1.0, -0.5, 0.8];
/// Ticks before it is measured, and measured ones.
const WARM: u32 = 64 * 30;
const MEASURED: u32 = 64 * 120;

struct Counted;
static ASKED: AtomicU64 = AtomicU64::new(0);

// SAFETY: the system's own, counted.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ASKED.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        unsafe { System.dealloc(at, layout) }
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ASKED.fetch_add(1, Relaxed);
        unsafe { System.realloc(at, layout, size) }
    }
}

#[global_allocator]
static ALL: Counted = Counted;

/// Microseconds it took, how often it asked for memory, and what it made.
fn timed<T>(f: impl FnOnce() -> T) -> (f64, u64, T) {
    let (began, asked) = (Instant::now(), ASKED.load(Relaxed));
    let made = f();
    (began.elapsed().as_secs_f64() * 1e6, ASKED.load(Relaxed) - asked, made)
}

/// The median, the 99.9th of a hundred, and the worst.
fn of(mut all: Vec<f64>) -> String {
    all.sort_by(f64::total_cmp);
    let at = |part: f64| all[((all.len() - 1) as f64 * part) as usize];
    format!("{:6.1} {:6.1} {:6.1}", at(0.5), at(0.999), at(1.0))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let maps = if args.is_empty() { MAPS.to_vec() } else { args.iter().map(String::as_str).collect() };
    println!("{:14} {:>20} {:>6} | {:>20} | {:>20} |", "", "the ground, ms", "hill", "a bot's tick, µs", "all 15, µs");
    println!(
        "{:14} {:>20} {:>6} | {:>20} | {:>20} | asked for memory",
        "", "median, worst", "", "median 99.9% worst", "median 99.9% worst"
    );
    for id in maps {
        let arena = arena(id);
        let mut builds: Vec<f64> = (0..9).map(|_| timed(|| Nav::new(&arena)).0 / 1e3).collect();
        builds.sort_by(f64::total_cmp);
        let nav = Nav::new(&arena);
        let hill = timed(|| HillWays::new(&arena, &nav)).0 / 1e3;
        let mut dice = Dice::new(5);
        let chance = &mut || dice.roll();
        let mut squad = Squad::new(&World::new(&arena, &nav, 0.0), &LEVELS, arena.spawn, chance);
        let mut memory = Memory::default();
        let (mut ones, mut ticks) = (Vec::with_capacity(200_000), Vec::with_capacity(20_000));
        let (mut asked, mut asking) = (0, 0);
        for t in 0..WARM + MEASURED {
            memory.step(TICK_DT);
            let world = World::new(&arena, &nav, f64::from(t) * TICK_DT * 1000.0);
            // The player stands about, and nobody can hit them.
            let me = Some(Target { id: PLAYER, pos: arena.spawn, team: None, invuln: true });
            if t >= WARM && t % 2 == 0 {
                // One by one: a copy each of a few of them, asked the same.
                let all = squad.bots.iter().filter(|b| b.alive);
                let seen: Vec<Target> = all
                    .map(|b| Target { id: b.brain.id, pos: b.brain.pos, team: None, invuln: false })
                    .chain(me)
                    .collect();
                for i in 0..5 {
                    let b = &squad.bots[(t as usize / 2 * 5 + i) % LEVELS.len()];
                    if b.alive {
                        let mut copy = b.brain.clone();
                        ones.push(timed(|| copy.tick(TICK_DT, &world, &seen, None, chance)).0);
                    }
                }
            }
            let (took, n, ()) = timed(|| {
                squad.tick(TICK_DT, &world, me, false, &mut memory, None, chance);
                for i in 0..squad.fired.len() {
                    squad.resolve(squad.fired[i], &world, me, true, &mut memory, chance);
                }
            });
            if t >= WARM {
                ticks.push(took);
                asked += n;
                asking += u32::from(n > 0);
            }
        }
        println!(
            "{id:14} {:>12.1}, {:>6.1} {hill:>6.1} | {} | {} | {asked} times in {asking} of {MEASURED} ticks",
            builds[4],
            builds[8],
            of(ones),
            of(ticks),
        );
    }
}
