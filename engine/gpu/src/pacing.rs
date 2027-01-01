//! When a frame starts. One limiter at a time, always before the mouse is
//! read, so waiting never makes a frame older.

use aim_rt::clock::now_ns;
use aim_rt::wait::Waiter;

const SECOND: f64 = 1e9;
/// What VSync leaves for surprises, at least and at first.
const LEAST_MARGIN: f64 = 600_000.0;
const FIRST_MARGIN: f64 = 2_000_000.0;
/// Frames without a miss before the margin is tried smaller again.
const TRUST: u32 = 3_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Policy {
    /// Tearing allowed. `cap` in frames per second.
    Uncapped { cap: Option<f64> },
    /// Variable refresh: tearing allowed, held just under the refresh rate.
    Vrr { refresh: f64 },
    /// No tearing: start each frame as late as its refresh allows.
    VSync { refresh: f64 },
}

/// The highest frame rate that keeps a variable-refresh screen in its range.
pub fn vrr_cap(refresh: f64) -> f64 {
    refresh - refresh * refresh / 3600.0
}

impl Policy {
    pub fn tears(self) -> bool {
        !matches!(self, Policy::VSync { .. })
    }

    /// Frames per second our limiter holds, if it holds any.
    pub fn cap(self) -> Option<f64> {
        match self {
            Policy::Uncapped { cap } => cap.filter(|c| *c > 0.0),
            Policy::Vrr { refresh } => Some(vrr_cap(refresh)),
            Policy::VSync { .. } => None,
        }
    }
}

/// Even spacing: a late frame does not make the next one early.
#[derive(Default)]
struct Limiter {
    next: u64,
}

impl Limiter {
    /// When the next frame may start, given the time now.
    fn start(&mut self, now: u64, interval: u64) -> u64 {
        let start = self.next.max(now);
        // Late by less than one interval: keep the rhythm. Else start over.
        self.next = if start - self.next < interval { self.next + interval } else { start + interval };
        start
    }
}

/// Learns how late a VSync frame may start.
///
/// The swapchain makes us wait for an image until a refresh has passed. That
/// wait is time the last frame did not need: the sleep before a frame grows
/// until only a margin of it is left, and with it the margin the system
/// turns out to need.
struct Deadline {
    /// Sleep between getting an image and starting the frame.
    sleep: f64,
    margin: f64,
    last_image: u64,
    calm: u32,
}

impl Deadline {
    fn new() -> Deadline {
        Deadline { sleep: 0.0, margin: FIRST_MARGIN, last_image: 0, calm: 0 }
    }

    /// Frames came slower on purpose: the next gap says nothing.
    fn forget(&mut self) {
        self.last_image = 0;
    }

    /// An image came at `now` after waiting `blocked` for it. Returns when to
    /// start the frame. All in nanoseconds.
    fn start(&mut self, now: u64, blocked: u64, period: u64) -> u64 {
        let gap = now - self.last_image;
        let period = period as f64;
        self.last_image = now;
        if gap as f64 > period * 1.5 {
            // Too late for a refresh: leave more next time.
            if (gap as f64) < period * 4.0 {
                self.margin = (self.margin * 1.4).min(period * 0.75);
            }
            self.sleep = (self.sleep - self.margin).max(0.0);
            self.calm = 0;
        } else {
            let spare = blocked as f64 - self.margin;
            // Down at once, up gently: a miss costs a whole refresh.
            self.sleep = (self.sleep + spare * if spare < 0.0 { 0.5 } else { 0.05 }).clamp(0.0, period);
            self.calm += 1;
        }
        if self.calm > TRUST {
            self.margin = (self.margin * 0.95).max(LEAST_MARGIN);
            self.calm = 0;
        }
        now + self.sleep as u64
    }
}

pub(crate) struct Pacer {
    pub policy: Policy,
    /// Frames per second nobody needs more than right now.
    pub ceiling: Option<f64>,
    waiter: Waiter,
    limiter: Limiter,
    deadline: Deadline,
}

impl Pacer {
    pub fn new(policy: Policy) -> Pacer {
        Pacer { policy, ceiling: None, waiter: Waiter::new(), limiter: Limiter::default(), deadline: Deadline::new() }
    }

    /// The ceiling where it does something: with VSync the screen already holds frames back.
    fn held(&self) -> Option<f64> {
        let least = if let Policy::VSync { refresh } = self.policy { refresh } else { f64::INFINITY };
        self.ceiling.filter(|c| *c < least)
    }

