//! What counts as our channel, as a list that others can go by: the website reads the same file for
//! its download page, and must not show one that no game would follow. `tests/channel-cases.json` lies
//! in both repositories, letter for letter (there `tests/fixtures/app-channel.json`).
//!
//! After a change of the rules: `cargo test -p aim-update write_the_cases -- --ignored`, and copy it.

use serde_json::{Value, json};

use super::*;
use crate::testing::Signer;
use crate::trust::PublicKey;

#[derive(Serialize, Deserialize)]
struct Cases {
    /// What the channel must say it is.
    channel: String,
    keys: Vec<String>,
    cases: Vec<Case>,
}

#[derive(Serialize, Deserialize)]
struct Case {
    what: String,
    counts: bool,
    file: String,
}

#[test]
fn every_case_ends_as_the_list_says() {
    let Cases { channel, keys, cases } = serde_json::from_str(include_str!("../../tests/channel-cases.json")).unwrap();
    let trust = Trust::of(keys.iter().map(|key| PublicKey::read(key).unwrap()).collect(), "http://none");
    assert_eq!(channel, trust.channel_name());
    assert!(cases.iter().filter(|case| case.counts).count() > 10 && cases.len() > 60);
    for Case { what, counts, file } in cases {
        let found = open(file.as_bytes(), &trust);
        assert_eq!(found.is_ok(), counts, "{what}: {found:?}");
    }
}

fn plain() -> Value {
    let package = |system: &str, path: &str| {
        let (sha256, build) = ("0123456789abcdef".repeat(4), "1a2b3c4");
        json!({ "system": system, "path": path, "size": 21_000_000, "sha256": sha256, "build": build })
    };
    json!({
        "schema": 1, "channel": "test", "serial": 7, "version": "1.2.0", "date": "2027-01-05",
        "notes": { "en": ["Faster"], "ja": ["速い"] }, "share": 10, "paused": false, "least": "1.0.0",
        "packages": [
            package("windows-x64", "1.2.0-1a2b3c4/Instagib-Arena-1.2.0-windows-x64.zip"),
            package("windows-x64-setup", "1.2.0-1a2b3c4/Instagib-Arena-Setup.exe"),
            package("macos-arm64", "1.2.0-1a2b3c4/Instagib-Arena-1.2.0-macos-arm64.zip"),
        ],
    })
}

/// The plain one with something else in one place. `Null`: without it.
fn with(at: &str, other: Value) -> Value {
    let mut all = plain();
    let (parent, name) = at.rsplit_once('/').unwrap();
    let parent = all.pointer_mut(parent).unwrap();
    match (parent, name.parse::<usize>()) {
        (Value::Array(list), Ok(n)) => list[n] = other,
        (Value::Object(map), _) if other.is_null() => drop(map.remove(name).unwrap()),
        (Value::Object(map), _) => drop(map.insert(name.into(), other)),
        _ => unreachable!(),
    }
    all
}

fn packages(count: usize) -> Value {
    let one = plain()["packages"][0].clone();
    let named = |n: usize| {
        let mut one = one.clone();
        one["system"] = format!("system-{n}").into();
        one
    };
    (0..count).map(named).collect()
}

