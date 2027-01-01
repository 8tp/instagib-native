//! What the mouse and the queue are doing, measured where the game reads.
//! Everything here has a fixed size: it is written in the hot path.

use std::sync::atomic::{AtomicU64, Ordering};

use aim_rt::histogram::Histogram;

use crate::poll::{EVERY_REPORT, Pace, PollWatch, Polling};

const SECOND: u64 = 1_000_000_000;
/// A longer gap means the hand stopped, not that the mouse is slow.
const IDLE: u64 = 20_000_000;
/// Steps in the spread of intervals, from 0 to twice the usual one.
pub const BINS: usize = 24;
/// Reports remembered one by one: 40 ms at 8 kHz.
const LAST: usize = 320;

/// The last full second of input. Times are nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveStats {
    pub reports_per_s: u32,
    /// Between motion reports while the mouse was moving.
    pub interval_p50: u64,
    pub interval_p99: u64,
    /// From a report's stamp to the game reading it.
    pub delay_p50: u64,
    pub delay_p99: u64,
    /// Reports summed into another since the start because the game was stuck.
    pub coalesced: u64,
    /// How many reports came after each interval, in steps from 0 to twice
    /// the usual one. Empty until the usual one is known.
    pub spread: [u32; BINS],
}

#[derive(Clone, Copy, Default)]
struct Moved {
    t: u64,
    by: [f32; 2],
}

pub struct Stats {
    since: u64,
    last_t: u64,
    intervals: Histogram,
    delays: Histogram,
    /// The interval the bins are drawn around.
    usual: u64,
    bins: [u32; BINS],
    last: [Moved; LAST],
    /// Reports so far; the newest is at `(count - 1) % LAST`.
    count: usize,
    turned: [f64; 2],
    live: LiveStats,
    polls: PollWatch,
    rate: Option<Polling>,
}

impl Default for Stats {
    fn default() -> Stats {
        Stats {
            since: 0,
            last_t: 0,
            intervals: Histogram::default(),
            delays: Histogram::default(),
            usual: 0,
            bins: [0; BINS],
            last: [Moved::default(); LAST],
            count: 0,
            turned: [0.0; 2],
            live: LiveStats::default(),
            polls: PollWatch::rolling(),
            rate: None,
        }
    }
}

impl Stats {
    #[inline]
    pub(crate) fn motion(&mut self, t: u64, now: u64, by: [f32; 2], mouse: u8) {
        let gap = t.saturating_sub(self.last_t);
        if gap < IDLE {
            self.intervals.record(gap);
            if self.usual > 0 {
                let bin = (gap * BINS as u64 / (2 * self.usual)) as usize;
                self.bins[bin.min(BINS - 1)] += 1;
            }
        }
        self.last_t = t;
        self.polls.motion(t, by, mouse);
        self.delays.record(now.saturating_sub(t));
        self.last[self.count % LAST] = Moved { t, by };
        self.count += 1;
        self.count_turn(by);
    }

    /// Motion that lost its timing still counts as motion.
    pub(crate) fn count_turn(&mut self, by: [f32; 2]) {
        self.turned = [
            self.turned[0] + f64::from(by[0]),
            self.turned[1] + f64::from(by[1]),
        ];
    }

    /// Publish the window once it is a second old.
    #[inline]
    pub(crate) fn roll(&mut self, now: u64, coalesced: &AtomicU64) {
        let age = now.saturating_sub(self.since);
        if age < SECOND {
            return;
        }
        self.live = LiveStats {
            reports_per_s: (self.delays.count() as f64 * SECOND as f64 / age as f64).round() as u32,
            interval_p50: self.intervals.quantile(0.5),
            interval_p99: self.intervals.quantile(0.99),
            delay_p50: self.delays.quantile(0.5),
            delay_p99: self.delays.quantile(0.99),
            coalesced: coalesced.load(Ordering::Relaxed),
            spread: self.bins,
        };
        self.usual = if self.intervals.count() > 0 {
            self.live.interval_p50
        } else {
            self.usual
        };
        self.bins = [0; BINS];
        self.intervals.clear();
        self.delays.clear();
        self.since = now;
        self.see_rate();
    }

