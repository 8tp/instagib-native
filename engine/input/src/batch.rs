//! Emptying a queue of reports that carry no times, as Windows has it.
//! Apart from Windows, so that it is tested everywhere.

use crate::poll::usual;

/// The system's queue.
pub(crate) trait Queue {
    /// Forget that something new has come: the next wait sleeps until more does.
    fn forget_new(&mut self);
    /// Take what fits and hand it on. False: there was nothing.
    fn take(&mut self) -> bool;
}

/// Take everything queued. What comes after the last look wakes the next
/// wait, because "new" was forgotten before. The other way round, such a
/// report, a button let go perhaps, would lie there until the next one.
pub(crate) fn take_all(queue: &mut impl Queue) {
    queue.forget_new();
    while queue.take() {}
}

/// The most reports of one read: 64 ms of an 8 kHz mouse.
pub(crate) const MOST: usize = 512;
/// No mouse reports faster, and none is taken to before it has shown its rate.
const FASTEST: u64 = 125_000;
/// Reports in a row that show the rate, and the silence that ends the row.
const ROW: u64 = 16;
const SILENCE: u64 = 20_000_000;
/// After so long without a report, the mouse may have another rate: wireless
/// ones wake up slower than they run.
const FORGET: u64 = 100_000_000;
/// Devices told apart. More share the last place, and its rate.
const MICE: usize = 4;

#[derive(Clone, Copy)]
struct Mouse {
    device: usize,
    /// Its shortest time between two reports.
    interval: u64,
    known: bool,
    /// The row that is on: its first and last report, and those after the first.
    since: u64,
    last: u64,
    row: u64,
    /// In the read at hand.
    queued: u64,
    /// The last read with one of its reports.
    seen: u64,
}

const NOBODY: Mouse = Mouse {
    device: usize::MAX,
    interval: FASTEST,
    known: false,
    since: 0,
    last: 0,
    row: 0,
    queued: 0,
    seen: 0,
};

impl Mouse {
    /// One report, read as it came. Each of the row must have moved further
    /// than a count: a slow hand leaves reports out.
    fn learn(&mut self, now: u64, quick: bool) {
        if !quick {
            self.last = 0;
            return;
        }
        if now - self.last > SILENCE {
            (self.since, self.row) = (now, 0);
        } else {
            self.row += 1;
        }
        self.last = now;
        if self.row == ROW {
            let mean = (now - self.since).max(1) as f64 / ROW as f64;
            if let Some(hz) = usual(1e9 / mean) {
                let interval = 1_000_000_000 / u64::from(hz);
                self.interval = if self.known {
                    interval.min(self.interval)
                } else {
                    interval
                };
                self.known = true;
            }
            (self.since, self.row) = (now, 0);
        }
    }
}

/// `Report::mouse` for a report from this device, at this place. Windows gives no device to what a
/// program sent.
pub(crate) fn whose(device: usize, place: u8) -> u8 {
    if device == 0 { crate::NO_DEVICE } else { place }
}

/// Times for reports that have none.
///
/// A report read as it comes gets the time of the read. When the thread woke
/// late and several wait, the older ones are older than that: a mouse cannot
/// send faster than its rate, so one with three behind it from the same mouse
/// came at least three intervals ago. That much is taken off, and no more.
pub(crate) struct Stamps {
    last: u64,
    mice: [Mouse; MICE],
    times: Box<[u64; MOST]>,
}

impl Stamps {
    pub fn new(now: u64) -> Stamps {
        Stamps {
            last: now,
            mice: [NOBODY; MICE],
            times: Box::new([0; MOST]),
        }
    }

    /// The place of a device, by its handle.
    pub fn mouse(&mut self, device: usize) -> u8 {
        let known = self
            .mice
            .iter()
            .position(|m| m.device == device || m.device == usize::MAX);
        let place = known.unwrap_or(MICE - 1);
        self.mice[place].device = device;
        place as u8
    }

