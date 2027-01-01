//! Times for the events of a display server that stamps in whole
//! milliseconds of a clock of its own, as X11 does. Apart from X11, so that
//! it is tested everywhere.

const MS: i64 = 1_000_000;
/// Read this long after it can have happened, an event was read late.
pub(crate) const LATE: u64 = 500_000;
/// A clock that is ahead of what it was by this much has jumped.
const JUMP: i64 = 2 * MS;
/// Reads that show how far the clocks are apart.
const ROW: u32 = 16;
/// The clocks may drift apart by one part in this many.
const DRIFT: u64 = 10_000;

/// An event read on time gets the time of its read, which is finer than the
/// server's stamp. One read late gets the end of its millisecond.
///
/// How far the clocks are apart is the least time from a stamp to its read.
/// The newest event of a read must fit that, else the server's clock may have
/// jumped or turned over: then all is forgotten, and the reads until it is
/// known again keep their own times.
pub(crate) struct ServerClock {
    apart: i64,
    /// Reads that fitted, up to `ROW`.
    row: u32,
    /// Of the last read, and the last time given.
    read: u64,
    last: u64,
}

impl ServerClock {
    pub fn new(now: u64) -> ServerClock {
        ServerClock {
            apart: 0,
            row: 0,
            read: now,
            last: now,
        }
    }

    /// No event may get an earlier time than this: something later has been
    /// sent, or nothing was there yet.
    pub fn not_before(&mut self, t: u64) {
        self.last = self.last.max(t);
    }

    /// The events of one read, oldest first: the server's millisecond, and
    /// when it was read, which is replaced by the time to give it.
    pub fn stamp(&mut self, events: &mut [(u32, u64)]) {
        self.learn(events);
        for (ms, time) in events {
            let end = (i64::from(*ms) + 1) * MS + self.apart;
            let late = *time as i64 - end >= LATE as i64;
            if self.row == ROW && late {
                *time = (end.max(0) as u64).max(self.last).min(*time);
            }
            self.last = *time;
        }
    }

