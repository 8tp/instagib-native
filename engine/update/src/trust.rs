//! Whose signature counts, and the one place new versions come from. Neither can be set from
//! outside: no option, no file and no variable of the system reaches this.

use std::fmt;

use ed25519_dalek::{Signature, VerifyingKey};
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};

use crate::hex;
use crate::names::{CHANNEL, EVER, FOLDER, KEYS, ORIGIN};

/// One public half. What is signed with one kind of key never counts for a key of the other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicKey {
    /// The spare, which lies in a file.
    Ed25519(VerifyingKey),
    /// The release key, which the chip of a Mac made and keeps: it knows no other kind. This is the
    /// point, uncompressed. The signature is over the SHA-256, 32 bytes of r and 32 of s.
    P256([u8; 65]),
}

/// Half the order of P-256. With s there is always a second signature that fits, n - s, and only the
/// lower one counts.
const HALF_ORDER: [u8; 32] = [
    0x7f, 0xff, 0xff, 0xff, 0x80, 0x00, 0x00, 0x00, 0x7f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xde, 0x73, 0x7d,
    0x56, 0xd3, 0x8b, 0xcf, 0x42, 0x79, 0xdc, 0xe5, 0x61, 0x7e, 0x31, 0x92, 0xa8,
];

impl PublicKey {
    /// As `KEYS` has it, and nothing else.
    pub fn read(text: &str) -> Option<PublicKey> {
        match text.split_once(':')? {
            ("ed25519", key) => VerifyingKey::from_bytes(&hex::read(key)?).ok().map(PublicKey::Ed25519),
            ("p256", key) => hex::read(key).filter(|point: &[u8; 65]| point[0] == 4).map(PublicKey::P256),
            _ => None,
        }
    }

    /// How the channel names the key it is signed with.
    pub fn id(&self) -> String {
        match self {
            PublicKey::Ed25519(key) => hex::write(&key.as_bytes()[..8]),
            PublicKey::P256(point) => format!("p256-{}", hex::write(&point[1..9])),
        }
    }

