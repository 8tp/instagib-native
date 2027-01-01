//! Times in words that only these pages need, as `src/screens/words.ts` and the week's page write them.
//! The rest: `ig_shell::when`.

const DAY: i64 = 86_400_000;

/// A race against bots: "0:41.2".
pub fn run_time(ms: f64) -> String {
    let tenths = (ms / 100.0).round() as i64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// Day and month of a time, in the week's own zone: "14 Dec".
pub fn day(ms: f64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sept", "Oct", "Nov", "Dec"];
    let (_, month, day) = date((ms as i64).div_euclid(DAY));
    format!("{day} {}", MONTHS[month - 1])
}

/// Year, month and day of a day since 1970, by the calendar we have.
fn date(days: i64) -> (i64, usize, i64) {
    // Counted from 1 March of the year 0, so that the leap day is the last of its year.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let in_era = z.rem_euclid(146_097);
    let year = (in_era - in_era / 1460 + in_era / 36_524 - in_era / 146_096) / 365;
    let in_year = in_era - (365 * year + year / 4 - year / 100);
    let m = (5 * in_year + 2) / 153;
    let (day, month) = (in_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    (year + era * 400 + i64::from(month <= 2), month as usize, day)
}

/// When a week begins: the first one on Monday, 5 January 1970.
pub fn week_start(week: u32) -> f64 {
    (4 + 7 * i64::from(week)) as f64 * DAY as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_in_the_web_game() {
        assert_eq!([41_234.0, 61_990.0].map(run_time), ["0:41.2", "1:02.0"]);
    }

    #[test]
    fn weeks_begin_on_mondays() {
        // `weekStart(2972)` is 21 December 2026.
        assert_eq!(day(week_start(2972)), "21 Dec");
        assert_eq!(day(week_start(2973) - 1.0), "27 Dec");
        assert_eq!((date(0), date(11_016), date(20_454)), ((1970, 1, 1), (2000, 2, 29), (2026, 1, 1)));
    }
}