#[test]
#[ignore = "writes the list"]
fn write_the_cases() {
    let (chip, seed, foreign) = (Signer::chip(), Signer::new(1), Signer::new(2));
    let mut cases = Vec::new();
    let mut add = |what: &str, counts: bool, file: Vec<u8>| {
        let (what, file) = (what.into(), String::from_utf8(file).unwrap());
        cases.push(Case { what, counts, file });
    };
    let sealed = |value: &Value| seed.seal_bytes(&serde_json::to_vec(value).unwrap());

    add("signed by the chip", true, chip.seal_bytes(&serde_json::to_vec(&plain()).unwrap()));
    add("signed by the spare", true, sealed(&plain()));
    add("space after it", true, [sealed(&plain()), b"\n \n".to_vec()].concat());
    for (what, at, other) in [
        ("a field more", "/since", json!({ "windows": 11 })),
        ("a field more in a package", "/packages/0/also", json!(1)),
        ("without least", "/least", Value::Null),
        ("least is nothing", "/least", json!("")),
        ("least is this one", "/least", json!("1.2.0")),
        ("without Japanese", "/notes/ja", Value::Null),
        ("no notes at all", "/notes/en", json!([])),
        ("twelve lines", "/notes/en", json!(vec!["a"; 12])),
        ("a line of 240 signs", "/notes/en", json!(["速".repeat(240)])),
        ("for nobody yet", "/share", json!(0)),
        ("for all", "/share", json!(100)),
        ("paused", "/paused", json!(true)),
        ("long numbers", "/version", json!("123456.0.999999")),
        ("a high serial", "/serial", json!(4_000_000_000_u64)),
        ("another system", "/packages/0/system", json!("playstation-5")),
        ("eight packages", "/packages", packages(8)),
        ("the largest package", "/packages/0/size", json!(MOST_PACKAGE)),
        ("four names deep", "/packages/0/path", json!("a/b/c/d.zip")),
        ("a name of 120 letters", "/packages/0/path", json!("a".repeat(120))),
        ("beside the channel", "/packages/0/path", json!("-_a.zip")),
        ("the keys of what it leads to", "/keys", json!(["ed25519:00", "another kind"])),
        ("an empty list of keys", "/keys", json!([])),
        ("a whole build", "/packages/0/build", json!("0123456789abcdef0123456789ABCDEF01234567")),
    ] {
        add(what, true, sealed(&with(at, other)));
    }

    for (what, at, other) in [
        ("another schema", "/schema", json!(2)),
        ("no schema", "/schema", Value::Null),
        ("another channel", "/channel", json!("early")),
        ("serial 0", "/serial", json!(0)),
        ("a serial below nothing", "/serial", json!(-1)),
        ("half a serial", "/serial", json!(1.5)),
        ("a serial in words", "/serial", json!("7")),
        ("no serial", "/serial", Value::Null),
        ("two numbers", "/version", json!("1.2")),
        ("four numbers", "/version", json!("1.2.0.1")),
        ("a zero in front", "/version", json!("1.02.0")),
        ("seven figures", "/version", json!("1.1000000.0")),
        ("a beta", "/version", json!("1.2.0-beta")),
        ("a line after the version", "/version", json!("1.2.0\n")),
        ("no version", "/version", Value::Null),
        ("too old for the server itself", "/least", json!("1.2.1")),
        ("least in words", "/least", json!("new")),
        ("a date the other way round", "/date", json!("05-01-2027")),
        ("a date in words", "/date", json!("5 January")),
        ("a share of 101", "/share", json!(101)),
        ("a share below nothing", "/share", json!(-1)),
        ("no share", "/share", Value::Null),
        ("paused in words", "/paused", json!("no")),
        ("no word about a pause", "/paused", Value::Null),
        ("no notes", "/notes", Value::Null),
        ("no English", "/notes/en", Value::Null),
        ("thirteen lines", "/notes/en", json!(vec!["a"; 13])),
        ("a line of 241 signs", "/notes/en", json!(["a".repeat(241)])),
        ("an empty line", "/notes/en", json!([""])),
        ("two lines in one", "/notes/en", json!(["a\nb"])),
        ("a sign that is none in Japanese", "/notes/ja", json!(["a\u{9f}"])),
        ("keys in words", "/keys", json!("one")),
        ("a key that is a number", "/keys", json!([1])),
        ("no packages", "/packages", json!([])),
        ("nine packages", "/packages", packages(9)),
        ("packages in words", "/packages", json!("all")),
        ("a package that is nothing", "/packages/0", Value::Null),
        ("one system twice", "/packages/1", plain()["packages"][0].clone()),
        ("a system with a space", "/packages/0/system", json!("windows x64")),
        ("a hidden system", "/packages/0/system", json!(".windows")),
        ("no system", "/packages/0/system", Value::Null),
        ("an empty package", "/packages/0/size", json!(0)),
        ("half a byte", "/packages/0/size", json!(1.5)),
        ("a size in words", "/packages/0/size", json!("21 MB")),
        ("a huge package", "/packages/0/size", json!(MOST_PACKAGE + 1)),
        ("a short hash", "/packages/0/sha256", json!("ab")),
        ("a loud hash", "/packages/0/sha256", json!("AB".repeat(32))),
        ("no hash", "/packages/0/sha256", Value::Null),
        ("a build that is none", "/packages/0/build", json!("dev")),
        ("a build of six", "/packages/0/build", json!("abcdef")),
        ("a build of 41", "/packages/0/build", json!("a".repeat(41))),
        ("another host", "/packages/0/path", json!("https://example.com/a.zip")),
        ("another host without a scheme", "/packages/0/path", json!("//example.com/a.zip")),
        ("from the top", "/packages/0/path", json!("/a.zip")),
        ("one up", "/packages/0/path", json!("../a.zip")),
        ("down and up", "/packages/0/path", json!("a/../../b.zip")),
        ("nothing between", "/packages/0/path", json!("a//b.zip")),
        ("a folder", "/packages/0/path", json!("a/")),
        ("no path", "/packages/0/path", json!("")),
        ("a path with a space", "/packages/0/path", json!("a b.zip")),
        ("a path with a quote", "/packages/0/path", json!("a\"b.zip")),
        ("a path with a question", "/packages/0/path", json!("a.zip?x=1")),
        ("a hidden folder", "/packages/0/path", json!(".a/b.zip")),
        ("five names deep", "/packages/0/path", json!("a/b/c/d/e.zip")),
        ("a name of 121 letters", "/packages/0/path", json!("a".repeat(121))),
    ] {
        add(what, false, sealed(&with(at, other)));
    }

    let mut no_keys = plain();
    no_keys["keys"] = Value::Null;
    add("keys that are nothing", false, sealed(&no_keys));
    add("signed by somebody else", false, foreign.seal_bytes(&serde_json::to_vec(&plain()).unwrap()));
    let whole: Value = serde_json::from_slice(&sealed(&plain())).unwrap();
    let mut change = |what: &str, at: &str, other: Value| {
        let mut all = whole.clone();
        all[at] = other;
        add(what, false, serde_json::to_vec(&all).unwrap());
    };
    let text = |at: &str| whole[at].as_str().unwrap().to_owned();
    change("with the name of the other key", "keyId", chip.key().id().into());
    change("with the name of none", "keyId", "whoever".into());
    change("with the signature of another", "signature", {
        let other = serde_json::to_vec(&with("/serial", json!(8))).unwrap();
        STANDARD.encode(seed.sign(&signed(&other))).into()
    });
    change("signed for something else", "signature", {
        STANDARD.encode(seed.sign(&serde_json::to_vec(&plain()).unwrap())).into()
    });
    change("without a signature", "signature", "".into());
    change("a signature of 63", "signature", STANDARD.encode([1; 63]).into());
    change("the signature on two lines", "signature", format!("{}\n", text("signature")).into());
    change("the payload without its end", "payload", text("payload")[..40].into());
    change("the payload in other letters", "payload", {
        let bytes = STANDARD.decode(text("payload")).unwrap();
        base64::engine::general_purpose::STANDARD_NO_PAD.encode([&bytes[..], b" "].concat()).into()
    });
    for (what, payload) in [
        ("a payload that is null", &b"null"[..]),
        ("a payload that is a list", b"[]"),
        ("half a payload", b"{"),
        ("a payload that is no text", b"{\"\xff\": 1}"),
    ] {
        add(what, false, seed.seal_bytes(payload));
    }
    for (what, file) in [("nothing", ""), ("null", "null"), ("an empty one", "{}"), ("a page", "<html>Sign in</html>")]
    {
        add(what, false, file.into());
    }
    // Of the two signatures that fit, the higher one.
    let payload = serde_json::to_vec(&plain()).unwrap();
    let high = loop {
        let signature = chip.sign_as_it_comes(&signed(&payload));
        if signature[32] >= 0x80 {
            break signature;
        }
    };
    let (key_id, signature) = (chip.key().id(), STANDARD.encode(high));
    let envelope = Envelope { key_id, signature, payload: STANDARD.encode(&payload) };
    add("the other one of two signatures", false, serde_json::to_vec(&envelope).unwrap());

    let all = Cases { channel: "test".into(), keys: vec![chip.public(), seed.public()], cases };
    let place = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/channel-cases.json");
    std::fs::write(place, serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
}
