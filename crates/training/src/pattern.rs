//! `src/game/training/pattern.ts`: do the misses agree on something? One word if they do, nothing if they
//! don't: everybody misses to all sides, and a word for that would teach the wrong thing.

use ig_sim::constants::{HEADSHOT, PLAYER_HEIGHT, PLAYER_RADIUS};
use ig_sim::maths::hypot;

use crate::session::ShotMark;
use crate::tables::Drill;

/// Where most of them lie: the middle and half the width, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    /// Late and early: behind or ahead of a robot that runs. Short and far: a flick to one that stands,
    /// stopped before it or went past it. Then high and low.
    pub word: &'static str,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

/// How likely as many on one side may be by pure luck.
const CHANCE: f64 = 0.025;

/// The chance of at least k heads in n throws of a coin.
fn luck(k: usize, n: usize) -> f64 {
    let (mut sum, mut c) = (0.0, 1.0);
    for i in 0..=n {
        if i >= k {
            sum += c;
        }
        c = (c * (n - i) as f64) / (i + 1) as f64;
    }
    sum / 2f64.powi(n as i32)
}

pub fn pattern(drill: Drill, marks: &[ShotMark]) -> Option<Pattern> {
    let floor = if drill == Drill::Heads { PLAYER_HEIGHT * HEADSHOT } else { 0.0 };
    let stands = matches!(drill, Drill::Flick | Drill::Doors | Drill::Behind);
    let word = |m: &ShotMark| {
        let side = m.x.abs() - PLAYER_RADIUS;
        let high = m.y > PLAYER_HEIGHT;
        let up = if high { m.y - PLAYER_HEIGHT } else { floor - m.y };
        match (up > side, m.x < 0.0) {
            (true, _) if high => "high",
            (true, _) => "low",
            (_, true) if stands => "short",
            (_, true) => "late",
            (_, false) if stands => "far",
            (_, false) => "early",
        }
    };
    // In the order in which each word first came, for of two as many the first counts.
    let mut by: Vec<(&'static str, Vec<&ShotMark>)> = Vec::new();
    for m in marks.iter().filter(|m| !m.hit && !m.wall) {
        let w = word(m);
        match by.iter_mut().find(|b| b.0 == w) {
            Some(b) => b.1.push(m),
            None => by.push((w, vec![m])),
        }
    }
    let all: usize = by.iter().map(|b| b.1.len()).sum();
    by.sort_by_key(|b| std::cmp::Reverse(b.1.len()));
    let (word, top) = by.into_iter().next().filter(|b| luck(b.1.len(), all) <= CHANCE)?;
    let middle = |of: &dyn Fn(&ShotMark) -> f64| {
        let mut v: Vec<f64> = top.iter().map(|m| of(m)).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() >> 1]
    };
    let (x, y) = (middle(&|m| m.x), middle(&|m| m.y));
    let wide = middle(&|m| hypot(m.x - x, m.y - y));
    Some(Pattern { word, x, y, r: (1.4 * wide).clamp(0.35, 1.1) })
}
