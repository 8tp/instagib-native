//! The last second of snapshots, and where everybody was at a moment in it.

use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};

use crate::codec::{Row, State};

const KEEP: f64 = 1200.0;
/// When nothing arrives, people go on as they went for this long, and then stand.
const GUESS: f64 = 120.0;

#[derive(Debug, Default)]
pub struct Past {
    states: VecDeque<State>,
}

impl Past {
    /// False for one that came too late to say anything new.
    pub fn push(&mut self, state: State) -> bool {
        if self.states.back().is_some_and(|last| state.t <= last.t) {
            return false;
        }
        let since = state.t - KEEP;
        self.states.push_back(state);
        while self.states.len() > 2 && self.states[0].t < since {
            self.states.pop_front();
        }
        true
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }

    pub fn newest(&self) -> Option<&State> {
        self.states.back()
    }

    /// Nothing is known of that moment yet: people are drawn where they might be.
    pub fn guesses(&self, t: f64) -> bool {
        self.states.back().is_none_or(|last| t > last.t)
    }

    /// Everybody at `t`, into a list that is used again.
    pub fn at(&self, t: f64, out: &mut Vec<Row>) {
        out.clear();
        let Some(newest) = self.states.back() else { return };
        let count = self.states.len();
        let (older, newer, share) = if t > newest.t && count >= 2 {
            let before = &self.states[count - 2];
            let span = newest.t - before.t;
            (before, newest, 1.0 + (t - newest.t).min(GUESS) / span)
        } else {
            let at = self.states.iter().rposition(|s| s.t <= t);
            let older = &self.states[at.unwrap_or(0)];
            let newer = at.and_then(|at| self.states.get(at + 1)).unwrap_or(older);
            let span = newer.t - older.t;
            (older, newer, if span > 0.0 { ((t - older.t) / span).clamp(0.0, 1.0) } else { 0.0 })
        };
        for b in &newer.players {
            let Some(a) = older.players.iter().find(|a| a.id == b.id) else {
                out.push(*b);
                continue;
            };
            let between = |a: f64, b: f64, k: f64| a + (b - a) * k;
            // A guess about where a head turns is worse than none.
            let turn = share.min(1.0);
            out.push(Row {
                pos: std::array::from_fn(|i| between(a.pos[i], b.pos[i], share)),
                yaw: a.yaw + ((b.yaw - a.yaw + PI).rem_euclid(TAU) - PI) * turn,
                pitch: between(a.pitch, b.pitch, turn),
                ..*b
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Id;

    fn state(t: f64, x: f64, yaw: f64) -> State {
        let row = Row {
            id: Id::new(b"them").unwrap(),
            pos: [x, 0.0, 0.0],
            yaw,
            pitch: 0.0,
            frags: 0,
            deaths: 0,
            safe_ms: 0,
            ping: 0,
        };
        State { t, resume_at: 0.0, players: vec![row] }
    }

    fn at(past: &Past, t: f64) -> (f64, f64) {
        let mut out = Vec::new();
        past.at(t, &mut out);
        (out[0].pos[0], out[0].yaw)
    }

    #[test]
    fn people_are_between_snapshots_and_a_little_beyond() {
        let mut past = Past::default();
        assert!(past.push(state(1000.0, 1.0, 3.1)));
        assert!(past.push(state(1020.0, 2.0, -3.1)));
        assert!(!past.push(state(1010.0, 9.0, 0.0)), "too late");
        assert_eq!(at(&past, 900.0).0, 1.0);
        assert_eq!(at(&past, 1010.0).0, 1.5);
        // The short way round.
        assert!((at(&past, 1010.0).1 - PI).abs() < 1e-9);
        assert!(!past.guesses(1020.0) && past.guesses(1020.5));
        assert_eq!(at(&past, 1040.0).0, 3.0);
        assert_eq!(at(&past, 9000.0).0, 1.0 + 1.0 + GUESS / 20.0, "and no further");
    }
}
