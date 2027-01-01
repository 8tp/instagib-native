//! What the web game's own code answered (`tools/export/vectors-walls.ts`), and what is answered here.

use ig_pack::{Map, Pack};
use serde::Deserialize;

use crate::world::far::{FarEdge, Rim, Seen, Worn, rim_for};
use crate::world::look::{FlatLook, WallLook, to_scene};
use crate::world::tone::{Lab, WallTone};

#[derive(Deserialize)]
struct Recorded {
    behind: Vec<Behind>,
    light: Vec<Light>,
    beams: Vec<Beams>,
    rims: Vec<RimCase>,
    runs: Vec<Run>,
}

/// The height of the water, the eye, the feet, and what was behind them.
type Case = (Option<f64>, f64, f64, f64, f64, f64, f64, f64, f64, f64);

#[derive(Deserialize)]
struct Behind {
    map: String,
    painted: Vec<Case>,
    flat: Vec<Flat>,
}

#[derive(Deserialize)]
struct Flat {
    colors: [String; 5],
    light: f32,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Light {
    color: String,
    exposure: f32,
    light: [f32; 3],
}

#[derive(Deserialize)]
struct Beams {
    colors: [String; 5],
    light: f32,
}

#[derive(Deserialize)]
struct RimCase {
    dye: u8,
    colors: [[f32; 3]; 5],
    wall: Lab,
    team: bool,
    away: f64,
    fine: bool,
    was: Option<(f64, u8, f64)>,
    rim: (f64, u8, f64),
}

#[derive(Deserialize)]
struct Run {
    dye: u8,
    colors: [[f32; 3]; 5],
    team: bool,
    fine: bool,
    walls: Vec<Lab>,
    /// Milliseconds, how far away it stands, which wall is behind it, and the three numbers.
    frames: Vec<(f64, f64, usize, f32, f32, f32)>,
}

fn recorded() -> Recorded {
    serde_json::from_str(include_str!("../../tests/walls.json")).expect("the exporter writes JSON")
}

fn rgb(hex: &str) -> [f32; 3] {
    let n = u32::from_str_radix(&hex[1..], 16).expect("a colour");
    [16, 8, 0].map(|k| (n >> k & 255) as f32 / 255.0)
}

fn worn(dye: u8, [color, a, b, c, rim]: [[f32; 3]; 5]) -> Worn {
    Worn { dye, color, a, b, c, rim }
}

fn flat(colors: &[String; 5], light: f32) -> WallLook {
    WallLook::Flat(FlatLook { colors: colors.each_ref().map(|c| rgb(c)), light })
}

pub fn map(id: &str) -> Pack<Map> {
    let file = format!("{}/../../assets/maps/{id}.map", env!("CARGO_MANIFEST_DIR"));
    Pack::read(&std::fs::read(file).expect("the map is there")).expect("the exporter wrote it")
}

#[test]
fn walls_behind_somebody_are_as_light_as_on_the_web() {
    for b in recorded().behind {
        let map = map(&b.map);
        let mut tone = WallTone::new(&map.head);
        let mut looks = vec![(WallLook::default(), &b.painted)];
        looks.extend(b.flat.iter().map(|f| (flat(&f.colors, f.light), &f.cases)));
        for (look, cases) in looks {
            tone.look(&map.head, &look);
            let mut worst = 0.0_f64;
            for (i, c) in cases.iter().enumerate() {
                let (eye, feet, web) = ([c.1, c.2, c.3], [c.4, c.5, c.6], [c.7, c.8, c.9]);
                let here = tone.behind(&map, c.0, eye, feet);
                let off = (0..3).map(|k| (here[k] - web[k]).abs()).fold(0.0, f64::max);
                worst = worst.max(off);
                assert!(off < 0.35, "{} {look:?} case {i}: {here:?}, on the web {web:?}", b.map);
            }
            println!("{} {}: {} cases, at most {worst:.4} off", b.map, matches!(look, WallLook::Flat(_)), cases.len());
        }
    }
}

#[test]
fn rims_are_those_of_the_web() {
    for (i, c) in recorded().rims.iter().enumerate() {
        let was = c.was.map(|(much, dark, on)| Rim { much, dark: dark == 1, on });
        let rim = rim_for(&worn(c.dye, c.colors), c.wall, Seen { team: c.team, away: c.away, fine: c.fine }, was);
        assert_eq!((rim.much, rim.dark), (c.rim.0, c.rim.1 == 1), "case {i}, dye {}", c.dye);
        assert!((rim.on - c.rim.2).abs() < 0.001, "case {i}: {} and not {}", rim.on, c.rim.2);
    }
}

#[test]
fn a_rim_comes_and_goes_as_on_the_web() {
    for (i, run) in recorded().runs.iter().enumerate() {
        let (mut far, worn) = (FarEdge::default(), worn(run.dye, run.colors));
        for (k, (ms, x, wall, much, dark, on)) in run.frames.iter().enumerate() {
            let who = (&worn, run.team);
            let now = far.frame(who, run.fine, [0.0, 1.6, 0.0], [*x, 0.0, 0.0], ms / 1000.0, || run.walls[*wall]);
            for (here, web) in now.iter().zip([much, dark, on]) {
                assert!((here - web).abs() < 0.0005, "run {i}, picture {k}: {now:?}, on the web {much} {dark} {on}");
            }
        }
    }
}

#[test]
fn colours_of_the_screen_are_the_same_light() {
    let all = recorded();
    for l in &all.light {
        let here = to_scene(rgb(&l.color), l.exposure);
        for (a, b) in here.iter().zip(l.light) {
            assert!((a - b).abs() < 0.0005 + 0.002 * b, "{}: {here:?} and not {:?}", l.color, l.light);
        }
    }
    for b in &all.beams {
        let here = flat(&b.colors, 0.7).behind_beams();
        assert!((here - b.light).abs() < 0.0001, "{:?}: {here} and not {}", b.colors, b.light);
    }
    assert_eq!(WallLook::painted([1.0; 3], 1.0).behind_beams(), 0.0);
}