    /// The times of the reports read at `now`, in the order they came.
    /// `from` is a moment when none of them was there yet, `who` the mouse
    /// each is from, and `quick` says that the last moved further than a count.
    ///
    /// They stay in order, over all mice and with those of the reads before:
    /// a press and its release must not change places.
    pub fn batch(&mut self, from: u64, now: u64, who: &[u8], quick: bool) {
        let from = from.max(self.last).min(now);
        self.last = now;
        for mouse in who {
            let mouse = &mut self.mice[*mouse as usize];
            if now - mouse.seen > FORGET {
                (mouse.interval, mouse.known) = (FASTEST, false);
            }
            mouse.seen = now;
        }
        if let [one] = who {
            self.mice[*one as usize].learn(now, quick);
            self.times[0] = now;
            return;
        }
        for mouse in who {
            self.mice[*mouse as usize].queued += 1;
        }
        let steps = self
            .mice
            .map(|m| m.interval.min((now - from) / m.queued.max(1)));
        let mut behind = [0u64; MICE];
        let mut latest = now;
        for (mouse, time) in who.iter().zip(&mut self.times[..]).rev() {
            let mouse = *mouse as usize;
            latest = latest.min(now - behind[mouse] * steps[mouse]);
            behind[mouse] += 1;
            *time = latest;
        }
        for mouse in &mut self.mice {
            if mouse.queued > 0 {
                (mouse.queued, mouse.last) = (0, 0);
            }
        }
    }

