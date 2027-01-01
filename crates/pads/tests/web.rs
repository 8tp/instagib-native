//! Sticks, codes and help come out as in the web game. `web.mts` wrote `web.json` with its own code.

use ig_pads::assist::{Assist, Mark, Near, Part, Strength};
use ig_pads::stick::{Stick, StickLook, curve_at};
use ig_pads::{Binds, Button, Does, Kind, Rest, Sample, Setup, walk};
use serde_json::{Map, Value};

fn web() -> Value {
    serde_json::from_str(include_str!("web.json")).unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap()
}

fn near(have: f64, want: f64, what: &str) {
    assert!((have - want).abs() < 1e-8, "{what}: {have}, and {want} there");
}

fn object(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

#[test]
fn a_stick_turns_and_walks_as_far() {
    let web = web();
    for c in list(&web["curves"]) {
        for (i, want) in list(&c["at"]).iter().enumerate() {
            near(curve_at([f(&c["c"][0]), f(&c["c"][1])], i as f64 / 20.0), f(want), "the curve");
        }
    }
    for s in list(&web["sticks"]) {
        let (stick, mut look) = (Stick::clean(&object(&s["saved"])), StickLook::default());
        for l in list(&s["looks"]) {
            let [x, y, zoom, dt, yaw, pitch] = std::array::from_fn(|i| f(&l[i]));
            let have = look.step(x, y, &stick, zoom, dt);
            near(have[0], yaw, "sideways");
            near(have[1], pitch, "down");
        }
    }
    for w in list(&web["walks"]) {
        let have = walk(f(&w[0]), f(&w[1]), 0.12);
        near(have[0], f(&w[2]), "right");
        near(have[1], f(&w[3]), "forward");
    }
    let mut rest = Rest::default();
    for r in list(&web["rests"]) {
        rest.see([f(&r[0]), f(&r[1])], 0.02);
        assert_eq!(rest.at, [f(&r[2]), f(&r[3])]);
    }
    assert!(rest.at != [0.0; 2], "it found where the stick rests");
}

#[test]
fn the_help_is_the_same_in_a_crowd() {
    for run in list(&web()["helps"]) {
        let strength = Strength::read(Some(&run["strength"]));
        let (mut help, mut helped) = (Assist::default(), 0);
        for (n, frame) in list(&run["frames"]).iter().enumerate() {
            let marks: Vec<Mark> = list(&frame["marks"])
                .iter()
                .map(|m| Mark { who: f(&m[0]) as u64, feet: [f(&m[1]), f(&m[2]), f(&m[3])] })
                .collect();
            let hidden = marks.iter().find(|m| m.who as f64 == f(&frame["hidden"])).map(|m| m.feet);
            let near_by = Near {
                eye: [0.0, 1.6, 0.0],
                yaw: f(&frame["yaw"]),
                pitch: f(&frame["pitch"]),
                marks: &marks,
                strength,
                sees: &|feet| Some(feet) != hidden,
            };
            let [right, down, aim, walked] = std::array::from_fn(|i| f(&frame["stick"][i]));
            let have = help.step(&near_by, [right, down], aim, walked, Part::all(f(&frame["dt"])));
            near(have[0], f(&frame["out"][0]), &format!("sideways in frame {n}"));
            near(have[1], f(&frame["out"][1]), &format!("down in frame {n}"));
            helped += usize::from(have[0] != right);
        }
        assert!(helped > 20, "nobody was near in this one: {helped}");
    }
}

/// What is said of a whole setup, over how the game comes.
fn whole(setup: &Setup) -> Map<String, Value> {
    let Value::Object(mut all) = web()["setups"][0]["clean"].clone() else { panic!() };
    all.extend(setup.less());
    all
}

/// JavaScript writes 2 where we might have 2.0.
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

#[test]
fn whatever_was_saved_means_the_same() {
    let web = web();
    for s in list(&web["setups"]) {
        let setup = Setup::clean(&object(&s["saved"]));
        let have = Value::Object(whole(&setup));
        assert!(same(&have, &s["clean"]), "{}\n{have}\n{}", s["saved"], s["clean"]);
        assert!(same(&Value::Object(setup.less()), &s["less"]), "{}", s["saved"]);
        assert_eq!(Setup::from_code(s["code"].as_str().unwrap()), Some(setup), "its code");
        assert_eq!(Setup::from_code(&format!("  {} \n", setup.code())), Some(setup), "and ours");
    }
    for s in list(&web["saves"]) {
        let kind = Kind::named(s["kind"].as_str().unwrap()).unwrap();
        let next = s["next"].as_object().map(Setup::clean);
        let to = Setup::save(&s["saved"], kind, next.as_ref());
        assert!(same(&to, &s["to"]), "{}\n{to}\n{}", s["saved"], s["to"]);
        assert_eq!(Setup::last(&s["saved"]).name(), s["last"].as_str().unwrap());
        assert_eq!(Setup::of(&to, Kind::PlayStation).stick.turn, f(&s["turn"]));
    }
    for no in ["", "IGP-", "IGP-!!!", "IGX-e30", "IGP-W10", "héllo", "é"] {
        assert_eq!(Setup::from_code(no), None, "{no}");
    }
}

#[test]
fn a_button_that_moves_leaves_nobody_without() {
    let mut binds = Binds::DEFAULT;
    for m in list(&web()["moves"]) {
        let does = Does::ALL.into_iter().find(|d| d.name() == m["does"]).unwrap();
        let moved = binds.bind(does, f(&m["slot"]) as usize, Button::named(m["button"].as_str().unwrap()));
        assert_eq!(moved.map(Does::name), m["moved"].as_str());
        for does in Does::ALL {
            let want = list(&m["binds"][does.name()]).iter().map(|b| b.as_str().unwrap());
            assert!(binds.of(does).iter().map(|b| b.map_or("", Button::name)).eq(want), "{does:?}");
        }
    }
}

#[test]
fn the_server_hears_of_the_stick_in_the_same_bytes() {
    for s in list(&web()["samples"]) {
        let [x, y, took, zoom] = std::array::from_fn(|i| f(&s["s"][i]));
        let have = Sample { x, y, took, zoom, level: s["level"] == true }.bytes();
        assert!(have.iter().map(|b| f64::from(*b)).eq(list(&s["bytes"]).iter().map(f)), "{}", s["s"]);
    }
}
