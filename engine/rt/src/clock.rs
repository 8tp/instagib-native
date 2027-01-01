//! The process's one clock: monotonic nanoseconds, on the time base the OS
//! stamps input with (QPC, CLOCK_MONOTONIC, or macOS uptime).

/// Nanoseconds now.
#[inline]
pub fn now_ns() -> u64 {
    imp::now_ns()
}

/// Nanoseconds of a `QueryPerformanceCounter` reading.
#[cfg(windows)]
pub fn from_qpc(ticks: i64) -> u64 {
    imp::from_qpc(ticks)
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicI64, Ordering};

    use windows_sys::Win32::System::Performance::{
        QueryPerformanceCounter, QueryPerformanceFrequency,
    };

    static FREQUENCY: AtomicI64 = AtomicI64::new(0);

    fn frequency() -> i64 {
        let known = FREQUENCY.load(Ordering::Relaxed);
        if known != 0 {
            return known;
        }
        let mut f = 0;
        // SAFETY: the pointer is to a live local. The call cannot fail since XP.
        unsafe { QueryPerformanceFrequency(&mut f) };
        let f = f.max(1);
        FREQUENCY.store(f, Ordering::Relaxed);
        f
    }

    pub fn from_qpc(ticks: i64) -> u64 {
        let f = frequency() as u64;
        let ticks = ticks as u64;
        // Whole seconds apart, so nothing overflows and no 128-bit division.
        ticks / f * 1_000_000_000 + ticks % f * 1_000_000_000 / f
    }

    #[inline]
    pub fn now_ns() -> u64 {
        let mut ticks = 0;
        // SAFETY: as above.
        unsafe { QueryPerformanceCounter(&mut ticks) };
        from_qpc(ticks)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
    }

    #[inline]
    pub fn now_ns() -> u64 {
        // SAFETY: plain call. This clock is mach_absolute_time in nanoseconds,
        // the base NSEvent timestamps use.
        unsafe { clock_gettime_nsec_np(libc::CLOCK_UPTIME_RAW) }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    #[inline]
    pub fn now_ns() -> u64 {
        let mut t = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: the pointer is to a live local; this clock always exists.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
        t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_forward_at_the_speed_of_time() {
        let wall = std::time::Instant::now();
        let a = now_ns();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let took = now_ns() - a;
        assert!(took >= 20_000_000, "{took}");
        assert!(took <= wall.elapsed().as_nanos() as u64);
    }
}
