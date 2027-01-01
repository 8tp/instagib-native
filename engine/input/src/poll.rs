//! How often the mouse reports, worked out from the reports of a run.
//!
//! While the hand moves, reports are counted over a stretch at a time. A slow
//! hand must not look like a slow mouse: a mouse is silent when it has not moved
//! a whole count, so an 8000 Hz one pushed gently sends 2000 reports of one
//! count. A stretch with many of those says nothing. When the stretches do not
//! settle on a usual rate there is none: a wrong one tells players that their
//! mouse is broken.
//!
//! Two mice that move at once would read as one faster mouse. Only the busiest
//! is judged, and there is no rate while another sends its share.

/// Whether every report of the mouse reaches the game. macOS and the display
/// servers of Linux may join some on the way.
pub const EVERY_REPORT: bool = cfg!(windows);

const RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// How far off a usual rate still is that rate.
const NEAR: f64 = 0.12;

/// The usual rate this is, if it is one.
pub(crate) fn usual(hz: f64) -> Option<u32> {
    let near = |r: &u32| (hz / f64::from(*r) - 1.0).abs() <= NEAR;
    RATES.into_iter().find(near)
}
/// A longer silence: the hand stopped.
const PAUSE: u64 = 40_000_000;
/// A stretch is over with this many reports after this long, or after `LONG`.
const REPORTS: u32 = 64;
const SHORT: u64 = 20_000_000;
const LONG: u64 = 100_000_000;
/// One report in so many may be of a single count.
const THIN: u32 = 8;
/// Stretches that are enough, and the fewest that say anything.
const ENOUGH: usize = 60;
const FEWEST: usize = 8;
/// Stretches a rolling watch remembers: about two seconds.
const ROLLS: usize = 24;
/// One report in so many may be from another mouse.
const ALONE: u32 = 20;
/// Reports after which a rolling watch believes half of what it counted.
const HALVE: u32 = 4096;

/// Reports per second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Polling {
    pub hz: u32,
    /// At least that many.
    pub more: bool,
}

/// What the last stretches were like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    /// Reports per second in the best stretch but one: a read that was stuck
    /// can hand over a handful at one stroke.
    pub highest: u32,
    /// Nanoseconds between two reports, as a rule.
    pub gap: u64,
}

pub struct PollWatch {
    /// Reports per second of each stretch that counts. The oldest makes room
    /// in a rolling watch, and any other looks no further once it is full.
    rates: [f32; ENOUGH],
    known: usize,
    rolls: bool,
    /// The mouse that is judged, its reports, and those of all others.
    mouse: u8,
    mine: u32,
    others: u32,
    /// The stretch that is on: its first report, and those after it.
    from: u64,
    last: u64,
    reports: u32,
    thin: u32,
}

impl Default for PollWatch {
    fn default() -> PollWatch {
        PollWatch {
            rates: [0.0; ENOUGH],
            known: 0,
            rolls: false,
            mouse: 0,
            mine: 0,
            others: 0,
            from: 0,
            last: 0,
            reports: 0,
            thin: 0,
        }
    }
}

impl PollWatch {
    /// One that goes on for as long as the mouse moves.
    pub(crate) fn rolling() -> PollWatch {
        PollWatch {
            rolls: true,
            ..PollWatch::default()
        }
    }

    /// One report of motion from this mouse, at `t` nanoseconds.
    #[inline]
    pub fn motion(&mut self, t: u64, by: [f32; 2], mouse: u8) {
        if self.known == ENOUGH && !self.rolls {
            return;
        }
        if mouse != self.mouse {
            self.others += 1;
            if self.others > self.mine {
                (self.mouse, self.mine, self.others) = (mouse, 0, 0);
                (self.known, self.last) = (0, 0);
            }
            return;
        }
        self.mine += 1;
        if self.rolls && self.mine >= HALVE {
            (self.mine, self.others) = (self.mine / 2, self.others / 2);
        }
        let silent = t.saturating_sub(self.last);
        self.last = t;
        if silent > PAUSE {
            return self.begin(t);
        }
        self.reports += 1;
        self.thin += u32::from(by[0].abs().max(by[1].abs()) < 1.5);
        let long = t.saturating_sub(self.from);
        if long >= LONG || (long >= SHORT && self.reports >= REPORTS) {
            if self.thin * THIN <= self.reports {
                let place = self.known % self.keeps();
                self.rates[place] = (f64::from(self.reports) * 1e9 / long as f64) as f32;
                self.known += 1;
            }
            self.begin(t);
        }
    }

