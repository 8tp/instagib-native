//! `1.2.3` and nothing else, so that there is only one way to say which version is newer.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version(pub u32, pub u32, pub u32);

impl FromStr for Version {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Version, &'static str> {
        const WRONG: &str = "a version is three numbers";
        let mut parts = text.split('.').map(|part| {
            let plain = part.len() <= 6 && part.bytes().all(|b| b.is_ascii_digit());
            let shortest = part == "0" || !part.starts_with('0');
            if plain && shortest { part.parse().map_err(|_| WRONG) } else { Err(WRONG) }
        });
        let mut next = || parts.next().unwrap_or(Err(WRONG));
        let version = Version(next()?, next()?, next()?);
        if parts.next().is_some() { Err(WRONG) } else { Ok(version) }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl TryFrom<String> for Version {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Version, &'static str> {
        text.parse()
    }
}

impl From<Version> for String {
    fn from(version: Version) -> String {
        version.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_one_order_and_one_spelling() {
        let all = ["0.0.1", "0.0.2", "0.0.10", "0.1.0", "0.9.99", "1.0.0", "10.0.0"];
        let read: Vec<Version> = all.iter().map(|v| v.parse().unwrap()).collect();
        assert!(read.is_sorted_by(|a, b| a < b));
        assert_eq!(read.iter().map(Version::to_string).collect::<Vec<_>>(), all);
        for wrong in
            ["", "1", "1.2", "1.2.3.4", "01.2.3", "1.2.03", "+1.2.3", "1.2.-3", " 1.2.3", "1.2.3\n", "1.2.3-rc1"]
        {
            assert!(wrong.parse::<Version>().is_err(), "{wrong:?}");
        }
        assert!("1.2.9999999".parse::<Version>().is_err());
    }
}
