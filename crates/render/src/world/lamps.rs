//! `src/game/water/room-lights.ts`: the lamps of the yellow floor. About once in forty seconds one
//! block of them goes out, stays out for three and strikes again, and one tube never quite works.
//! All of it follows from the match clock, so everybody sees it at the same moment.
//!
//! The tubes go black but the room keeps seven tenths of its light, so that nobody hides in the dark.
//! Players, guns and rails are lit by lights of their own and stay as they are.

/// In milliseconds.
const EVERY: f64 = 40_000.0;
const FIRST: f64 = 9_000.0;
const SPREAD: f64 = 24_000.0;
const HOLD: f64 = 3_000.0;
const DOWN: f64 = 90.0;
const UP: f64 = 650.0;
const SOFTLY: f64 = 1_200.0;
/// What is left of the light.
const DARK: f64 = 0.7;
const DARK_SOFT: f64 = 0.85;

fn hash(n: u32, s: u32) -> f64 {
    let mut h = (n ^ 0x9e37_79b9).wrapping_mul(0x85eb_ca6b) ^ (s + 1).wrapping_mul(0xc2b2_ae35);
    h = (h ^ (h >> 13)).wrapping_mul(0x27d4_eb2d);
    f64::from(h ^ (h >> 16)) / 4_294_967_296.0
}

fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Which block of so many, and how bright it is: 1 as always.
pub fn block_at(match_ms: f64, blocks: usize, calm: bool) -> (usize, f64) {
    let ms = match_ms.max(0.0);
    let slot = (ms / EVERY).floor();
    let n = slot as u32;
    let block = (hash(n, 1) * blocks as f64) as usize % blocks.max(1);
    let t = ms - slot * EVERY - FIRST - hash(n, 2) * SPREAD;
    let bright = if t < 0.0 || t > HOLD + if calm { SOFTLY } else { UP } {
        1.0
    } else if calm {
        1.0 - (1.0 - DARK_SOFT) * ease(t / SOFTLY) * (1.0 - ease((t - HOLD) / SOFTLY))
    } else if t < HOLD {
        1.0 - (1.0 - DARK) * ease(t / DOWN)
    } else {
        // A glow in the tubes first, then all of it.
        let u = (t - HOLD) / UP;
        let caught = if u < 0.45 { 0.3 * ease(u / 0.12) } else { 0.3 + 0.7 * ease((u - 0.45) / 0.4) };
        DARK + (1.0 - DARK) * caught
    };
    (block, bright)
}

/// The bad tube: one shallow dip a second at most.
pub fn buzz_at(match_ms: f64, calm: bool) -> f64 {
    if calm {
        return 0.95;
    }
    let second = (match_ms.max(0.0) / 1000.0).floor();
    let n = second as u32;
    let t = match_ms - second * 1000.0 - 150.0 - hash(n, 4) * 600.0;
    if hash(n, 3) < 0.45 || !(0.0..=130.0).contains(&t) {
        return 1.0;
    }
    1.0 - 0.1 * (t / 130.0 * std::f64::consts::PI).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the web game's `lampsAt` and `buzzAt` with four blocks.
    #[test]
    fn they_go_out_when_the_web_games_do() {
        let out: Vec<(usize, usize)> = (0..3)
            .map(|slot| {
                let dark = |ms: &usize| block_at(*ms as f64, 4, false).1 < 0.999;
                let first = (slot * 40_000..(slot + 1) * 40_000).step_by(10).find(dark).expect("once in each");
                (block_at(first as f64, 4, false).0, first)
            })
            .collect();
        assert_eq!(out, [(1, 9_500), (0, 64_260), (3, 100_910)]);
        let (_, at) = out[0];
        let bright = |after: f64| block_at(at as f64 + after, 4, false).1;
        assert!((bright(1000.0) - 0.7).abs() < 1e-9 && bright(3700.0) == 1.0);
        assert!((buzz_at(1250.0, false) - 0.933_752_508).abs() < 1e-8 && buzz_at(1000.0, false) == 1.0);
        assert!((0..60_000).step_by(7).all(|ms| buzz_at(f64::from(ms), false) >= 0.9));
    }
}