    fn begin(&mut self, t: u64) {
        (self.from, self.reports, self.thin) = (t, 0, 0);
    }

    fn keeps(&self) -> usize {
        if self.rolls { ROLLS } else { ENOUGH }
    }

    /// The stretches remembered, the slowest first. None when they are few.
    fn sorted(&self) -> Option<([f32; ENOUGH], usize)> {
        let (mut rates, n) = (self.rates, self.known.min(self.keeps()));
        rates[..n].sort_unstable_by(f32::total_cmp);
        (n >= FEWEST).then_some((rates, n))
    }

    pub(crate) fn pace(&self) -> Option<Pace> {
        let (rates, n) = self.sorted()?;
        Some(Pace {
            highest: rates[n - 2].round() as u32,
            gap: (1e9 / f64::from(rates[n / 2])).round() as u64,
        })
    }

    /// What the run shows. `every`: whether all reports got here; without that
    /// only a fast mouse can be told, and not how fast it is.
    pub fn result(&self, every: bool) -> Option<Polling> {
        let (rates, n) = self.sorted()?;
        if self.others * ALONE > self.mine {
            return None;
        }
        let rates = &rates[..n];
        let (low, top) = (
            f64::from(rates[rates.len() / 4]),
            f64::from(rates[rates.len() * 9 / 10]),
        );
        let hz = usual(top)?;
        let settled = low >= top * 0.85;
        (settled && (every || hz >= 1000)).then_some(Polling { hz, more: !every })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up hand: flicks of `cm` in `ms`, and a pause between them.
    /// `each` gets what a mouse with this many counts per inch would send.
    fn play(hz: f64, dpi: f64, flicks: &[(f64, f64)], mut each: impl FnMut(u64, [f32; 2])) {
        let (mut t, step) = (1_000_000_000.0, 1e9 / hz);
        let mut sent = [0.0f64; 2];
        let mut at = [0.0f64; 2];
        for (i, (cm, ms)) in flicks.iter().cycle().take(120).enumerate() {
            let angle = i as f64 * 2.4;
            let (whole, steps) = (cm / 2.54 * dpi, ms * 1e6 / step);
            for n in 1..=steps as usize {
                // How far a hand is that speeds up and slows down evenly.
                let p = n as f64 / steps;
                let part = p * p * p * (10.0 - 15.0 * p + 6.0 * p * p);
                let now = [
                    at[0] + whole * part * angle.cos(),
                    at[1] + whole * part * angle.sin(),
                ];
                let by = [(now[0] - sent[0]).trunc(), (now[1] - sent[1]).trunc()];
                t += step;
                if by != [0.0; 2] {
                    sent = [sent[0] + by[0], sent[1] + by[1]];
                    each(t as u64, by.map(|v| v as f32));
                }
            }
            at = [at[0] + whole * angle.cos(), at[1] + whole * angle.sin()];
            t += 60e6;
        }
    }

    fn watched(hz: f64, dpi: f64, flicks: &[(f64, f64)]) -> PollWatch {
        let mut watch = PollWatch::default();
        play(hz, dpi, flicks, |t, by| watch.motion(t, by, 0));
        watch
    }

    /// Wide flicks, small ones, and a hand that is always slow.
    const WIDE: &[(f64, f64)] = &[(14.0, 220.0), (3.0, 110.0), (9.0, 180.0)];
    const SMALL: &[(f64, f64)] = &[(1.5, 120.0), (3.0, 160.0), (0.4, 90.0)];
    const SLOW: &[(f64, f64)] = &[(1.0, 900.0), (2.0, 1500.0)];

    #[test]
    fn a_rate_is_right_or_not_said() {
        for hz in RATES {
            for dpi in [400.0, 800.0, 1600.0, 3200.0, 26_000.0] {
                for hand in [WIDE, SMALL, SLOW] {
                    let said = watched(f64::from(hz), dpi, hand).result(true);
                    let right = said.is_none_or(|p| p == Polling { hz, more: false });
                    assert!(right, "{hz} Hz at {dpi} counts: {said:?}");
                }
            }
        }
    }

    #[test]
    fn the_usual_mice_are_known() {
        for (hz, dpi, hand) in [
            (125.0, 800.0, WIDE),
            (500.0, 800.0, SMALL),
            (1000.0, 400.0, WIDE),
            (1000.0, 800.0, SMALL),
            (2000.0, 1600.0, SMALL),
            (4000.0, 800.0, WIDE),
            (8000.0, 1600.0, WIDE),
        ] {
            let said = watched(hz, dpi, hand).result(true);
            assert_eq!(said.map(|p| f64::from(p.hz)), Some(hz), "at {dpi} counts");
        }
    }

    #[test]
    fn where_reports_are_joined_only_the_least_is_said() {
        let of = |hz| watched(hz, 1600.0, WIDE).result(false);
        assert_eq!(
            of(1000.0),
            Some(Polling {
                hz: 1000,
                more: true
            })
        );
        assert_eq!(of(500.0), None);
    }

    #[test]
    fn a_rate_nobody_sells_is_none() {
        assert_eq!(watched(700.0, 800.0, WIDE).result(true), None);
        assert_eq!(watched(1000.0, 800.0, &WIDE[..0]).result(true), None);
    }

    #[test]
    fn a_report_stamped_before_the_first_ends_no_stretch() {
        let mut watch = PollWatch::default();
        watch.motion(1_000_000_000, [4.0, 0.0], 0);
        for i in 0..REPORTS as u64 {
            watch.motion(1_000_000_000 - i, [4.0, 0.0], 0);
        }
        assert_eq!(watch.known, 0);
    }

    /// Half the run at one rate, half at another: a mouse was changed.
    #[test]
    fn another_mouse_half_way_is_no_rate() {
        let mut watch = PollWatch::default();
        let mut n = 0;
        play(1000.0, 1600.0, WIDE, |t, by| {
            n += 1;
            if watch.known < 30 || n % 2 == 0 {
                watch.motion(t, by, 0);
            }
        });
        assert_eq!(watch.result(true), None);
    }

    /// Two mice pushed at once, the second with every `each`th report of its own.
    fn pushed(watch: &mut PollWatch, from: u64, hz: u64, each: u64) {
        for i in 0..hz * 2 {
            let t = from + i * 1_000_000_000 / hz;
            watch.motion(t, [4.0, 0.0], 0);
            if i % each == 0 {
                watch.motion(t + 60_000, [4.0, 0.0], 1);
            }
        }
    }

    #[test]
    fn two_mice_at_once_are_not_a_faster_one() {
        for hz in [1000, 2000, 4000, 8000] {
            for mut watch in [PollWatch::default(), PollWatch::rolling()] {
                pushed(&mut watch, 1_000_000_000, hz, 1);
                assert_eq!(watch.result(true), None, "two of {hz}");
            }
        }
    }

    #[test]
    fn a_nudge_of_the_other_mouse_changes_nothing() {
        let mut watch = PollWatch::default();
        pushed(&mut watch, 1_000_000_000, 1000, 40);
        assert_eq!(watch.result(true).map(|p| p.hz), Some(1000));
    }

    #[test]
    fn the_mouse_that_is_taken_up_is_the_one() {
        let mut watch = PollWatch::rolling();
        let moves = |watch: &mut PollWatch, from: u64, hz: u64, mouse| {
            for i in 0..hz * 4 {
                let t = from + i * 1_000_000_000 / hz;
                watch.motion(t, [4.0, 0.0], mouse);
            }
        };
        moves(&mut watch, 1_000_000_000, 1000, 0);
        assert_eq!(watch.result(true).map(|p| p.hz), Some(1000));
        moves(&mut watch, 9_000_000_000, 8000, 1);
        assert_eq!(watch.result(true).map(|p| p.hz), Some(8000));
    }

    #[test]
    fn a_rolling_watch_follows_the_rate_and_tells_the_pace() {
        let mut watch = PollWatch::rolling();
        assert_eq!(watch.pace(), None);
        for hz in [4000.0, 500.0, 8000.0] {
            let from = watch.last;
            play(hz, 3200.0, WIDE, |t, by| watch.motion(from + t, by, 0));
            assert_eq!(watch.result(true).map(|p| f64::from(p.hz)), Some(hz));
            let pace = watch.pace().unwrap();
            assert!(
                (f64::from(pace.highest) / hz - 1.0).abs() < 0.05,
                "{pace:?}"
            );
            assert!((pace.gap as f64 * hz / 1e9 - 1.0).abs() < 0.05, "{pace:?}");
        }
    }
}