    fn learn(&mut self, events: &[(u32, u64)]) {
        let apart = |&(ms, read): &(u32, u64)| read as i64 - i64::from(ms) * MS;
        let Some(newest) = events.last() else {
            return;
        };
        self.apart += (newest.1.saturating_sub(self.read) / DRIFT) as i64;
        self.read = newest.1;
        let least = events.iter().map(apart).min().unwrap_or(0);
        let ahead = least < self.apart - JUMP;
        let behind = apart(newest) >= self.apart + MS + LATE as i64;
        if self.row == 0 || ahead || behind {
            (self.apart, self.row) = (apart(newest), 1);
        } else {
            self.apart = self.apart.min(least);
            self.row = (self.row + 1).min(ROW);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: u64 = 1_000_000_000;

    /// The server's stamp of a moment, when its clock is `ahead` of ours.
    fn ms(t: u64, ahead: i64) -> u32 {
        ((t as i64 + ahead) / MS) as u32
    }

    /// Reads on time from `from` on, one event each millisecond. Their
    /// times stay.
    fn on_time(clock: &mut ServerClock, from: u64, reads: u64, ahead: i64) -> u64 {
        for i in 0..reads {
            let t = from + i * 1_003_000;
            let mut one = [(ms(t, ahead), t + 20_000)];
            clock.stamp(&mut one);
            assert_eq!(one[0].1, t + 20_000, "read {i}");
        }
        from + reads * 1_003_000
    }

    /// Five events a millisecond apart, read at once after the last.
    fn late(clock: &mut ServerClock, from: u64, ahead: i64) -> ([u64; 5], [u64; 5]) {
        let came = [0, 1, 2, 3, 4].map(|i| from + i * 1_003_000);
        let read = came[4] + 20_000;
        let mut events = [0, 1, 2, 3, 4].map(|i| (ms(came[i], ahead), read + i as u64));
        clock.stamp(&mut events);
        (came, events.map(|e| e.1))
    }

    fn corrected((came, given): ([u64; 5], [u64; 5])) {
        for (t, came) in given.iter().zip(came) {
            assert!(*t >= came, "{} too early", came - t);
            assert!(*t <= came + 1_600_000, "{} too late", t - came);
        }
        assert!(given.is_sorted());
    }

    fn untouched((came, given): ([u64; 5], [u64; 5])) {
        let read = came[4] + 20_000;
        assert_eq!(given, [0, 1, 2, 3, 4].map(|i| read + i));
    }

    #[test]
    fn events_read_late_get_their_millisecond_on_any_clock() {
        for ahead in [0, 700_000_123, -900 * MS, 40 * 86_400 * SECOND as i64] {
            let mut clock = ServerClock::new(0);
            let next = on_time(&mut clock, SECOND, 100, ahead);
            corrected(late(&mut clock, next, ahead));
        }
    }

    #[test]
    fn until_the_clock_is_known_the_time_of_the_read_stays() {
        let mut clock = ServerClock::new(0);
        untouched(late(&mut clock, SECOND, 0));
        let mut clock = ServerClock::new(0);
        let next = on_time(&mut clock, SECOND, u64::from(ROW) - 2, 5);
        untouched(late(&mut clock, next, 5));
    }

    #[test]
    fn after_a_jump_the_time_of_the_read_stays_until_it_is_known_again() {
        for jump in [-3000, -20, -2, 4, 20, 3000].map(|j| j * MS) {
            let mut clock = ServerClock::new(0);
            let next = on_time(&mut clock, SECOND, 100, 3600 * SECOND as i64);
            let ahead = 3600 * SECOND as i64 + jump;
            untouched(late(&mut clock, next, ahead));
            let next = on_time(&mut clock, next + 10_000_000, 30, ahead);
            corrected(late(&mut clock, next, ahead));
        }
    }

    #[test]
    fn a_jump_in_the_middle_of_a_read_leaves_the_whole_read() {
        for jump in [-50, 50] {
            let mut clock = ServerClock::new(0);
            let t = on_time(&mut clock, SECOND, 100, 100 * MS);
            let mut events = [(ms(t, 0) + 100, t + 9_000_000); 4];
            for (i, e) in events.iter_mut().enumerate() {
                e.0 += i as u32 * 3;
                e.0 = e.0.wrapping_add_signed(if i > 1 { jump } else { 0 });
            }
            clock.stamp(&mut events);
            assert!(events.iter().all(|e| e.1 == t + 9_000_000), "{jump}");
        }
    }

    #[test]
    fn the_turn_over_after_49_days_is_a_jump_too() {
        let turn = (1i64 << 32) * MS;
        let mut clock = ServerClock::new(0);
        // The server's clock turns over in the third event of the late read.
        let next = SECOND + 100 * 1_003_000;
        let ahead = turn - (next + 1_500_000) as i64;
        assert_eq!(on_time(&mut clock, SECOND, 100, ahead), next);
        assert!(ms(next, ahead) > u32::MAX - 3 && ms(next + 3_009_000, ahead) < 3);
        untouched(late(&mut clock, next, ahead));
        let next = on_time(&mut clock, next + 10_000_000, 30, ahead - turn);
        corrected(late(&mut clock, next, ahead - turn));
    }

    #[test]
    fn clocks_that_drift_apart_are_followed() {
        for drift in [-20_000, 20_000] {
            let mut clock = ServerClock::new(0);
            let mut t = SECOND;
            for _ in 0..60_000 {
                let ahead = t as i64 / drift;
                let mut one = [(ms(t, ahead), t + 20_000)];
                clock.stamp(&mut one);
                assert_eq!(one[0].1, t + 20_000);
                t += 1_003_000;
            }
            assert_eq!(clock.row, ROW);
            corrected(late(&mut clock, t, t as i64 / drift));
        }
    }

    #[test]
    fn never_before_what_was_given_nor_before_nothing_was_there() {
        // Two events of one millisecond, one read just in time, one just late.
        let mut clock = ServerClock::new(0);
        on_time(&mut clock, SECOND, 1000, 0);
        let t = clock.last / 1_000_000 * 1_000_000 + 50_000_000;
        let end = t + 1_000_000 + clock.apart as u64 + (t - clock.read) / DRIFT;
        let stamp = ms(t, 0);
        let (first, second) = (end + LATE - 10_000, end + LATE + 10_000);
        let mut events = [(stamp, first), (stamp, second), (stamp + 1, second)];
        clock.stamp(&mut events);
        assert_eq!(events.map(|e| e.1), [first, first, second]);

        let next = on_time(&mut clock, t + 10_000_000, 100, 0);
        clock.not_before(next + 2_000_000);
        let (_, given) = late(&mut clock, next, 0);
        assert!(given[0] == next + 2_000_000 && given.is_sorted());
    }

    #[test]
    fn a_click_all_alone_keeps_the_time_of_its_read() {
        // Read late, or on another clock: nobody can tell.
        let mut clock = ServerClock::new(0);
        let t = on_time(&mut clock, SECOND, 100, 0);
        let mut one = [(ms(t, 0), t + 9_000_000)];
        clock.stamp(&mut one);
        assert_eq!(one[0].1, t + 9_000_000);
    }
}
