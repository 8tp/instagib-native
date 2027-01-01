use aim_ui::input::{Code, MouseButton};
use aim_ui::widgets::Bind;

use super::*;
use flat::{Flat, fair, sides};
use serde_json::json;
use theme::{Own, Theme, clean_name, read_code, vars, write_code};

fn theirs() -> Value {
    serde_json::from_str(include_str!("from-web.json")).unwrap()
}

/// JavaScript writes 2 where we might have 2.0, and leaves out what is not set.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        _ => a == b,
    }
}

fn read(code: &str) -> Map<String, Value> {
    serde_json::from_slice(&ig_pads::code::read(&code[4..]).unwrap()).unwrap()
}

#[test]
fn a_code_of_the_web_game_means_the_same_and_goes_back() {
    for (n, case) in theirs()["settings"].as_array().unwrap().iter().enumerate() {
        let here = Settings { server: "ws://here".into(), frames: Frames::VSync, bots: 3.0, ..Settings::default() };
        let s = here.with_code(case["code"].as_str().unwrap()).unwrap();
        assert_eq!((s.server.as_str(), s.frames, s.bots), ("ws://here", Frames::VSync, 3.0), "this computer's own");
        let (mut ours, full) = (read(&s.code()), case["full"].as_object().unwrap());
        for (name, want) in full {
            let have = ours.remove(name).unwrap_or_else(|| {
                // What is unset there need not be said. What belongs to an account or a browser is not ours.
                let unset = web::first().get(name).cloned();
                unset.unwrap_or_else(|| want.clone())
            });
            let fine = match name.as_str() {
                // Kept within our limits at once, where a page there does it later.
                "musicVolume" | "gunSize" => true,
                // The sound knows which voice took the place of one there is no more.
                "announcerPack" => true,
                _ => same(&have, want),
            };
            assert!(fine, "{n}: {name} is {have}, and {want} there");
        }
        let more: Vec<_> = ours.iter().filter(|(k, v)| web::first().get(*k).is_none_or(|w| !same(v, w))).collect();
        assert!(more.is_empty(), "{n}: nobody asked for {more:?}");
        // And there and back again it is the same.
        assert_eq!(s.with_code(&s.code()).unwrap(), s, "{n}");
    }
    let s = Settings::default();
    for no in ["", "IGS-", "IGS-%%%", "IGX-e30", "IGS-W10", "é"] {
        assert!(s.with_code(no).is_none() || no == "IGX-e30", "{no}");
    }
    // Names in other letters survive a browser, which writes one byte for each.
    let mut named = Settings::default();
    assert!(theme::add(&mut named, "Ünder 星", theme::READY.sets[1].theme.clone()));
    assert!(named.code().is_ascii() && read(&named.code())["hudThemes"][0]["name"] == "Ünder 星");
    let latin = ig_pads::code::write(b"{\"hudTheme\":\"own-1\",\"hudThemes\":[{\"id\":\"own-1\",\"name\":\"\xdcb\",\"bg\":\"#000000\",\"text\":\"#ffffff\",\"mark\":null,\"opacity\":5}]}");
    assert_eq!(s.with_code(&latin).unwrap().hud.own[0].name, "Üb");
}

#[test]
fn it_comes_as_the_web_game_does_and_older_files_still_count() {
    let s = Settings::default();
    assert_eq!((s.speed, s.numbers, s.hud.ping, s.sound.pages), (false, false, true, true));
    assert_eq!((s.others.outline_color.as_str(), s.others.outline_width), ("#ff2bd6", 1.5));
    assert_eq!((s.walls.colors.as_str(), s.walls.tint.as_str()), ("ink", "#ffffff"));
    assert!(s.pad.is_null() && s.web.is_empty());
    assert_eq!(s.clone().checked(), s, "and all of it is within its limits");
    // A file from before there was any of this.
    let old = r#"{"sensitivity": 1.5, "names": false, "calm": true, "discord": {"on": false}, "crosshair": {"gap": 7},
        "keys": {"Jump": ["KeyJ", null]}, "begun": 9}"#;
    let read: Settings = serde_json::from_str(old).unwrap();
    assert_eq!((read.sensitivity, read.names, read.calm, read.begun), (1.5, false, true, 9));
    assert_eq!((read.gun.clone(), read.hud.clone(), read.sound.clone()), (s.gun, s.hud, s.sound));
    assert_eq!((read.crosshair.gap, read.crosshair.size), (7.0, 6.0));
    assert_eq!(read.keys.action(Bind::Key(Code::KeyG)), Some(Action::Taunt));
}

#[test]
fn themes_and_maps_have_the_same_colours() {
    let theirs = theirs();
    for case in theirs["themes"].as_array().unwrap() {
        let (name, t) = (case["t"]["name"].as_str().unwrap(), &case["t"]);
        let theme: Theme = serde_json::from_value(t.clone()).unwrap();
        assert_eq!(clean_name(name), case["clean"].as_str().unwrap());
        assert_eq!(write_code(name, &theme), case["code"].as_str().unwrap());
        assert_eq!(read_code(case["code"].as_str().unwrap()), Some((clean_name(name), theme.clone())));
        for robot in case["vars"].as_array().unwrap() {
            let (ours, want) = (vars(&theme, robot[0].as_str().unwrap()), &robot[1]);
            for (have, key) in [
                (&ours.text, "--hud-text"),
                (&ours.dim, "--hud-dim"),
                (&ours.mark, "--hud-mark"),
                (&ours.gold, "--hud-gold"),
                (&ours.good, "--hud-good"),
                (&ours.bad, "--hud-bad"),
                (&ours.red, "--hud-red"),
                (&ours.blue, "--hud-blue"),
                (&ours.on_mark, "--on-mark"),
            ] {
                assert_eq!(*have, want[key].as_str().unwrap(), "{name}, {key} for {}", robot[0]);
            }
            assert_eq!(ours.edged, want["--hud-edge"] != "none", "{name}");
            assert_eq!(ours.tint > 0.0, want["--hud-tint"] != "0%", "{name}");
        }
    }
    for case in theirs["flats"].as_array().unwrap() {
        let mut s = Settings::default();
        let seen = &case["seen"];
        s.others.outline = seen["enemyOutline"] != false;
        s.others.bright = seen["enemyBright"] == true;
        for (to, from) in [(&mut s.others.color, "enemyColor"), (&mut s.others.outline_color, "enemyOutlineColor")] {
            if let Some(color) = seen[from].as_str() {
                *to = color.into();
            }
        }
        let c: Flat = serde_json::from_value(case["c"].clone()).unwrap();
        assert_eq!(json!(fair(&c, &s)), case["fair"], "{}", case["c"]);
        assert_eq!(format!("#{:06x}", case["sides"].as_u64().unwrap()), sides(&c));
    }
    assert!(read_code("IGT-short").is_none());
    let broken = Own {
        id: "own-9".into(),
        name: "x".into(),
        theme: Theme { opacity: 101, ..theme::READY.sets[0].theme.clone() },
    };
    assert!(theme::clean_own(vec![broken]).is_empty());
}

#[test]
fn whoever_had_a_key_gets_the_old_one() {
    let mut keys = Keys::default();
    keys.give(Action::Jump, 0, Some(Bind::Key(Code::KeyW)));
    assert_eq!(keys.action(Bind::Key(Code::Space)), Some(Action::Forward));
    keys.give(Action::Fire, 1, Some(Bind::Key(Code::KeyQ)));
    assert_eq!(keys.first(Action::Fire), Some(Bind::Mouse(MouseButton::Left)));
}
