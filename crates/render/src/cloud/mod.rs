//! What hangs in the air around somebody: an unusual effect over their hat, the same around all of
//! them while they taunt, the light in their eyes on a streak, and the trail off their heels. The web
//! game's `fx/unusuals.ts`, `taunt-aura.ts`, `killstreak-eyes.ts` and `character/heel-trail.ts`.
//!
//! Each of them fills a [`Cloud`] with sprites and strips where they are in the world; `draw.rs` has
//! the graphics card's half. Numbers are as wide here as in the web game, so that both roll the same.

mod aura;
mod crown;
pub(crate) mod draw;
mod eyes;
mod heels;

use std::cell::Cell;
use std::sync::OnceLock;

use ig_pack::{Pack, Part};
use serde::Deserialize;

pub(crate) use aura::Aura;
pub(crate) use crown::Crown;
pub(crate) use eyes::{Eyes, FROM};
pub(crate) use heels::{HEEL, Heels};

pub(crate) type P3 = [f64; 3];

pub(crate) use std::f64::consts::{PI, TAU};
const GOLDEN: f64 = 0.6180339887;

/// The sprites, in the order of their sheet.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(from = "u8")]
#[repr(u8)]
pub(crate) enum Form {
    Glow,
    Dot,
    Star,
    Heart,
    Zero,
    One,
    Flame,
    Puff,
    Streak,
    Wisp,
    Diamond,
    Ring,
    Bubble,
    Petal,
    Snow,
    Planet,
}

impl From<u8> for Form {
    fn from(n: u8) -> Form {
        use Form::*;
        let all =
            [Glow, Dot, Star, Heart, Zero, One, Flame, Puff, Streak, Wisp, Diamond, Ring, Bubble, Petal, Snow, Planet];
        all[usize::from(n) % all.len()]
    }
}

/// One sprite, which always faces us.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spark {
    pub at: P3,
    pub color: P3,
    pub alpha: f64,
    /// Across, in metres.
    pub size: f64,
    pub cell: Form,
    pub turn: f64,
}

/// One point of a strip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Knot {
    pub at: P3,
    pub color: P3,
    pub wide: f64,
}

/// Strips of light, each a row of knots.
#[derive(Clone, Debug, Default)]
pub(crate) struct Strips {
    /// The most knots one has.
    most: usize,
    long: Vec<usize>,
    knots: Vec<Knot>,
}

impl Strips {
    pub fn new([strips, most]: [usize; 2]) -> Strips {
        let none = Knot { at: [0.0; 3], color: [0.0; 3], wide: 0.0 };
        Strips { most, long: vec![0; strips], knots: vec![none; strips * most] }
    }

    fn clear(&mut self) {
        self.long.fill(0);
    }

    /// One more at the end of a strip, if it has room.
    fn push(&mut self, strip: usize, at: P3, color: P3, wide: f64) {
        let long = &mut self.long[strip];
        if *long < self.most {
            self.knots[strip * self.most + *long] = Knot { at, color, wide };
            *long += 1;
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &[Knot]> {
        self.long.iter().enumerate().map(|(i, long)| &self.knots[i * self.most..][..*long])
    }
}

/// What there is to be drawn of an effect now.
#[derive(Clone, Debug, Default)]
pub(crate) struct Cloud {
    /// Behind the strips, and nothing shines through them.
    pub dark: Vec<Spark>,
    pub light: Vec<Spark>,
    pub strips: Strips,
}

impl Cloud {
    fn new(sparks: usize, strips: [usize; 2]) -> Cloud {
        Cloud { dark: Vec::new(), light: Vec::with_capacity(sparks), strips: Strips::new(strips) }
    }

    fn clear(&mut self) {
        self.dark.clear();
        self.light.clear();
        self.strips.clear();
    }

    /// What cannot be seen is left out.
    fn put(&mut self, at: P3, color: P3, alpha: f64, size: f64, cell: Form, turn: f64) {
        if alpha > 0.0 {
            self.light.push(Spark { at, color, alpha, size, cell, turn });
        }
    }
}

/// How an effect was seen in the last picture.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Seen {
    pub eye: P3,
    /// Pixels a metre covers there.
    pub metre: f64,
}

impl Seen {
    /// Before anybody has looked.
    const NEAR: Seen = Seen { eye: [0.0, 1.7, 5.0], metre: 300.0 };
}

/// How effects are wanted.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mood {
    pub calm: bool,
    /// On a slow machine.
    pub low: bool,
}