    /// The cap in force.
    pub fn cap(&self) -> Option<f64> {
        match (self.policy.cap(), self.held()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Hold the frame cap. Call when the GPU is free, before taking an image.
    pub fn before_acquire(&mut self) {
        if let Some(cap) = self.cap() {
            let start = self.limiter.start(now_ns(), (SECOND / cap) as u64);
            self.waiter.until(start);
        }
    }

    /// With VSync, sleep until just before the next refresh needs the frame.
    /// `asked` is when the image was asked for. Returns how long the frame before
    /// this one was ready before the screen took it.
    pub fn after_acquire(&mut self, asked: u64) -> Option<u64> {
        let Policy::VSync { refresh } = self.policy else { return None };
        if self.held().is_some() {
            self.deadline.forget();
            return None;
        }
        let now = now_ns();
        let start = self.deadline.start(now, now - asked, (SECOND / refresh.max(1.0)) as u64);
        self.waiter.until(start);
        Some(now - asked)
    }

    /// With VSync, how long before the deadline a frame is meant to be ready.
    pub fn margin(&self) -> Option<u64> {
        (!self.policy.tears()).then_some(self.deadline.margin as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cap_keeps_its_rhythm_after_a_small_slip() {
        let mut limiter = Limiter::default();
        let first = limiter.start(10_000, 1000);
        assert_eq!(first, 10_000);
        assert_eq!(limiter.start(10_300, 1000), 11_000);
        // 200 late: the frame starts at once, the next is back on the beat.
        assert_eq!(limiter.start(12_200, 1000), 12_200);
        assert_eq!(limiter.start(12_300, 1000), 13_000);
        // A long hitch starts a new beat rather than a burst of catching up.
        assert_eq!(limiter.start(50_500, 1000), 50_500);
        assert_eq!(limiter.start(50_600, 1000), 51_500);
    }

    /// A screen that shows a frame at the next refresh if it is ready
    /// `latch` before it, and frees an image as a frame is shown. Returns the
    /// sleep reached, refreshes missed in the last ten seconds, and frames.
    fn on_a_screen(period: u64, latch: u64, work: u64) -> (u64, u32, u32) {
        let mut d = Deadline::new();
        let (mut now, mut free, mut shown) = (0u64, 0u64, 0u64);
        let (mut misses, mut frames) = (0, 0);
        while now < 60_000_000_000 {
            let asked = now;
            now = now.max(free) + 20_000;
            now = d.start(now, now - asked, period) + work;
            let next = (now + latch).div_ceil(period).max(shown / period + 1) * period;
            if now > 50_000_000_000 {
                misses += (next - shown > period) as u32;
                frames += 1;
            }
            // Two images: one is free when the frame before this one is shown.
            free = shown.max(next - period);
            shown = next;
        }
        (d.sleep as u64, misses, frames)
    }

    #[test]
    fn vsync_locks_to_the_screen_and_starts_late() {
        for (refresh, latch, work) in
            [(60, 0, 500_000), (60, 4_000_000, 700_000), (144, 1_000_000, 900_000), (240, 0, 1_500_000)]
        {
            let period = 1_000_000_000 / refresh;
            let (sleep, misses, frames) = on_a_screen(period, latch, work);
            assert!(frames as u64 >= refresh * 10 - 4, "{frames} frames in 10 s at {refresh} Hz");
            assert!(misses <= 2, "{misses} misses at {refresh} Hz");
            assert!(sleep + latch + work + FIRST_MARGIN as u64 * 3 > period, "slept only {sleep} of {period}");
        }
    }

    #[test]
    fn a_ceiling_holds_with_every_policy_and_teaches_vsync_nothing() {
        let cap = |policy, ceiling| {
            let mut pacer = Pacer::new(policy);
            pacer.ceiling = ceiling;
            pacer.cap()
        };
        let vsync = Policy::VSync { refresh: 144.0 };
        assert_eq!([cap(vsync, None), cap(vsync, Some(144.0)), cap(vsync, Some(30.0))], [None, None, Some(30.0)]);
        assert_eq!(cap(Policy::Uncapped { cap: Some(20.0) }, Some(30.0)), Some(20.0));
        assert_eq!(cap(Policy::Vrr { refresh: 144.0 }, Some(60.0)), Some(60.0));

        // A second at 60 of a screen's 144 frames, then on as before.
        let period = 6_944_444;
        let mut d = Deadline::new();
        let mut now = 1_000_000_000;
        for _ in 0..500 {
            now = d.start(now, 5_000_000, period);
        }
        let learned = d.margin;
        d.forget();
        d.start(now + 16_666_667, 5_000_000, period);
        assert_eq!(d.margin, learned);
    }

    #[test]
    fn vrr_stays_under_the_refresh_rate() {
        assert_eq!(vrr_cap(240.0), 224.0);
        assert!((vrr_cap(360.0) - 324.0).abs() < 1e-9);
    }
}
