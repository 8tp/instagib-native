//! When a round was played, as the screens write it: `untilWords` of `src/screens/words.ts`, on the
//! player's own clock.

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

mod c {
    use std::ffi::c_int;

    /// `struct tm`: nine numbers on every system, and on some a few words more.
    #[repr(C, align(8))]
    pub struct Tm(pub [c_int; 20]);

    #[cfg(unix)]
    unsafe extern "C" {
        fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
    }
    #[cfg(windows)]
    unsafe extern "C" {
        fn _localtime64_s(out: *mut Tm, time: *const i64) -> c_int;
    }

    pub fn local(seconds: i64) -> Option<Tm> {
        let mut tm = Tm([0; 20]);
        // SAFETY: both only read the number and write a `struct tm`, for which there is more room than any
        // system's needs.
        #[cfg(unix)]
        let fine = !unsafe { localtime_r(&seconds, &mut tm) }.is_null();
        #[cfg(windows)]
        let fine = unsafe { _localtime64_s(&mut tm, &seconds) } == 0;
        fine.then_some(tm)
    }
}

fn local(at: f64) -> [usize; 7] {
    let all = c::local((at / 1000.0).floor() as i64).map_or([0; 20], |t| t.0);
    std::array::from_fn(|i| all[i].max(0) as usize)
}

/// "2:00 PM" today, "Friday, January 3 at 2:00 PM" on any other day. Milliseconds since 1970.
pub fn until(at: f64, now: f64) -> String {
    let [_, minute, hour, day, month, year, weekday] = local(at);
    let half = if hour < 12 { "AM" } else { "PM" };
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    let hour = format!("{twelve}:{minute:02} {half}");
    let [.., today, this_month, this_year, _] = local(now);
    if (day, month, year) == (today, this_month, this_year) {
        return hour;
    }
    format!("{}, {} {day} at {hour}", DAYS[weekday % 7], MONTHS[month % 12])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_day_is_named() {
        let (now, day) = (1_767_000_000_000.0, 86_400_000.0);
        assert!(until(now, now).len() <= 8);
        let then = until(now - 2.0 * day, now);
        assert!(then.contains("day, December 2") && then.contains(" at "), "{then}");
    }
}