/// The web game's `Math.random`, with a beginning of its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dice(pub u32);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn mix3(a: P3, b: P3, t: f64) -> P3 {
    std::array::from_fn(|i| mix(a[i], b[i], t))
}

fn times(c: P3, k: f64) -> P3 {
    c.map(|v| v * k)
}

/// Any number for a number, always the same.
fn hash(n: f64) -> f64 {
    let s = (n * 127.1 + 311.7).sin() * 43758.5453;
    s - s.floor()
}

fn hsv(h: f64, s: f64, v: f64) -> P3 {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match i.rem_euclid(6.0) as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// A flash between two points. It strays from the line by `jag` metres, but not at its ends.
fn flash(out: &mut [P3], a: P3, b: P3, jag: f64, dice: &mut Dice) {
    let unit = |v: P3| {
        let long = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|c| c / if long == 0.0 { 1.0 } else { long })
    };
    let way: P3 = std::array::from_fn(|i| b[i] - a[i]);
    let [dx, dy, dz] = unit(way);
    let p = if dy.abs() > 0.9 { [1.0, 0.0, 0.0] } else { unit([-dz, 0.0, dx]) };
    let q = unit([dy * p[2] - dz * p[1], dz * p[0] - dx * p[2], dx * p[1] - dy * p[0]]);
    let (mut x, mut y) = (0.0, 0.0);
    let last = (out.len() - 1) as f64;
    for (i, to) in out.iter_mut().enumerate() {
        let t = i as f64 / last;
        x = x * 0.45 + (dice.roll() - 0.5) * 2.0;
        y = y * 0.45 + (dice.roll() - 0.5) * 2.0;
        let k = jag * (PI * t).sin();
        *to = std::array::from_fn(|c| a[c] + way[c] * t + (p[c] * x + q[c] * y) * k);
    }
}

#[derive(Debug, Deserialize)]
struct Fire {
    /// Hot, middling and cool.
    c: [f64; 9],
    scale: f64,
    tongue: f64,
    #[serde(rename = "waveK")]
    wave: f64,
}

#[derive(Debug, Deserialize)]
struct Orbits {
    speed: [f64; 3],
    radius: [f64; 3],
}

#[derive(Debug, Deserialize)]
pub(crate) struct Sheet {
    pub size: u32,
    pub white: Part,
    pub there: Part,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Head {
    crowns: Vec<crown::CrownHead>,
    eyes: Vec<eyes::Light>,
    fire: Fire,
    hearts: [P3; 3],
    orbits: Orbits,
    pub sheet: Sheet,
}

static PACK: &[u8] = include_bytes!("../../../../assets/looks/clouds.pack");

pub(crate) fn read() -> &'static Pack<Head> {
    static ALL: OnceLock<Pack<Head>> = OnceLock::new();
    // It is part of the program, and a test reads it.
    ALL.get_or_init(|| Pack::read(PACK).expect("the exporter writes it"))
}

/// An unusual effect by its id, "fx.storm".
pub fn effect(id: &str) -> Option<u8> {
    read().head.crowns.iter().position(|c| c.id == id).map(|i| i as u8)
}

/// What is in the eyes of somebody on a streak, by its id, "ks.flames".
pub fn in_eyes(id: &str) -> Option<u8> {
    read().head.eyes.iter().position(|e| e.id() == id).map(|i| i as u8)
}

/// Everything that hangs around one of them.
#[derive(Clone, Debug)]
pub(crate) struct Around {
    pub crown: Option<Box<Crown>>,
    pub aura: Option<Box<Aura>>,
    pub eyes: Option<Box<Eyes>>,
    pub heels: Heels,
    /// What the last picture says of the crown, if it was there.
    pub seen: Cell<Option<Seen>>,
    /// Somebody has seen it.
    pub met: bool,
    /// Pixels a metre covered around them.
    pub near: Cell<f64>,
}

impl Default for Around {
    fn default() -> Around {
        let (seen, near) = (Cell::new(None), Cell::new(200.0));
        Around { crown: None, aura: None, eyes: None, heels: Heels::default(), seen, met: false, near }
    }
}

#[cfg(test)]
mod tests;
