//! `src/game/water/tide.ts`: how high the pool stands at a given moment of the match.
//!
//! One function of the match clock (milliseconds since the match went live, on the server's clock
//! online), so the server, every client, the bots and a replay get the same height for the same tick.

use crate::maths::{max, min};

/// Heights in metres and one cycle in seconds, in its order. A match opens at high tide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TideSpec {
    pub low: f64,
    pub high: f64,
    pub high_hold: f64,
    pub drain: f64,
    pub low_hold: f64,
    pub rise: f64,
    /// The last seconds of low tide, when the pumps spin up.
    pub warn: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    High,
    Drain,
    Low,
    Warn,
    Rise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tide {
    /// The height of the surface.
    pub level: f64,
    pub phase: Phase,
    /// Metres a second, upward.
    pub rate: f64,
    /// 0 to 1 through the phase.
    pub t: f64,
}

/// Slow start, steady middle, slow stop: the middle 70 % runs at one speed, so the water line is easy
/// to judge while it moves.
const EASE: f64 = 0.15;
const PEAK: f64 = 1.0 / (1.0 - EASE);

fn ease(u: f64) -> f64 {
    if u <= 0.0 {
        0.0
    } else if u >= 1.0 {
        1.0
    } else if u < EASE {
        (PEAK * u * u) / (2.0 * EASE)
    } else if u > 1.0 - EASE {
        1.0 - (PEAK * (1.0 - u) * (1.0 - u)) / (2.0 * EASE)
    } else {
        PEAK * (u - EASE / 2.0)
    }
}

fn ease_rate(u: f64) -> f64 {
    if u <= 0.0 || u >= 1.0 { 0.0 } else { PEAK * min(min(1.0, u / EASE), (1.0 - u) / EASE) }
}

impl TideSpec {
    pub fn cycle(&self) -> f64 {
        self.high_hold + self.drain + self.low_hold + self.rise
    }

    pub fn at(&self, match_ms: f64) -> Tide {
        let mut t = if match_ms.is_finite() { max(0.0, match_ms) / 1000.0 } else { 0.0 };
        t %= self.cycle();
        let span = self.high - self.low;
        if t < self.high_hold {
            return Tide { level: self.high, phase: Phase::High, rate: 0.0, t: t / self.high_hold };
        }
        t -= self.high_hold;
        if t < self.drain {
            let u = t / self.drain;
            let (level, rate) = (self.high - span * ease(u), (-span * ease_rate(u)) / self.drain);
            return Tide { level, phase: Phase::Drain, rate, t: u };
        }
        t -= self.drain;
        if t < self.low_hold {
            let calm = self.low_hold - self.warn;
            return if t < calm {
                Tide { level: self.low, phase: Phase::Low, rate: 0.0, t: t / calm }
            } else {
                Tide { level: self.low, phase: Phase::Warn, rate: 0.0, t: (t - calm) / self.warn }
            };
        }
        t -= self.low_hold;
        let u = min(1.0, t / self.rise);
        let (level, rate) = (self.low + span * ease(u), (span * ease_rate(u)) / self.rise);
        Tide { level, phase: Phase::Rise, rate, t: u }
    }

    /// Seconds since the surface last stood above `y`, 0 while it does, at most `most`: the wet band
    /// the water leaves on the tiles.
    pub fn since_wet(&self, match_ms: f64, y: f64, most: f64) -> f64 {
        let mut back = 0.0;
        while back <= most * 1000.0 {
            let at = match_ms - back;
            if at < 0.0 {
                return if self.high >= y { back / 1000.0 } else { most };
            }
            if self.at(at).level >= y {
                return back / 1000.0;
            }
            back += 250.0;
        }
        most
    }
}
