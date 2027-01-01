//! Priorities for the threads that must not wait. Every call is best effort:
//! a refusal costs latency, not correctness.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Reads the mouse: runs for microseconds, thousands of times a second.
    Input,
    /// Simulates and renders; may spin.
    Game,
    /// What nobody waits for: it runs when nothing else wants to.
    Aside,
}

/// Give the calling thread its place, and keep the OS from slowing it to save power.
pub fn prioritize(role: Role) {
    imp::prioritize(role)
}

/// Once at start-up: tell the OS this process is a game.
pub fn prepare_process() {
    imp::prepare_process()
}

#[cfg(windows)]
mod imp {
    use std::mem::size_of;

    use windows_sys::Win32::Media::timeBeginPeriod;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetPriorityClass, HIGH_PRIORITY_CLASS,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetPriorityClass, SetProcessInformation, SetThreadInformation,
        SetThreadPriority, THREAD_POWER_THROTTLING_CURRENT_VERSION,
        THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE,
        THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL,
        THREAD_PRIORITY_TIME_CRITICAL, ThreadPowerThrottling,
    };

    use super::Role;

    /// Whether this process goes before those of other programs.
    fn stands_above() -> bool {
        // SAFETY: the pseudo handle needs no closing.
        unsafe { GetPriorityClass(GetCurrentProcess()) == HIGH_PRIORITY_CLASS }
    }

    pub fn prioritize(role: Role) {
        // Control bit set and state bit clear means "never throttle".
        let state = THREAD_POWER_THROTTLING_STATE {
            Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        let priority = match role {
            Role::Input => THREAD_PRIORITY_TIME_CRITICAL,
            Role::Game => THREAD_PRIORITY_ABOVE_NORMAL,
            Role::Aside if stands_above() => THREAD_PRIORITY_BELOW_NORMAL,
            // It would be below the threads of every other program too, and a busy computer hardly
            // ever let it run.
            Role::Aside => THREAD_PRIORITY_NORMAL,
        };
        // SAFETY: the pseudo handle needs no closing; `state` is live and its
        // size is given.
        unsafe {
            SetThreadPriority(GetCurrentThread(), priority);
            SetThreadInformation(
                GetCurrentThread(),
                ThreadPowerThrottling,
                (&raw const state).cast(),
                size_of::<THREAD_POWER_THROTTLING_STATE>() as u32,
            );
        }
    }

    pub fn prepare_process() {
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: 0,
        };
        // SAFETY: as in `prioritize`.
        unsafe {
            SetPriorityClass(GetCurrentProcess(), HIGH_PRIORITY_CLASS);
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&raw const state).cast(),
                size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
            );
            timeBeginPeriod(1);
        }
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Role;

    pub fn prioritize(role: Role) {
        let class = match role {
            Role::Input | Role::Game => libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE,
            Role::Aside => libc::qos_class_t::QOS_CLASS_UTILITY,
        };
        // SAFETY: affects only the calling thread.
        unsafe { libc::pthread_set_qos_class_self_np(class, 0) };
    }

    pub fn prepare_process() {}
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use super::Role;

    pub fn prioritize(role: Role) {
        let nice = match role {
            Role::Input => -15,
            Role::Game => -10,
            Role::Aside => 10,
        };
        // SAFETY: both calls touch only this thread. Raising priority needs a
        // limit the user may not have; we never ask for more rights.
        unsafe {
            if role != Role::Aside {
                libc::prctl(libc::PR_SET_TIMERSLACK, 1 as libc::c_ulong, 0, 0, 0);
            }
            let tid = libc::syscall(libc::SYS_gettid) as libc::id_t;
            libc::setpriority(libc::PRIO_PROCESS, tid, nice);
        }
    }

    pub fn prepare_process() {}
}
