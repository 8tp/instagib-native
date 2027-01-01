//! What a signed channel means for this copy of the app.

use sha2::{Digest, Sha256};

use crate::{Channel, Package, Version};

#[derive(Clone, Debug)]
pub struct Me {
    pub version: Version,
    pub system: &'static str,
    /// Made up on this computer and never sent anywhere: it settles who is among the first.
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Nothing newer, or nothing for this system.
    Current,
    /// Newer, but not now: it is paused, or others go first.
    Held,
    /// It did not run here before.
    GivenUp,
    Get(Package),
}

/// `asked`: the player pressed the button. That skips the share and an earlier failure, and never a
/// pause. Whoever is too old for the server does not wait for a share either.
pub fn judge(channel: &Channel, me: &Me, gave_up: bool, asked: bool) -> Verdict {
    let newer = channel.version > me.version;
    let Some(package) = channel.package(me.system).filter(|_| newer) else { return Verdict::Current };
    let first = place(&me.id, channel.version) < channel.share || channel.is_needed(me.version);
    match () {
        () if channel.paused => Verdict::Held,
        () if gave_up && !asked => Verdict::GivenUp,
        () if !first && !asked => Verdict::Held,
        () => Verdict::Get(package.clone()),
    }
}

/// 0 to 99, another for each version, so that the same players are not always the first.
fn place(id: &str, version: Version) -> u8 {
    let hash = Sha256::digest(format!("{id} {version}"));
    (u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 100) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::written;

    fn channel(version: &str, share: u8, paused: bool) -> Channel {
        let signer = crate::testing::Signer::new(1);
        let written = crate::channel::Written { share, paused, ..written(3, version, b"x") };
        crate::channel::open(&signer.seal(&written), &signer.trust("http://none")).unwrap()
    }

    fn me(id: u32) -> Me {
        Me { version: Version(0, 0, 9), system: "linux-x64", id: id.to_string() }
    }

    #[test]
    fn only_a_newer_version_is_one() {
        for (version, newer) in [("0.0.8", false), ("0.0.9", false), ("0.0.10", true), ("0.1.0", true)] {
            let verdict = judge(&channel(version, 100, false), &me(1), false, true);
            assert_eq!(matches!(verdict, Verdict::Get(_)), newer, "{version}");
            assert_eq!(verdict == Verdict::Current, !newer, "{version}");
        }
        let elsewhere = Me { system: "no-package", ..me(1) };
        assert_eq!(judge(&channel("1.0.0", 100, false), &elsewhere, false, true), Verdict::Current);
    }

    #[test]
    fn a_pause_stops_everybody_and_a_share_only_those_who_did_not_ask() {
        for asked in [false, true] {
            assert_eq!(judge(&channel("1.0.0", 100, true), &me(1), false, asked), Verdict::Held);
            let none = judge(&channel("1.0.0", 0, false), &me(1), false, asked);
            assert_eq!(matches!(none, Verdict::Get(_)), asked);
            let failed = judge(&channel("1.0.0", 100, false), &me(1), true, asked);
            assert_eq!(failed == Verdict::GivenUp, !asked);
        }
    }

    #[test]
    fn a_tenth_is_a_tenth_and_grows() {
        let get = |share: u8, version: &str| -> Vec<u32> {
            let channel = channel(version, share, false);
            (0..2000).filter(|&id| matches!(judge(&channel, &me(id), false, false), Verdict::Get(_))).collect()
        };
        let (tenth, half) = (get(10, "1.0.0"), get(50, "1.0.0"));
        assert!((140..260).contains(&tenth.len()), "{}", tenth.len());
        assert!(tenth.iter().all(|id| half.contains(id)), "nobody loses it again");
        assert_eq!(get(100, "1.0.0").len(), 2000);
        assert_ne!(tenth, get(10, "1.0.1"), "others are the first next time");
    }
}
