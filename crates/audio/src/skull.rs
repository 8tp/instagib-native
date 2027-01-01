//! The head we hear with: what each ear gets of a sound, by where it comes from. The numbers are those
//! that come nearest to the head of the browser, which the exporter asked.

use std::f32::consts::{PI, TAU};

use serde::Deserialize;

/// Between the ears, in seconds.
const WIDE: f32 = 0.00065;
/// What is this near is as good as inside it, and has no side.
const INSIDE: f32 = 0.5;

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Skull {
    /// The lows under `hz` are so much more, and those under `cut` go, whatever the direction.
    pub more: f32,
    pub hz: f32,
    pub cut: f32,
    /// For each height of a sound, in degrees, and each direction, once round to the right from the
    /// front: how loud the left ear has it, and what it loses above. The right ear is its mirror.
    up: Vec<f32>,
    left: Vec<Vec<(f32, f32)>>,
}

/// What an ear gets of a sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ear {
    pub gain: f32,
    /// Samples it comes late.
    pub late: f32,
    /// How much of each new sample gets through at once; 1 is all of it.
    pub clear: f32,
}

/// The share of each new sample that a low pass of one step lets through.
pub(crate) fn clear(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz / rate).exp()
}

impl Skull {
    pub fn is_whole(&self) -> bool {
        let round = self.left.first().map_or(0, Vec::len);
        round > 1 && self.up.len() > 1 && self.up.len() == self.left.len() && self.left.iter().all(|l| l.len() == round)
    }

    fn at(&self, up: f32, round: f32) -> (f32, f32) {
        let Some(last) = self.up.len().checked_sub(2) else { return (1.0, 20_000.0) };
        let low = self.up.iter().rposition(|u| *u <= up).unwrap_or(0).min(last);
        let high = ((up - self.up[low]) / (self.up[low + 1] - self.up[low])).clamp(0.0, 1.0);
        let many = self.left[low].len();
        let way = (round / TAU).rem_euclid(1.0) * many as f32;
        let (from, part) = (way as usize % many, way.fract());
        let mix = |a: (f32, f32), b: (f32, f32), t: f32| (a.0 + (b.0 - a.0) * t, a.1 * (b.1 / a.1).powf(t));
        let on = |row: &[(f32, f32)]| mix(row[from], row[(from + 1) % many], part);
        mix(on(&self.left[low]), on(&self.left[low + 1]), high)
    }

    /// For something that lies there, seen from us: to the right, up and back.
    pub fn ears(&self, [right, up, back]: [f32; 3], rate: f32) -> [Ear; 2] {
        let way = (right * right + up * up + back * back).sqrt();
        let off = (way / INSIDE).min(1.0);
        let round = if way > 1e-3 { right.atan2(-back) } else { 0.0 };
        let high = if way > 1e-3 { (up / way).clamp(-1.0, 1.0).asin() * 180.0 / PI } else { 0.0 };
        let side = right / way.max(INSIDE);
        [(round, -side), (-round, side)].map(|(round, turned)| {
            let ((there, hz), (front, before)) = (self.at(high, round), self.at(0.0, 0.0));
            Ear {
                gain: front + (there - front) * off,
                // The ear behind the head hears it later.
                late: (-turned).max(0.0) * WIDE * rate,
                clear: clear(before + (hz - before) * off, rate),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_all_round_without_a_jump() {
        let row = |plus: f32| (0..24).map(|i| (1.0 + plus + (i as f32 * TAU / 24.0).sin() * 0.5, 2000.0)).collect();
        let head = Skull { up: vec![-30.0, 30.0], left: vec![row(0.0), row(0.2)], ..Skull::default() };
        assert!(head.is_whole());
        let mut before = head.ears([0.0, 0.0, -3.0], 48_000.0);
        for i in 1..=720 {
            let turn = i as f32 * PI / 360.0;
            let ears = head.ears([turn.sin() * 3.0, 0.0, -turn.cos() * 3.0], 48_000.0);
            for e in 0..2 {
                assert!((ears[e].gain - before[e].gain).abs() < 0.01, "{turn}");
                assert!((ears[e].late - before[e].late).abs() < 0.5, "{turn}");
            }
            before = ears;
        }
        let [left, right] = head.ears([3.0, 0.0, 0.0], 48_000.0);
        assert!((left.gain - 1.6).abs() < 1e-3 && (right.gain - 0.6).abs() < 1e-3, "{left:?} {right:?}");
        assert!(left.late > 30.0 && right.late == 0.0);
    }
}
