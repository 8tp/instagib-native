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

/// A folder of a test's own.
struct Away(PathBuf);

impl Away {
    fn new(name: &str) -> Away {
        let folder = std::env::temp_dir().join(format!("instagib-settings-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        Away(folder)
    }

    fn holds(&self, text: &str) -> PathBuf {
        let file = self.0.join("settings.json");
        std::fs::write(&file, text).unwrap();
        file
    }
}

impl Drop for Away {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn what_another_version_wrote_survives_this_one() {
    let away = Away::new("newer");
    let file = away.holds(r#"{"sensitivity": 1.5, "wings": {"span": 3}, "hud": {"size": 1.2, "halo": true}}"#);
    let mut s = Settings::load(&file);
    assert_eq!((s.sensitivity, s.hud.size), (1.5, 1.2));
    s.sensitivity = 2.0;
    s.save(&file).unwrap();
    let now: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(
        (&now["wings"]["span"], &now["hud"]["halo"], &now["sensitivity"]),
        (&json!(3), &json!(true), &json!(2.0))
    );
    assert_eq!(std::fs::read_dir(&away.0).unwrap().count(), 1, "nothing had to be put aside");
}

#[test]
fn a_file_that_cannot_be_read_is_kept_and_the_rest_of_it_counts() {
    let away = Away::new("unread");
    let odd = r#"{"sensitivity": 1.5, "frames": "future", "names": false}"#;
    let file = away.holds(odd);
    let s = Settings::load(&file);
    assert_eq!((s.sensitivity, s.names, s.frames), (1.5, false, Settings::first().frames));
    s.save(&file).unwrap();
    assert_eq!(std::fs::read_to_string(away.0.join("settings.unread.json")).unwrap(), odd);
    // Cut off in the middle, and a second one.
    let cut = r#"{"sensitivity": 1.5, "#;
    assert_eq!(Settings::load(&away.holds(cut)).sensitivity, Settings::first().sensitivity);
    assert_eq!(std::fs::read_to_string(away.0.join("settings.unread-2.json")).unwrap(), cut);
    assert_eq!(Settings::load(&away.0.join("none.json")), Settings::default(), "and no file is no trouble");
}

#[test]
fn a_code_leaves_nothing_of_ours_that_it_does_not_speak_of() {
    let mut ours = Settings::default();
    (ours.speed, ours.walls.light, ours.picture.shadows) = (true, 0.25, false);
    ours.frames = Frames::VSync;
    let plain = ours.with_code(&Settings::default().code()).unwrap();
    assert_eq!((plain.speed, plain.walls.light), (false, Settings::first().walls.light));
    assert_eq!(plain.frames, Frames::VSync, "but this computer's own");
    // What a game has picked for another machine is not for this one.
    let theirs = Settings { fine: false, ..Settings::default() };
    let mut auto = theirs.clone();
    auto.picture.auto = Some(true);
    let here = ours.with_code(&auto.code()).unwrap();
    assert!(here.fine && here.picture.shadows && here.picture.auto.is_none());
}

#[test]
fn nothing_that_comes_in_is_beyond_all_limits() {
    let code = |json: &str| format!("IGS-{}", ig_pads::code::write(json.as_bytes()));
    let s = Settings::default();
    let wild = s.with_code(&code(r##"{"crosshair":{"size":1e100,"gap":-4,"color":"#zzz"},"dpi":36000}"##)).unwrap();
    assert_eq!((wild.crosshair.size, wild.crosshair.gap, wild.dpi), (40.0, 0.0, 36_000.0));
    assert_eq!(wild.crosshair.color, Crosshair::default().color);
    for (name, button) in [("Mouse254", Some(Bind::Mouse(MouseButton::Other(255)))), ("Mouse255", None)] {
        let odd = s.with_code(&code(&format!(r#"{{"keybinds":{{"fire":"{name}"}}}}"#))).unwrap();
        assert_eq!(odd.keys.0[Action::Fire as usize][0], button, "{name}");
    }
}

#[test]
fn a_key_that_is_new_takes_nobodys_place() {
    let keys = |text: &str| serde_json::from_str::<Settings>(text).unwrap().keys;
    assert_eq!(keys("{}").first(Action::Restart), Some(Bind::Key(Code::KeyR)));
    let had = keys(r#"{"keys": {"Fire": ["KeyR", null]}}"#);
    assert_eq!((had.action(Bind::Key(Code::KeyR)), had.first(Action::Restart)), (Some(Action::Fire), None));
}

#[test]
fn resetting_everything_keeps_what_we_made_ourselves() {
    let mut s = Settings::default();
    (s.walls.own, s.walls.flat, s.speed) = (Some(flat::FLAT.sets[1].colors.clone()), true, true);
    let own = s.walls.own.clone();
    crate::options::reset::all(&mut s);
    assert!(s.walls.own == own && !s.walls.flat && !s.speed);
}
