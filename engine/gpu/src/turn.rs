//! Whose turn it is to pace frames that nothing holds back: the driver's or our own limiter's.
//! It is settled before a run and stays so until the run is over.

/// Frames a second from which we do it. NVIDIA's lets 1,250 through at most, though we ask for no
/// limit, where the same card draws 2,800 with ours (RTX 4090, driver 621.47).
const OURS_FROM: f64 = 1_000.0;
/// So much is watched before it is settled, in nanoseconds.
const ENOUGH: u64 = 500_000_000;
/// Longer than this is a gap between frames and says nothing of the card.
const GAP: u64 = 100_000_000;

#[derive(Default)]
pub(crate) struct Turn {
    ours: bool,
    settled: bool,
    /// For measurements: the driver does it whatever the numbers say.
    drivers: bool,
    in_run: bool,
    last: u64,
    frames: u64,
    ns: u64,
}

impl Turn {
    pub fn is_ours(&self) -> bool {
        self.ours && !self.drivers
    }

    pub fn always_drivers(&mut self, always: bool) {
        self.drivers = always;
    }

    /// The next run may change it, by the frames since it was settled last.
    pub fn new_run(&mut self) {
        (self.settled, self.in_run) = (false, false);
        self.settle();
    }

    pub fn in_run(&mut self, on: bool) {
        self.in_run = on;
    }

    /// Frames have another limit now: what was seen until here does not count.
    pub fn forget(&mut self) {
        (self.settled, self.last, self.frames, self.ns) = (false, 0, 0, 0);
    }

    /// A frame began. `free` when nobody held it back.
    pub fn frame(&mut self, started: u64, free: bool) {
        let gap = started.saturating_sub(self.last);
        if free && self.last > 0 && gap < GAP {
            self.frames += 1;
            self.ns += gap;
        }
        self.last = if free { started } else { 0 };
        self.settle();
    }

    fn settle(&mut self) {
        if self.settled || self.in_run || self.ns < ENOUGH {
            return;
        }
        self.ours = self.frames as f64 * 1e9 / self.ns as f64 > OURS_FROM;
        (self.settled, self.frames, self.ns) = (true, 0, 0);
    }
}

/// A second of frames at this rate.
#[cfg(test)]
pub(crate) fn second(turn: &mut Turn, rate: u64) {
    let from = turn.last.max(1);
    (1..=rate).for_each(|i| turn.frame(from + i * 1_000_000_000 / rate, true));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_card_is_ours_and_a_busy_one_the_drivers() {
        for (rate, ours) in [(1_250, true), (2_800, true), (990, false), (240, false)] {
            let mut turn = Turn::default();
            second(&mut turn, rate);
            assert_eq!(turn.is_ours(), ours, "{rate}");
        }
    }

    #[test]
    fn it_changes_between_two_runs_and_never_in_one() {
        let mut turn = Turn::default();
        turn.new_run();
        second(&mut turn, 2_000);
        turn.in_run(true);
        second(&mut turn, 300);
        assert!(turn.is_ours(), "the run goes on as it began");
        turn.new_run();
        turn.in_run(true);
        assert!(!turn.is_ours(), "by the run before");
        second(&mut turn, 2_000);
        assert!(!turn.is_ours());
        turn.new_run();
        assert!(turn.is_ours());
    }

    #[test]
    fn frames_that_are_held_back_say_nothing() {
        let mut turn = Turn::default();
        second(&mut turn, 2_000);
        turn.new_run();
        (1..500).for_each(|i| turn.frame(2_000_000_000 + i * 10_000_000, false));
        let seen = turn.ns;
        turn.frame(8_000_000_000, true);
        turn.frame(9_000_000_000, true);
        assert_eq!(turn.ns, seen, "a gap is no frame");
    }

    #[test]
    fn a_run_that_starts_unsettled_stays_with_the_driver() {
        let mut turn = Turn::default();
        turn.new_run();
        turn.in_run(true);
        second(&mut turn, 2_000);
        assert!(!turn.is_ours());
        turn.forget();
        second(&mut turn, 2_000);
        assert!(!turn.is_ours(), "nor after another limit in its pause");
        turn.new_run();
        assert!(turn.is_ours());
    }
}