    fn see_rate(&mut self) {
        self.rate = self.polls.result(EVERY_REPORT).or(self.rate);
    }

    /// Reports per second the mouse is set to, once the hand has shown it. It
    /// stays until another one is shown.
    pub fn rate(&self) -> Option<Polling> {
        self.rate
    }

    /// How the reports came in the last two seconds of quick movement.
    pub fn pace(&self) -> Option<Pace> {
        self.polls.pace()
    }

    pub fn live(&self) -> &LiveStats {
        &self.live
    }

    /// Every count since the start, across and down.
    pub fn turned(&self) -> [f64; 2] {
        self.turned
    }

    /// Counts of each report after `since`, the oldest first.
    pub fn trail(&self, since: u64) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.newest(LAST).filter(move |m| m.t > since).map(|m| m.by)
    }

    /// The last `n` intervals between reports in nanoseconds, the oldest
    /// first, without the pauses of the hand.
    pub fn recent(&self, n: usize) -> impl Iterator<Item = u64> + '_ {
        let last = self.newest(n + 1);
        last.zip(self.newest(n + 1).skip(1))
            .map(|(a, b)| b.t.saturating_sub(a.t))
            .filter(|gap| *gap < IDLE)
    }

    fn newest(&self, n: usize) -> impl Iterator<Item = &Moved> + '_ {
        let n = n.min(LAST).min(self.count);
        (self.count - n..self.count).map(|i| &self.last[i % LAST])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_mouse_reads_as_its_rate() {
        let mut s = Stats::default();
        let none = AtomicU64::new(0);
        s.roll(SECOND, &none);
        // The bins need one full second to know what is usual.
        for i in 0..3000u64 {
            let t = SECOND + i * 1_000_000;
            s.motion(t, t + 50_000, [2.0, -1.0], 0);
            s.roll(t + 50_000, &none);
        }
        let live = s.live();
        assert!(live.reports_per_s.abs_diff(1000) <= 1, "{live:?}");
        assert!(live.interval_p50.abs_diff(1_000_000) < 30_000, "{live:?}");
        assert!(live.delay_p99.abs_diff(50_000) < 2_000, "{live:?}");
        assert!(
            live.spread[11] + live.spread[12] >= 990,
            "all in the middle: {live:?}"
        );
        assert_eq!(s.turned(), [6000.0, -3000.0]);
        assert_eq!(s.recent(8).collect::<Vec<_>>(), [1_000_000; 8]);
        let newest = SECOND + 2999 * 1_000_000;
        assert_eq!(
            s.trail(newest - 40_000_000).collect::<Vec<_>>(),
            [[2.0, -1.0]; 40]
        );
    }

    /// Four counts in every report, or one count in every fourth.
    fn moved(s: &mut Stats, from: u64, gentle: bool) {
        for i in (0..32_000u64).filter(|i| !gentle || i % 4 == 0) {
            let t = from + i * 125_000;
            s.motion(t, t, if gentle { [1.0, 0.0] } else { [4.0, 0.0] }, 0);
            s.roll(t, &AtomicU64::new(0));
        }
    }

    #[test]
    fn a_gentle_hand_does_not_make_a_slow_mouse() {
        let mut s = Stats::default();
        moved(&mut s, SECOND, true);
        assert_eq!((s.live().reports_per_s, s.rate()), (2000, None));
        moved(&mut s, 6 * SECOND, false);
        let sure = Some(Polling {
            hz: 8000,
            more: !EVERY_REPORT,
        });
        assert_eq!(s.rate(), sure);
        moved(&mut s, 12 * SECOND, true);
        assert_eq!(s.rate(), sure, "it is still that mouse");
    }

    #[test]
    fn nothing_yet_is_nothing() {
        let s = Stats::default();
        assert_eq!((s.recent(8).count(), s.trail(0).count()), (0, 0));
    }
}
