//! Numbers and names as the range writes them, and what of them stands in `content.json`.

use std::collections::HashMap;
use std::fmt;
use std::sync::OnceLock;

use serde::Deserialize;

/// A weekly challenge: what it is called, and how it goes.
#[derive(Debug, Default, Deserialize)]
pub struct Challenge {
    pub name: String,
    pub how: String,
}

#[derive(Debug)]
pub struct Words {
    challenges: HashMap<String, Challenge>,
    /// "Bronze", after an empty one.
    pub medals: Vec<String>,
    /// The coins for each medal of the week, none first.
    pub coins: Vec<u64>,
}

impl Words {
    pub fn challenge(&self, id: &str) -> &Challenge {
        static NONE: Challenge = Challenge { name: String::new(), how: String::new() };
        self.challenges.get(id).unwrap_or(&NONE)
    }
}

pub fn words() -> &'static Words {
    static ALL: OnceLock<Words> = OnceLock::new();
    ALL.get_or_init(|| {
        #[derive(Deserialize)]
        struct People {
            weekly: HashMap<String, Challenge>,
        }
        #[derive(Deserialize)]
        struct Career {
            weekly: Medals,
        }
        #[derive(Deserialize)]
        struct Medals {
            medals: Vec<String>,
        }
        #[derive(Deserialize)]
        struct Economy {
            #[serde(rename = "WEEKLY_MEDAL_CREDITS")]
            coins: Vec<u64>,
        }
        let all = ig_items::all();
        // They are part of the program, and a test reads them.
        let broken = "content.json is what the exporter writes";
        Words {
            challenges: all.part::<People>("people").expect(broken).weekly,
            medals: all.part::<Career>("career").expect(broken).weekly.medals,
            coins: all.part::<Economy>("economy").expect(broken).coins,
        }
    })
}

/// A run over the course: "34.21", or "1:04.50".
#[derive(Clone, Copy, Debug)]
pub struct RunTime(pub f64);

impl fmt::Display for RunTime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let hundredths = (self.0 * 100.0).round() as i64;
        let (m, s, rest) = (hundredths / 6000, hundredths / 100 % 60, hundredths % 100);
        if m > 0 { write!(f, "{m}:{s:02}.{rest:02}") } else { write!(f, "{s}.{rest:02}") }
    }
}

/// Seconds on the course, hits everywhere else.
#[derive(Clone, Copy, Debug)]
pub struct Score(pub f64, pub bool);

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.1 { RunTime(self.0).fmt(f) } else { write!(f, "{}", self.0) }
    }
}

/// "1st", "2nd", "11th".
#[derive(Clone, Copy, Debug)]
pub struct Nth(pub u32);

impl fmt::Display for Nth {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let end = match (self.0 % 100, self.0 % 10) {
            (11..=13, _) => "th",
            (_, 1) => "st",
            (_, 2) => "nd",
            (_, 3) => "rd",
            _ => "th",
        };
        write!(f, "{}{end}", self.0)
    }
}

/// With its sign, and a true minus.
#[derive(Clone, Copy, Debug)]
pub struct Signed(pub f64, pub usize);

impl fmt::Display for Signed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}{:.*}", if self.0 > 0.0 { '+' } else { '−' }, self.1, self.0.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_look_as_on_the_web() {
        let said = [RunTime(34.207).to_string(), RunTime(64.5).to_string(), RunTime(59.999).to_string()];
        assert_eq!(said, ["34.21", "1:04.50", "1:00.00"]);
        assert_eq!(
            [1, 2, 3, 4, 11, 12, 13, 21, 112].map(|n| Nth(n).to_string()).join(" "),
            "1st 2nd 3rd 4th 11th 12th 13th 21st 112th"
        );
        assert_eq!(
            [Signed(-0.254, 2), Signed(0.0, 2), Signed(8.0, 0)].map(|n| n.to_string()).join(" "),
            "−0.25 −0.00 +8"
        );
        assert_eq!(Score(21.0, false).to_string(), "21");
    }

    #[test]
    fn every_week_has_its_words() {
        for turn in &crate::tables::tables().weekly.turn {
            let c = words().challenge(&turn.id);
            assert!(!c.name.is_empty() && !c.how.is_empty(), "{}", turn.id);
        }
        assert_eq!((words().medals.len(), words().coins.len()), (5, 5));
    }
}