    /// Of report `i` of the last read.
    pub fn time(&self, i: usize) -> u64 {
        self.times[i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A queue as Windows keeps it: a wait only returns for what is new.
    #[derive(Default)]
    struct Fake {
        queued: u32,
        new: bool,
        taken: u32,
        steps: u32,
        /// A report comes right after this many steps.
        comes: u32,
    }

    impl Fake {
        fn step(&mut self) {
            self.steps += 1;
            if self.steps == self.comes {
                (self.queued, self.new) = (self.queued + 1, true);
            }
        }
    }

    impl Queue for Fake {
        fn forget_new(&mut self) {
            self.new = false;
            self.step();
        }

        fn take(&mut self) -> bool {
            let some = self.queued > 0;
            self.taken += std::mem::take(&mut self.queued);
            self.step();
            some
        }
    }

    #[test]
    fn a_report_that_comes_during_the_read_is_taken_or_wakes_the_next_wait() {
        for comes in 1..5 {
            let mut queue = Fake {
                queued: 1,
                new: true,
                comes,
                ..Fake::default()
            };
            take_all(&mut queue);
            assert!(queue.queued == 0 || queue.new, "after step {comes}");
            if queue.new {
                take_all(&mut queue);
            }
            assert_eq!(
                queue.taken + queue.queued,
                1 + u32::from(queue.steps >= comes)
            );
            assert_eq!(queue.queued, 0);
        }
    }

    #[test]
    fn stamps_never_run_backwards_from_one_buffer_to_the_next() {
        let mut stamps = Stamps::new(1_000);
        let (woke, mut last) = (4_150_000, 0);
        for now in [4_170_000, 4_175_000, 4_175_000, 4_190_000] {
            stamps.batch(woke, now, &[0; 8], true);
            for t in (0..8).map(|i| stamps.time(i)) {
                assert!(t >= last && t <= now);
                last = t;
            }
            assert_eq!(last, now);
        }
    }

    /// A program that makes a mouse of a controller sends every 4 ms, beside the player's mouse.
    #[test]
    fn what_a_program_sends_has_a_time_and_a_place_like_a_mouse() {
        let mut stamps = Stamps::new(0);
        let (mouse, program) = (stamps.mouse(0x1_0041), stamps.mouse(0));
        assert_ne!(mouse, program);
        assert_eq!((whose(0, program), whose(0x1_0041, mouse)), (crate::NO_DEVICE, mouse));
        let mut now = 0;
        for _ in 0..100 {
            now += 4_000_000;
            stamps.batch(now - 1000, now, &[program], true);
            assert_eq!(stamps.time(0), now);
        }
        // Three of them wait in a late read: they came 4 ms apart, not at once.
        now += 12_000_000;
        stamps.batch(now - 12_000_000, now, &[program; 3], true);
        assert_eq!([0, 1, 2].map(|i| now - stamps.time(i)), [8_000_000, 4_000_000, 0]);
    }

    const SECOND: u64 = 1_000_000_000;

    /// A made-up report: when it came, from which mouse, and whether it is a click.
    #[derive(Clone, Copy)]
    struct Made {
        t: u64,
        mouse: usize,
        click: bool,
    }

    /// Half a minute of a mouse. A slow hand leaves two reports of three out.
    fn made(hz: u64, slow: bool, mouse: usize) -> Vec<Made> {
        let mut chance = 7 + mouse as u64;
        let mut next = || {
            chance = chance
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            chance >> 33
        };
        let mut all = Vec::new();
        for i in 0..30 * hz {
            // Pushed for 0.6 s, at rest for 0.2 s.
            let at = SECOND + i * SECOND / hz + next() % (SECOND / hz / 20);
            let click = next() % (hz / 4) == 0;
            let moves = at % 800_000_000 < 600_000_000 && !(slow && next() % 3 != 0);
            if click || moves {
                all.push(Made {
                    t: at,
                    mouse,
                    click,
                });
            }
        }
        all
    }

    /// The input thread, 8 us after a report, but for a wake `late` now and
    /// then. Returns how far off the stamps of late clicks were: now, and
    /// when the whole read was stamped with the wake.
    fn read(reports: &[Made], quick: bool, late: u64) -> [Vec<u64>; 2] {
        let mut stamps = Stamps::new(0);
        let mut off = [Vec::new(), Vec::new()];
        let (mut i, mut wakes, mut last, mut read) = (0, 0u64, 0, 0);
        while i < reports.len() {
            wakes += 1;
            let lies = if wakes % 97 == 0 { late } else { 8_000 };
            let now = (reports[i].t + lies).max(read + 1_000);
            let rest = &reports[i..];
            let n = rest
                .iter()
                .take_while(|r| r.t <= now)
                .count()
                .clamp(1, MOST);
            let who: Vec<u8> = rest[..n].iter().map(|r| stamps.mouse(r.mouse)).collect();
            stamps.batch(read, now, &who, quick);
            let times = &stamps.times[..n];
            if n == 1 {
                assert_eq!(times, [now], "on time, it is the time of the read");
            }
            for (r, t) in rest.iter().zip(times) {
                assert!((last..=now).contains(t), "in order");
                assert!(*t >= r.t || r.t - *t < 200_000, "{} too early", r.t - *t);
                last = *t;
                if r.click && n > 1 {
                    off[0].push(t.abs_diff(r.t));
                    off[1].push(now - r.t);
                }
            }
            (read, i) = (now, i + n);
        }
        off
    }

    /// Median and worst.
    fn sum(mut v: Vec<u64>) -> [f64; 2] {
        v.sort_unstable();
        [v[v.len() / 2], v[v.len() - 1]].map(|v| v as f64 / 1e6)
    }

    #[test]
    fn clicks_of_a_late_wake_are_nearer_to_the_truth() {
        for hz in [1000, 2000, 4000, 8000] {
            for slow in [false, true] {
                for late in [1, 2, 5, 20] {
                    let off = read(&made(hz, slow, 0), !slow, late * 1_000_000);
                    if off[0].is_empty() {
                        continue;
                    }
                    let [new, old] = off.map(sum);
                    println!("{hz} Hz, slow {slow}, {late} ms: {old:.2?} -> {new:.2?} ms");
                    assert!(new[0] <= old[0] && new[1] <= old[1]);
                    if !slow && late >= 5 {
                        assert!(new[0] < 0.15 * late as f64, "{hz} Hz, {late} ms: {new:?}");
                    }
                }
            }
        }
    }

    /// Reports of two mice lie closer together than one could send them.
    #[test]
    fn two_mice_do_not_push_each_other_back() {
        let mut both = made(1000, false, 0);
        both.extend(made(1000, false, 1));
        both.sort_by_key(|r| r.t);
        for late in [1, 5, 20] {
            read(&both, true, late * 1_000_000);
        }
    }

    /// A burst after `silence`, nine reports of an 8 kHz mouse read at once,
    /// when it had sent one every `before`: how much too early the first is.
    fn too_early(before: u64, silence: u64) -> u64 {
        let mut stamps = Stamps::new(0);
        (1..100).for_each(|i| stamps.batch(0, i * before, &[0], true));
        let now = 99 * before + silence + 8 * FASTEST;
        stamps.batch(0, now, &[0; 9], true);
        (now - 8 * FASTEST).saturating_sub(stamps.time(0))
    }

    #[test]
    fn what_is_no_rate_and_what_is_long_ago_is_not_trusted() {
        assert_eq!(too_early(3_000_000, 400_000_000), 0, "no mouse has 333 Hz");
        assert_eq!(too_early(10_000_000, 400_000_000), 0, "nor 100");
        assert_eq!(
            too_early(1_000_000, 2_000_000_000),
            0,
            "another rate by now"
        );
        assert_eq!(too_early(8_000_000, 143_000_000), 0, "a short pause");
    }

    #[test]
    fn two_reports_at_once_teach_no_rate_that_no_mouse_has() {
        let mut stamps = Stamps::new(0);
        for i in 1..500u64 {
            stamps.batch(0, i * 2_000_000, &[0], true);
            stamps.batch(0, i * 2_000_000 + 10_000, &[0], true);
        }
        assert_eq!(stamps.mice[0].interval, 1_000_000);
        for i in 0..100 {
            stamps.batch(0, SECOND + i * 10_000, &[0], true);
        }
        assert!(stamps.mice[0].interval >= FASTEST, "no mouse has 100 kHz");
    }
}
