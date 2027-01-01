//! The show of a case battle as a function of the server's clock: what is to be seen at any moment. The
//! page, the cases in the lot and the sounds all go by it, so they fit together, and whoever comes later
//! sees the same. Everything is in milliseconds.

use crate::tables::tables;

/// From the moment a round is known: both reels have stopped, and both things are out. Before it: the
/// case leaves the sky, lies on the ground, rattles, its latch springs open, and it bursts, and what
/// could have been in it turns around its owner.
pub const FALL: f64 = 3850.0;
pub const LAND: f64 = 3200.0;
pub const RATTLE: f64 = 2900.0;
pub const UNLATCH: f64 = 2740.0;
pub const SPINS: f64 = 2600.0;
/// After it: the sum has the thing in it, and so long it floats before its owner.
pub const COUNTS: f64 = 260.0;
pub const KEEPS: f64 = 1300.0;
/// After the last one: who has won, everything flies to them, and the first of it is there.
pub const CALL: f64 = 1500.0;
pub const TAKES: f64 = 1900.0;
pub const ARRIVES: f64 = 2600.0;

pub fn known_at(start: f64, n: u32) -> f64 {
    let t = &tables().battle;
    start + t.first_ms + f64::from(n) * t.round_ms
}

/// How many rounds have begun to turn: what is on their cards may be told.
pub fn spun_at(start: f64, rounds: u32, clock: f64) -> u32 {
    past(clock - known_at(start, 0), -SPINS, rounds)
}

/// Rounds that have come `off` past the moment they are known.
fn past(since: f64, off: f64, rounds: u32) -> u32 {
    (((since - off) / tables().battle.round_ms).floor() + 1.0).clamp(0.0, f64::from(rounds)) as u32
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// The one that is on: its reels turn, or its things are looked at.
    pub round: u32,
    /// Since it is known; less than 0: still to come.
    pub t: f64,
    /// Rounds whose cases have come. They fall while the things of the last one float.
    pub fell: u32,
    /// Rounds that are known, and that are in the sums.
    pub known: u32,
    pub counted: u32,
    /// Who won is said, everything goes to them, and is there.
    pub called: bool,
    pub takes: bool,
    pub arrives: bool,
    /// Since the last one is known.
    pub end: f64,
}

pub fn beat_at(start: f64, rounds: u32, clock: f64) -> Beat {
    let since = clock - known_at(start, 0);
    let past = |off: f64| past(since, off, rounds);
    let round = past(KEEPS).min(rounds - 1);
    let end = clock - known_at(start, rounds - 1);
    Beat {
        round,
        t: clock - known_at(start, round),
        fell: past(-FALL),
        known: past(0.0),
        counted: past(COUNTS),
        called: end >= CALL,
        takes: end >= TAKES,
        arrives: end >= ARRIVES,
        end,
    }
}

impl Beat {
    /// The cards, and then the thing, are before the names over their heads.
    pub fn covers_names(&self) -> bool {
        self.t > -SPINS && self.t < KEEPS
    }

    /// What the angle of our own picture is multiplied with: closer while the reels turn, back when it
    /// is known, and once more when everything arrives.
    pub fn push(&self) -> f64 {
        let kick = |ms: f64| if ms < 0.0 { 0.0 } else { (ms / 60.0).min(1.0) * (-ms / 170.0).exp() };
        let k = ((self.t + SPINS) / SPINS).clamp(0.0, 1.0);
        let near = if self.t < 0.0 { k * k * (3.0 - 2.0 * k) } else { (-self.t / 90.0).exp() };
        1.0 - 0.07 * near + 0.035 * if self.arrives { kick(self.end - ARRIVES) } else { kick(self.t) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Fall,
    Spin,
    Known,
    Count,
    Lift,
    Call,
    Take,
    Arrive,
}

/// A moment something happens at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub at: f64,
    pub what: What,
    pub round: u32,
}

/// All of them, in order.
pub fn cues_of(start: f64, rounds: u32) -> Vec<Cue> {
    let mut all = Vec::with_capacity(rounds as usize * 5 + 3);
    let mut add = |at: f64, what: What, round: u32| all.push(Cue { at, what, round });
    for round in 0..rounds {
        let at = known_at(start, round);
        add(at - FALL, What::Fall, round);
        add(at - SPINS, What::Spin, round);
        add(at, What::Known, round);
        add(at + COUNTS, What::Count, round);
        if round + 1 < rounds {
            add(at + KEEPS, What::Lift, round);
        }
    }
    let last = known_at(start, rounds - 1);
    add(last + CALL, What::Call, rounds - 1);
    add(last + TAKES, What::Take, rounds - 1);
    add(last + ARRIVES, What::Arrive, rounds - 1);
    all.sort_by(|a, b| a.at.total_cmp(&b.at));
    all
}
