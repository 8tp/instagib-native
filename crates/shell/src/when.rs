//! Times as the screens write them: `src/screens/words.ts`, `Event.tsx`. All of them are milliseconds
//! since 1970, read on the player's own clock.

pub const MINUTE: f64 = 60_000.0;
pub const HOUR: f64 = 60.0 * MINUTE;
pub const DAY: f64 = 24.0 * HOUR;

/// A moment on the wall here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Local {
    pub year: i32,
    /// From 0.
    pub month: usize,
    pub day: i32,
    /// From Sunday.
    pub weekday: usize,
    pub hour: i32,
    pub minute: i32,
}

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

pub fn local(at: f64) -> Local {
    let [_, minute, hour, day, month, year, weekday, ..] =
        c::local((at / 1000.0).floor() as i64).map_or([0; 20], |t| t.0);
    Local {
        year: year + 1900,
        month: month.clamp(0, 11) as usize,
        day,
        weekday: weekday.clamp(0, 6) as usize,
        hour,
        minute,
    }
}

/// Whole days from 1970 to this one, here.
fn day_number(at: f64) -> i64 {
    let Local { year, month, day, .. } = local(at);
    let (y, m) = (i64::from(year) - i64::from(month < 2), (month as i64 + 10) % 12);
    365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (306 * m + 5) / 10 + i64::from(day) - 719_469
}

fn days_between(from: f64, to: f64) -> i64 {
    day_number(to) - day_number(from)
}

/// "3 PM", "2:30 PM". `full`: always with the minutes.
fn hour(at: f64, full: bool) -> String {
    let Local { hour, minute, .. } = local(at);
    let half = if hour < 12 { "AM" } else { "PM" };
    let twelve = if hour % 12 == 0 { 12 } else { hour % 12 };
    if full || minute != 0 { format!("{twelve}:{minute:02} {half}") } else { format!("{twelve} {half}") }
}

/// "Jan 22".
fn short_day(at: f64) -> String {
    let t = local(at);
    format!("{} {}", &MONTHS[t.month][..3], t.day)
}

/// "Jan 22, 2027".
pub fn long_day(at: f64) -> String {
    format!("{}, {}", short_day(at), local(at).year)
}

/// "2026-12-25" as "Dec 25, 2026".
pub fn day_of(date: &str) -> String {
    let mut parts = date.splitn(3, '-');
    let mut next = || parts.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    let (year, month, day) = (next(), next(), next());
    MONTHS.get(month.wrapping_sub(1)).map_or(date.to_owned(), |m| format!("{} {day}, {year}", &m[..3]))
}

/// The day, if it is another one, and the hour: ("", "3 PM"), ("tomorrow", "3 PM"), ("Friday", "7 PM").
pub fn day_and_hour(at: f64, now: f64) -> (String, String) {
    let day = match days_between(now, at) {
        ..1 => String::new(),
        1 => "tomorrow".into(),
        2..7 => DAYS[local(at).weekday].into(),
        _ => short_day(at),
    };
    (day, hour(at, false))
}

/// "2:00 PM" today, "Friday, January 3, 2:00 PM" on any other day.
pub fn until(at: f64, now: f64) -> String {
    let t = local(at);
    let hour = hour(at, true);
    match days_between(now, at) {
        0 => hour,
        _ => format!("{}, {} {} at {hour}", DAYS[t.weekday], MONTHS[t.month], t.day),
    }
}

pub fn left(ms: f64) -> String {
    let minutes = (ms / MINUTE).floor().max(1.0) as u64;
    match (minutes, minutes / 60, minutes / 60 / 24) {
        (..60, ..) => format!("{minutes} min left"),
        (_, h @ ..24, _) => format!("{h} h left"),
        (.., 1) => "1 day left".into(),
        (.., d) => format!("{d} days left"),
    }
}

/// How long ago something came: as a day once that is easier to read.
pub fn ago(at: f64, now: f64) -> String {
    let ms = now - at;
    let (minutes, days) = ((ms / MINUTE).floor() as i64, (ms / DAY).floor() as i64);
    match days {
        ..1 if minutes < 1 => "Just now".into(),
        ..1 if minutes < 60 => format!("{minutes} min ago"),
        ..1 => format!("{} h ago", minutes / 60),
        1 => "Yesterday".into(),
        2..31 => format!("{days} days ago"),
        _ => long_day(at),
    }
}

/// Up from there, as 1:05.
pub fn since(at: f64, now: f64) -> String {
    let s = ((now - at) / 1000.0).floor().max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Of a run on the course, to the hundredth: 34.21, 1:04.50.
pub fn run(seconds: f64) -> String {
    let hundredths = (seconds * 100.0).round().max(0.0) as u64;
    let (m, s, rest) = (hundredths / 6000, hundredths / 100 % 60, hundredths % 100);
    if m > 0 { format!("{m}:{s:02}.{rest:02}") } else { format!("{s}.{rest:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noon here on the day that has this number, wherever the test runs.
    fn noon(near: f64) -> f64 {
        let t = local(near);
        near - f64::from(t.hour - 12) * HOUR - f64::from(t.minute) * MINUTE
    }

    #[test]
    fn what_is_left_and_what_has_passed() {
        let said = [0.0, 59.9, 60.0, 60.0 * 23.99, 60.0 * 24.0, 60.0 * 49.0].map(|m| left(m * MINUTE));
        assert_eq!(said, ["1 min left", "59 min left", "1 h left", "23 h left", "1 day left", "2 days left"]);
        let now = noon(1_798_766_793_151.0);
        let said = [0.5, 5.0, 200.0, 60.0 * 30.0, 60.0 * 24.0 * 6.0].map(|m| ago(now - m * MINUTE, now));
        assert_eq!(said, ["Just now", "5 min ago", "3 h ago", "Yesterday", "6 days ago"]);
        assert_eq!(ago(now - 31.0 * DAY, now), long_day(now - 31.0 * DAY));
        assert_eq!(
            (since(now - 65_000.0, now), [34.206, 64.5, 9.004, 59.999].map(run)),
            ("1:05".into(), ["34.21", "1:04.50", "9.00", "1:00.00"].map(String::from))
        );
    }

    #[test]
    fn days_are_those_of_the_wall_here() {
        let now = noon(1_798_766_793_151.0);
        let says = |ms: f64| day_and_hour(now + ms, now);
        assert_eq!(says(3.0 * HOUR), (String::new(), "3 PM".into()));
        assert_eq!(says(DAY - HOUR + 30.0 * MINUTE), ("tomorrow".into(), "11:30 AM".into()));
        assert_eq!(says(3.0 * DAY).0, DAYS[local(now + 3.0 * DAY).weekday]);
        assert_eq!(says(8.0 * DAY).0, short_day(now + 8.0 * DAY));
        assert_eq!(days_between(now, now + 400.0 * DAY), 400);
        assert_eq!(until(now, now), "12:00 PM");
        assert_eq!([day_of("2026-12-05"), day_of("soon")], ["Dec 5, 2026", "soon"]);
    }
}
