//! The number of our coins while something is opened: it waits for the server, then runs.
//! `CoinCounter` and `Rolling` of `src/juice`.

use aim_ui::prelude::*;

/// Seconds a run takes.
const RUN: f64 = 0.34;

#[derive(Default)]
pub struct Count {
    /// None: whatever the server says.
    held: Option<u64>,
    shown: u64,
    from: u64,
    to: u64,
    since: f64,
    /// The middle of the coin in front of it, as it was last drawn.
    pub at: Vec2,
}

impl Count {
    /// From now on it stays as it is, until something is paid or it is let go.
    pub fn hold(&mut self) {
        self.held = Some(self.to);
    }

    /// The server took so many.
    pub fn spend(&mut self, n: u64) {
        self.held = self.held.map(|h| h.saturating_sub(n));
    }

    /// Everything has been seen: what the server says counts again.
    pub fn free(&mut self) {
        self.held = None;
    }

    /// What to show now. None: nobody knows.
    pub fn now(&mut self, known: Option<u64>, now: f64, calm: bool) -> Option<u64> {
        let to = self.held.or(known)?;
        if to != self.to {
            let first = self.since == 0.0;
            (self.from, self.to, self.since) = (if first { to } else { self.shown }, to, now);
        }
        let k = if calm { 1.0 } else { ((now - self.since) / RUN).clamp(0.0, 1.0) };
        let eased = 1.0 - (1.0 - k) * (1.0 - k);
        self.shown = (self.from as f64 + (self.to as f64 - self.from as f64) * eased).round() as u64;
        Some(self.shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_moves_before_the_server_said_so() {
        let mut c = Count::default();
        assert_eq!(c.now(None, 0.5, false), None);
        assert_eq!(c.now(Some(900), 1.0, false), Some(900));
        c.hold();
        // The page already knows the new balance, with a gift in it that is not told yet.
        assert_eq!(c.now(Some(810), 2.0, false), Some(900));
        c.spend(100);
        assert_eq!(c.now(Some(810), 3.0, false), Some(900));
        let half = c.now(Some(810), 3.1, false).unwrap();
        assert!(half < 900 && half > 800);
        assert_eq!(c.now(Some(810), 3.5, false), Some(800));
        c.free();
        _ = c.now(Some(810), 4.0, false);
        assert_eq!(c.now(Some(810), 5.0, false), Some(810));
    }
}
