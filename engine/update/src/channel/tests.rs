use super::*;
use crate::testing::{Signer, noise, written};
use crate::trust::PublicKey;

fn ours() -> (Signer, Trust) {
    let signer = Signer::new(1);
    let trust = signer.trust("http://none");
    (signer, trust)
}

#[test]
fn a_signed_channel_opens() {
    let (signer, trust) = ours();
    let channel = open(&signer.seal(&written(7, "0.0.2", b"new")), &trust).unwrap();
    assert_eq!((channel.serial, channel.version, channel.share, channel.paused), (7, Version(0, 0, 2), 100, false));
    assert_eq!((channel.notes.en.len(), channel.notes.ja.len()), (1, 1));
    let package = channel.package(crate::SYSTEM).unwrap();
    assert_eq!((package.size, package.build.as_str()), (3, "abcdef1"));
    assert_eq!(channel.package("amiga"), None);
}

/// Every byte of the file, one at a time, and every length.
#[test]
fn a_damaged_channel_is_refused() {
    [Signer::new(1), Signer::chip()].into_iter().for_each(damaged);
}

fn damaged(signer: Signer) {
    let trust = signer.trust("http://none");
    let good = signer.seal(&written(7, "0.0.2", b"new"));
    let whole = open(&good, &trust).unwrap();
    for at in 0..good.len() {
        for bit in [0x01, 0x20, 0x80] {
            let mut bad = good.clone();
            bad[at] ^= bit;
            assert!(open(&bad, &trust).is_err(), "byte {at}, bit {bit:#x}");
        }
        assert!(open(&good[..at], &trust).is_err(), "cut at {at}");
    }
    let mut longer = good.clone();
    longer.extend(b"\n  ");
    assert_eq!(open(&longer, &trust), Ok(whole), "space after it is no harm");
    longer.extend(b"{}");
    assert_eq!(open(&longer, &trust), Err(Refusal::NoEnvelope));
}

#[test]
fn a_foreign_key_opens_nothing() {
    foreign(Signer::new(1), Signer::new(2));
    foreign(Signer::chip(), Signer::chip());
    // Another kind of key, named as ours: its signature is as long.
    foreign(Signer::new(1), Signer::chip());
    foreign(Signer::chip(), Signer::new(2));
}

fn foreign(signer: Signer, theirs: Signer) {
    let trust = signer.trust("http://none");
    let good = written(7, "0.0.2", b"new");
    assert_eq!(open(&theirs.seal(&good), &trust), Err(Refusal::ForeignKey));
    // Signed by them, and sent as ours.
    let mut mixed: Envelope = serde_json::from_slice(&theirs.seal(&good)).unwrap();
    mixed.key_id = signer.key().id();
    assert_eq!(open(&serde_json::to_vec(&mixed).unwrap(), &trust), Err(Refusal::WrongSignature));
    // Our signature, over something else.
    let ours: Envelope = serde_json::from_slice(&signer.seal(&written(8, "0.0.3", b"other"))).unwrap();
    mixed.signature = ours.signature;
    assert_eq!(open(&serde_json::to_vec(&mixed).unwrap(), &trust), Err(Refusal::WrongSignature));
    // The key of the tests is none of the app's.
    assert_eq!(open(&signer.seal(&good), &Trust::ours()), Err(Refusal::ForeignKey));
}

/// The early channel at the address of the public one, both of them ours.
#[test]
fn another_of_our_channels_is_none_for_this_app() {
    let (signer, trust) = ours();
    let good = written(7, "0.0.2", b"new");
    for name in ["early", "public", "", "Test"] {
        let other = Written { channel: name.into(), ..good.clone() };
        assert_eq!(open(&signer.seal(&other), &trust), Err(Refusal::Odd("it is another of our channels")), "{name}");
    }
    assert!(open(&signer.seal(&good), &trust).is_ok());
}

/// Whatever else we sign with this key one day, it is no channel.
#[test]
fn a_signature_is_for_one_purpose() {
    let (signer, trust) = ours();
    let payload = serde_json::to_vec(&written(7, "0.0.2", b"new")).unwrap();
    let mut envelope: Envelope = serde_json::from_slice(&signer.seal_bytes(&payload)).unwrap();
    for bare in [payload.clone(), [&b"instagib update channel 2\n"[..], &payload].concat()] {
        envelope.signature = STANDARD.encode(signer.sign(&bare));
        assert_eq!(open(&serde_json::to_vec(&envelope).unwrap(), &trust), Err(Refusal::WrongSignature));
    }
}

