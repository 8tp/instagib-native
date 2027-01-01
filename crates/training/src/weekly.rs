//! `src/game/training/weekly.ts`: the same drill on the same seed for everybody, from Monday to Monday
//! (UTC). Which one it is follows from the week's number alone.

use ig_sim::maths::{min, round};

use crate::tables::{Drill, Rule, Turn, medal, tables};

const DAY: f64 = 86_400_000.0;
/// Monday the 5th of January 1970, in the milliseconds of every clock here.
const FIRST_MONDAY: f64 = 4.0 * DAY;
pub const WEEK: f64 = 7.0 * DAY;

pub fn week_of(now: f64) -> i64 {
    ((now - FIRST_MONDAY) / WEEK).floor() as i64
}

pub fn week_start(week: i64) -> f64 {
    FIRST_MONDAY + week as f64 * WEEK
}

#[derive(Clone, Copy, Debug)]
pub struct Weekly {
    pub week: i64,
    pub seed: u32,
    /// Which of the seven.
    pub turn: &'static Turn,
}

impl PartialEq for Weekly {
    fn eq(&self, other: &Weekly) -> bool {
        self.week == other.week
    }
}

impl Weekly {
    pub fn of(week: i64) -> Weekly {
        // Nobody plays in any other, and what comes from a file or the server may be anything.
        let week = week.clamp(0, 1_000_000);
        let w = &tables().weekly;
        let at = (week - w.first).rem_euclid(w.turn.len() as i64) as usize;
        // Not every seed is fair: how many are passed over.
        let digit = usize::try_from(week - w.first).ok().and_then(|i| w.passed.as_bytes().get(i));
        let passed = digit.map_or(0, |d| i64::from(d - b'0'));
        let seed = ((week * 10 + passed + 1) as u32).wrapping_mul(0x9e37_79b1);
        Weekly { week, seed, turn: &w.turn[at] }
    }

    /// As the server calls it: "nomiss".
    pub fn id(&self) -> &'static str {
        &self.turn.id
    }

    pub fn drill(&self) -> Drill {
        self.turn.drill
    }

    pub fn rule(&self) -> Option<Rule> {
        self.turn.rule
    }

    /// Less is better: seconds.
    pub fn is_timed(&self) -> bool {
        self.turn.drill.is_timed()
    }

    pub fn medal(&self, score: f64) -> u8 {
        medal(&self.turn.limits, score, self.is_timed())
    }

    /// One number to put runs in order, more is better: hits, then the time a hit took; bots beaten, then
    /// the time it took; on the course the time alone.
    pub fn points(&self, score: u32, t: f64, per_hit: Option<f64>) -> i64 {
        if self.is_timed() {
            return -(round(t * 1000.0) as i64);
        }
        let time = if self.turn.rule == Some(Rule::Climb) { t * 100.0 } else { per_hit.unwrap_or(99.0) * 1000.0 };
        i64::from(score) * 100_000 - min(99_999.0, round(time)) as i64
    }
}
