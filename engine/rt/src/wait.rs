//! Waiting for a moment to the microsecond: sleep on the OS's best timer,
//! then spin the last part.

use crate::clock::now_ns;

/// Shortest and longest part of a wait spent spinning.
const SPIN_MIN: u64 = 30_000;
const SPIN_MAX: u64 = 1_500_000;

/// Sleeps with whatever high-resolution timer the OS has, and learns how late
/// that timer wakes so the spin only covers the lateness.
pub struct Waiter {
    timer: imp::Timer,
    margin: u64,
}

impl Default for Waiter {
    fn default() -> Self {
        Waiter {
            timer: imp::Timer::new(),
            margin: 200_000,
        }
    }
}

impl Waiter {
    pub fn new() -> Waiter {
        Waiter::default()
    }

    /// Return at `deadline`, on the crate's clock, or at once if it passed.
    pub fn until(&mut self, deadline: u64) {
        let now = now_ns();
        if deadline <= now {
            return;
        }
        if deadline - now > self.margin + SPIN_MIN {
            let wake = deadline - self.margin;
            self.timer.sleep_until(wake, now);
            self.learn(now_ns().saturating_sub(wake));
        } else {
            self.doubt();
        }
        while now_ns() < deadline {
            std::hint::spin_loop();
        }
    }

    /// Follow late wakes up at once and drift back down slowly.
    fn learn(&mut self, late: u64) {
        let want = (late + late / 4 + SPIN_MIN / 2).clamp(SPIN_MIN, SPIN_MAX);
        self.margin = if want > self.margin {
            want
        } else {
            self.margin - (self.margin - want) / 64
        };
    }

    /// A wait too short to sleep in teaches nothing. Without this, one late
    /// wake would have a fast frame cap spin a core from then on.
    fn doubt(&mut self) {
        self.margin -= (self.margin - SPIN_MIN) / 4096;
    }

    /// How much of each wait is spun at the moment.
    pub fn spin_ns(&self) -> u64 {
        self.margin
    }
}

#[cfg(windows)]
mod imp {
    use std::ptr::null;

    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer,
        Sleep, TIMER_ALL_ACCESS, WaitForSingleObject,
    };

    /// Null when the OS is older than Windows 10 1803; `Sleep` is used then.
    pub struct Timer(HANDLE);

    // SAFETY: a timer handle may be used from any thread.
    unsafe impl Send for Timer {}

    impl Timer {
        pub fn new() -> Timer {
            // SAFETY: no name and no security attributes; the handle is
            // checked before use and closed once.
            Timer(unsafe {
                CreateWaitableTimerExW(
                    null(),
                    null(),
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                    TIMER_ALL_ACCESS,
                )
            })
        }

        pub fn sleep_until(&mut self, wake: u64, now: u64) {
            let left = wake.saturating_sub(now);
            // Negative means relative, in 100 ns units.
            let due = -((left / 100) as i64);
            // SAFETY: the handle is ours and valid; `due` outlives the call.
            unsafe {
                if !self.0.is_null() && SetWaitableTimer(self.0, &due, 0, None, null(), 0) != 0 {
                    WaitForSingleObject(self.0, INFINITE);
                } else {
                    Sleep((left / 1_000_000) as u32);
                }
            }
        }
    }

    impl Drop for Timer {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: created by us, closed once.
                unsafe { CloseHandle(self.0) };
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    #[repr(C)]
    struct Timebase {
        numer: u32,
        denom: u32,
    }

    unsafe extern "C" {
        fn mach_timebase_info(info: *mut Timebase) -> i32;
        fn mach_wait_until(deadline: u64) -> i32;
    }

    pub struct Timer(Timebase);

    impl Timer {
        pub fn new() -> Timer {
            let mut t = Timebase { numer: 1, denom: 1 };
            // SAFETY: fills a live local.
            unsafe { mach_timebase_info(&mut t) };
            Timer(t)
        }

        pub fn sleep_until(&mut self, wake: u64, _now: u64) {
            let ticks = wake as u128 * self.0.denom as u128 / self.0.numer as u128;
            // SAFETY: plain call; an early return only means a longer spin.
            unsafe { mach_wait_until(ticks as u64) };
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    pub struct Timer;

    impl Timer {
        pub fn new() -> Timer {
            Timer
        }

        pub fn sleep_until(&mut self, wake: u64, _now: u64) {
            let t = libc::timespec {
                tv_sec: (wake / 1_000_000_000) as libc::time_t,
                tv_nsec: (wake % 1_000_000_000) as libc::c_long,
            };
            // SAFETY: `t` is live; a signal only wakes us early, which spins.
            unsafe {
                libc::clock_nanosleep(
                    libc::CLOCK_MONOTONIC,
                    libc::TIMER_ABSTIME,
                    &t,
                    std::ptr::null_mut(),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_returns_early() {
        let mut w = Waiter::new();
        for us in [0, 5, 80, 700, 2500] {
            let deadline = now_ns() + us * 1000;
            w.until(deadline);
            assert!(now_ns() >= deadline);
        }
        w.until(0);
    }

    #[test]
    fn one_late_wake_does_not_end_the_sleeping_in_short_waits() {
        let mut w = Waiter::new();
        w.learn(SPIN_MAX);
        // A cap of 1000 with 0.4 ms of work: 0.6 ms to wait in every frame.
        let mut frames = 0;
        while w.spin_ns() + SPIN_MIN >= 600_000 {
            w.doubt();
            frames += 1;
            assert!(frames < 10_000, "still spinning after ten seconds");
        }
        assert!(frames > 1_000, "tried again after {frames} frames only");
    }

    #[test]
    fn the_margin_follows_late_wakes_and_recovers() {
        let mut w = Waiter::new();
        w.learn(600_000);
        assert!(w.spin_ns() > 700_000);
        for _ in 0..2000 {
            w.learn(5_000);
        }
        assert!(w.spin_ns() < 40_000, "{}", w.spin_ns());
        w.learn(u64::MAX / 4);
        assert_eq!(w.spin_ns(), SPIN_MAX);
    }
}