    pub fn verifies(&self, bytes: &[u8], signature: &[u8; 64]) -> bool {
        match self {
            PublicKey::Ed25519(key) => key.verify_strict(bytes, &Signature::from_bytes(signature)).is_ok(),
            PublicKey::P256(point) => {
                let key = UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, point);
                signature[32..] <= HALF_ORDER[..] && key.verify(bytes, signature).is_ok()
            }
        }
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PublicKey::Ed25519(key) => write!(f, "ed25519:{}", hex::write(key.as_bytes())),
            PublicKey::P256(point) => write!(f, "p256:{}", hex::write(point)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Trust {
    keys: Vec<PublicKey>,
    /// Each key that ever counted, and behind it all that end it.
    ever: Vec<PublicKey>,
    origin: String,
    folder: String,
    name: String,
}

impl Trust {
    pub fn ours() -> Trust {
        let read = |list: &[&str]| list.iter().filter_map(|key| PublicKey::read(key)).collect::<Vec<_>>();
        let lists: Vec<_> = EVER.iter().map(|list| read(list)).collect();
        Trust {
            keys: read(KEYS),
            ever: in_order(&lists),
            origin: ORIGIN.into(),
            folder: FOLDER.into(),
            name: CHANNEL.into(),
        }
    }

    /// What this program goes by: ours, or in one that was built for tests what a test hands over.
    pub fn here() -> Trust {
        #[cfg(feature = "trial")]
        if let Some(trust) = Trust::of_test() {
            return trust;
        }
        Trust::ours()
    }

    /// What a program with this trust has in it, letter for letter.
    pub fn marks(&self) -> Vec<String> {
        [self.origin.clone(), self.folder.clone()].into_iter().chain(self.keys()).collect()
    }

    /// As `KEYS` has them, in this order.
    pub fn keys(&self) -> impl Iterator<Item = String> + '_ {
        self.keys.iter().map(PublicKey::to_string)
    }

    /// Of a test, with keys and a server made for it.
    #[cfg(any(test, feature = "trial"))]
    pub fn of(keys: Vec<PublicKey>, origin: &str) -> Trust {
        Trust::after(&[], keys, origin)
    }

    /// The same for an app that came after others, with their lists of keys.
    #[cfg(any(test, feature = "trial"))]
    pub fn after(before: &[Vec<PublicKey>], keys: Vec<PublicKey>, origin: &str) -> Trust {
        let lists: Vec<_> = before.iter().cloned().chain([keys.clone()]).collect();
        Trust { keys, ever: in_order(&lists), origin: origin.into(), folder: "test".into(), name: "test".into() }
    }

    /// For a program a test starts, which hands both over with it.
    #[cfg(feature = "trial")]
    pub fn of_test() -> Option<Trust> {
        let text = std::env::var("AIM_TRIAL").ok()?;
        let (origin, keys) = text.split_once(' ')?;
        let keys = keys.split(' ').map(PublicKey::read);
        Some(Trust::of(keys.collect::<Option<_>>()?, origin))
    }

    /// Without any, no release was ever made, and no channel counts.
    pub fn has_keys(&self) -> bool {
        !self.keys.is_empty()
    }

    pub fn key(&self, id: &str) -> Option<&PublicKey> {
        self.keys.iter().find(|key| key.id() == id)
    }

    /// A key with a higher one ends this one. The same in every app that knows the key, whether that still
    /// trusts it or not. `None`: this app is older than the key.
    pub fn rank(&self, id: &str) -> Option<usize> {
        self.ever.iter().position(|key| key.id() == id)
    }

    /// For what was signed when it was still ours, such as the release before a change of keys. No app goes by
    /// this.
    pub fn with_former(&self) -> Trust {
        Trust { keys: self.ever.clone(), ..self.clone() }
    }

    /// Whether the keys are the newest list there ever was.
    pub fn is_in_order(&self) -> bool {
        let ranks: Vec<_> = self.keys.iter().map(|key| self.rank(&key.id())).collect();
        ranks.is_sorted() && ranks.last() == Some(&self.ever.len().checked_sub(1)) && !ranks.contains(&None)
    }

    /// The one no other ends: the spare.
    pub fn last(&self) -> Option<&PublicKey> {
        self.keys.last()
    }

    pub fn channel_name(&self) -> &str {
        &self.name
    }

    /// The folder on the server, which only the release tool needs by itself.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    /// The address of a file beside the channel. Paths come out of `channel::open` alone, which has
    /// seen to it that they stay there.
    pub fn address(&self, path: &str) -> String {
        format!("{}/{}/{path}", self.origin, self.folder)
    }

    pub fn is_https(&self) -> bool {
        self.origin.starts_with("https://")
    }
}

/// What a test of the release tool signs with where the owner has a key in the chip of a Mac.
pub fn key_of_test() -> Option<std::path::PathBuf> {
    #[cfg(feature = "trial")]
    return std::env::var_os("AIM_TRIAL_KEY").map(Into::into);
    #[cfg(not(feature = "trial"))]
    None
}

/// One row of all the lists. What is new in a list stands behind everything that was there before: nobody
/// puts a new key in front of a known one (see the test below).
fn in_order(lists: &[Vec<PublicKey>]) -> Vec<PublicKey> {
    let mut all: Vec<PublicKey> = Vec::new();
    for key in lists.iter().flatten() {
        if !all.contains(key) {
            all.push(key.clone());
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether apps with `old` can be led to `new`, and no key that was given up counts again.
    fn follows(new: &[&str], old: &[&str]) -> Result<(), &'static str> {
        let known: Vec<Option<usize>> = new.iter().map(|key| old.iter().position(|k| k == key)).collect();
        if known.first().copied().flatten().is_none() {
            return Err("apps with the old list do not know the key the next releases are signed with");
        }
        let kept: Vec<usize> = known.into_iter().flatten().collect();
        if kept.is_sorted() { Ok(()) } else { Err("a key that ended another one is ended by it now") }
    }

    #[test]
    fn a_change_of_keys_loses_no_player_and_brings_no_key_back() {
        if EVER.is_empty() && KEYS.is_empty() {
            return;
        }
        assert_eq!(EVER.last().copied(), Some(KEYS), "add the new list to EVER, below the others");
        assert!(Trust::ours().is_in_order());
        for (i, new) in EVER.iter().enumerate().skip(1) {
            follows(new, EVER[i - 1]).unwrap();
            let gone = EVER[..i].iter().flat_map(|list| list.iter()).filter(|key| !EVER[i - 1].contains(key));
            assert!(gone.clone().all(|key| !new.contains(key)), "a key that was given up is back");
        }
        // The release key was stolen: the spare takes its place, with a new spare behind it.
        assert_eq!(follows(&["b", "c"], &["a", "b"]), Ok(()));
        // The spare was lost, and there is another one.
        assert_eq!(follows(&["a", "c"], &["a", "b"]), Ok(()));
        assert!(follows(&["c", "b"], &["a", "b"]).is_err(), "a new key in front");
        assert!(follows(&["b", "a"], &["a", "b"]).is_err(), "the stolen one behind the spare, where it outranks it");
    }

    #[test]
    fn a_player_trusts_two_keys_and_one_place() {
        let ours = Trust::ours();
        assert_eq!(ours.keys.len(), KEYS.len(), "a key that is none");
        assert!(ours.is_https() && ours.address("channel.json").starts_with(ORIGIN));
        // Before the first release there is none. The release tool sees to it that there are two then.
        if !ours.has_keys() {
            return assert_eq!((ours.last(), ours.rank("")), (None, None));
        }
        assert_ne!(ours.keys[0].id(), ours.keys[1].id());
        assert!(ours.keys().eq(KEYS.iter().map(ToString::to_string)), "programs are searched for this text");
        for (key, text) in ours.keys.iter().zip(KEYS) {
            assert_eq!((ours.key(&key.id()), key.to_string().as_str()), (Some(key), *text));
            assert!(!matches!(key, PublicKey::Ed25519(key) if key.is_weak()));
        }
        assert_eq!(ours.rank(""), None);
        assert!(ours.rank(&ours.keys[0].id()) < ours.rank(&ours.keys[1].id()));
    }

    /// Apps of every age say the same of two keys they both know.
    #[test]
    fn a_key_keeps_its_place_in_later_apps() {
        let [a, b, c, d] = [1, 2, 3, 4].map(|seed| crate::testing::Signer::new(seed).key());
        let lists = [vec![a.clone(), b.clone()], vec![b.clone(), c.clone()], vec![b.clone(), d.clone()]];
        let apps: Vec<_> =
            (0..lists.len()).map(|n| Trust::after(&lists[..n], lists[n].clone(), "http://none")).collect();
        let ranks = |trust: &Trust| [&a, &b, &c, &d].map(|key| trust.rank(&key.id()));
        assert_eq!(ranks(&apps[0]), [Some(0), Some(1), None, None]);
        assert_eq!(ranks(&apps[1]), [Some(0), Some(1), Some(2), None]);
        assert_eq!(ranks(&apps[2]), [Some(0), Some(1), Some(2), Some(3)]);
        assert!(apps.iter().all(Trust::is_in_order));
        assert!(apps[1].key(&a.id()).is_none() && apps[1].with_former().key(&a.id()).is_some());
        assert!(!Trust { ever: vec![a.clone()], ..apps[0].clone() }.is_in_order(), "forgotten in EVER");
    }

    #[test]
    fn a_key_says_which_kind_it_is() {
        let point = format!("04{}", "ab".repeat(64));
        let spare = "ed25519:8a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c";
        let good = [spare.to_string(), format!("p256:{point}")];
        good.iter().for_each(|text| assert_eq!(PublicKey::read(text).unwrap().to_string(), *text));
        for bad in [
            spare.trim_start_matches("ed25519:"),
            &spare.replace("ed25519", "p256"),
            &format!("ed25519:{point}"),
            &format!("p256:02{}", "ab".repeat(32)),
            &format!("p256:05{}", "ab".repeat(64)),
            &format!("P256:{point}"),
            &format!("rsa:{point}"),
            "p256:",
            "",
        ] {
            assert_eq!(PublicKey::read(bad), None, "{bad}");
        }
    }
}