/// The key of a small group signs everything at once, which only the strict check sees.
#[test]
fn a_signature_that_fits_everything_fits_nothing() {
    let weak = ed25519_dalek::VerifyingKey::from_bytes(&{
        let mut one = [0; 32];
        one[0] = 1;
        one
    });
    let weak = weak.unwrap();
    let mut signature = [0; 64];
    signature[0] = 1;
    let payload = serde_json::to_vec(&written(7, "0.0.2", b"new")).unwrap();
    let signature_there = ed25519_dalek::Signature::from_bytes(&signature);
    use ed25519_dalek::Verifier;
    assert!(weak.verify(&signed(&payload), &signature_there).is_ok(), "the loose check takes it");
    let weak = PublicKey::Ed25519(weak);
    let envelope =
        Envelope { key_id: weak.id(), signature: STANDARD.encode(signature), payload: STANDARD.encode(&payload) };
    let trust = Trust::of(vec![weak], "http://none");
    assert_eq!(open(&serde_json::to_vec(&envelope).unwrap(), &trust), Err(Refusal::WrongSignature));
}

/// An app with one key of each kind: a signature counts for the key it was made with alone.
#[test]
fn a_signature_of_one_kind_is_none_of_the_other() {
    let (chip, seed) = (Signer::chip(), Signer::new(1));
    let trust = chip.trust_with(&seed, "http://none");
    let good = written(7, "0.0.2", b"new");
    for (one, other) in [(&chip, &seed), (&seed, &chip)] {
        assert_eq!(open(&one.seal(&good), &trust).unwrap().key, one.key().id());
        let mut mixed: Envelope = serde_json::from_slice(&one.seal(&good)).unwrap();
        mixed.key_id = other.key().id();
        assert_eq!(open(&serde_json::to_vec(&mixed).unwrap(), &trust), Err(Refusal::WrongSignature));
    }
}

/// Of the two signatures that fit, r and s or r and n - s, only one counts, and none that is out of
/// range or of another shape.
#[test]
fn a_chips_signature_has_one_form() {
    let chip = Signer::chip();
    let trust = chip.trust("http://none");
    let payload = serde_json::to_vec(&written(7, "0.0.2", b"new")).unwrap();
    let mut envelope: Envelope = serde_json::from_slice(&chip.seal_bytes(&payload)).unwrap();
    let mut with = |signature: &[u8]| {
        envelope.signature = STANDARD.encode(signature);
        open(&serde_json::to_vec(&envelope).unwrap(), &trust).map(drop)
    };
    let mut seen = [0; 2];
    while seen.contains(&0) {
        let signature = chip.sign_as_it_comes(&signed(&payload));
        // The middle is half the order, so the highest bit tells the two apart nearly always.
        let is_low = signature[32] < 0x7f;
        if !is_low && signature[32] < 0x80 {
            continue;
        }
        seen[usize::from(is_low)] += 1;
        assert_eq!(with(&signature), if is_low { Ok(()) } else { Err(Refusal::WrongSignature) });
    }
    let good = chip.sign(&signed(&payload));
    let (r, s) = good.split_at(32);
    for bad in [[&[0; 32], s], [r, &[0; 32]], [&[0xff; 32], s], [r, &[0xff; 32]], [s, r], [&[0; 32], &[0; 32]]] {
        assert_eq!(with(&bad.concat()), Err(Refusal::WrongSignature));
    }
    for odd in [&good[..63], &[&good[..], &[0]].concat(), &[&[0x30, 0x44], &good[..]].concat(), b""] {
        assert_eq!(with(odd), Err(Refusal::NoEnvelope));
    }
    assert_eq!(with(&good), Ok(()));
}

#[test]
fn nothing_is_read_before_the_signature() {
    let (signer, trust) = ours();
    for payload in [&b""[..], b"{", b"[]", b"null", &noise(500)] {
        assert!(matches!(open(&signer.seal_bytes(payload), &trust), Err(Refusal::Odd(_))));
        assert_eq!(open(&Signer::new(2).seal_bytes(payload), &trust), Err(Refusal::ForeignKey));
        let mut envelope: Envelope = serde_json::from_slice(&signer.seal_bytes(payload)).unwrap();
        envelope.signature = STANDARD.encode([0; 64]);
        assert_eq!(open(&serde_json::to_vec(&envelope).unwrap(), &trust), Err(Refusal::WrongSignature));
    }
    for junk in [&b""[..], b"{}", b"<html>Sign in to this network</html>", &noise(5000)] {
        assert_eq!(open(junk, &trust), Err(Refusal::NoEnvelope));
    }
    assert_eq!(open(&vec![b' '; MOST_BYTES + 1], &trust), Err(Refusal::TooLong));
}

#[test]
fn our_own_mistakes_do_not_get_through() {
    let (signer, trust) = ours();
    type Mistake = fn(&mut Written);
    let mistakes: &[(&str, Mistake)] = &[
        ("schema", |w| w.schema = 2),
        ("serial", |w| w.serial = 0),
        ("version", |w| w.version = "0.0.2-beta".into()),
        ("date", |w| w.date = "25.12.2026".into()),
        ("share", |w| w.share = 101),
        ("a long line", |w| w.notes.en = vec!["a".repeat(MOST_LETTERS + 1)]),
        ("many lines", |w| w.notes.ja = vec!["a".into(); MOST_LINES + 1]),
        ("two lines in one", |w| w.notes.en = vec!["a\nb".into()]),
        ("no packages", |w| w.packages.clear()),
        ("one system twice", |w| w.packages.push(w.packages[0].clone())),
        ("an empty package", |w| w.packages[0].size = 0),
        ("a huge package", |w| w.packages[0].size = MOST_PACKAGE + 1),
        ("a short hash", |w| w.packages[0].sha256 = "ab".into()),
        ("a loud hash", |w| w.packages[0].sha256 = "AB".repeat(32)),
        ("no build", |w| w.packages[0].build = "dev".into()),
        ("a strange system", |w| w.packages[0].system = "windows x64".into()),
    ];
    for (what, mistake) in mistakes {
        let mut written = written(7, "0.0.2", b"new");
        mistake(&mut written);
        assert!(matches!(open(&signer.seal(&written), &trust), Err(Refusal::Odd(_))), "{what}");
    }
}

#[test]
fn a_package_lies_beside_its_channel() {
    let (signer, trust) = ours();
    let far = [
        "https://example.com/a.zip",
        "//example.com/a.zip",
        "/a.zip",
        "../a.zip",
        "a/../../b.zip",
        "a/./b.zip",
        "a//b.zip",
        "a/",
        "",
        "a\\b.zip",
        "%2e%2e/a.zip",
        "a.zip?x=1",
        "a.zip#x",
        "a@b/c.zip",
        "a:80/c.zip",
        "a b.zip",
        ".hidden/a.zip",
        "a/b/c/d/e.zip",
        "ａ.zip",
    ];
    for path in far {
        let mut written = written(7, "0.0.2", b"new");
        written.packages[0].path = path.into();
        assert!(matches!(open(&signer.seal(&written), &trust), Err(Refusal::Odd(_))), "{path}");
    }
    let near = "0.0.2-1a2b3c4/Instagib-Arena-0.0.2-1a2b3c4-windows-x64.zip";
    let mut written = written(7, "0.0.2", b"new");
    written.packages[0].path = near.into();
    let channel = open(&signer.seal(&written), &trust).unwrap();
    assert_eq!(trust.address(&channel.packages()[0].path), format!("http://none/test/{near}"));
}

/// A field a later version adds must not lock older apps out.
#[test]
fn a_field_more_is_no_harm() {
    let (signer, trust) = ours();
    let mut value = serde_json::to_value(written(7, "0.0.2", b"new")).unwrap();
    value["since"] = serde_json::json!({ "windows": 11 });
    value["packages"][0]["also"] = 1.into();
    assert!(open(&signer.seal_bytes(&serde_json::to_vec(&value).unwrap()), &trust).is_ok());
}
