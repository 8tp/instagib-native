//! Beside the answers of the web's own modules (`tools/export/plaza-vectors.ts`).

use std::collections::BTreeMap;

use ig_items::Tier;
use ig_plaza::battle::beats::{beat_at, spun_at};
use ig_plaza::battle::reel::{deck_of, reels_of};
use ig_plaza::battle::stand::{Grounds, Stands};
use ig_plaza::corner::Corner;
use ig_plaza::folk::crowd::{Crowd, Show};
use ig_plaza::folk::day::look_round;
use ig_plaza::lot::Lot;
use ig_plaza::pose::Pose;
use ig_plaza::tables::tables;
use ig_plaza::view::car::{CarView, spot_before};
use ig_plaza::view::facing::{Facing, Looker, Person};
use ig_plaza::view::pair::{Pair, Room};
use ig_plaza::view::seat::SeatView;
use ig_plaza::view::shoulder::{Eyes, Shoulder};
use ig_plaza::view::{PI, Shot};
use ig_plaza::wire::{Named, Point, Seen};
use ig_sim::{Aabb, Vec3};
use serde::Deserialize;

type Picture = [f64; 6];
const DT: f64 = 1.0 / 60.0;
const WIDE: f64 = 16.0 / 9.0;

#[derive(Deserialize)]
struct Moments {
    boxes: Vec<[f64; 6]>,
    hidden: Vec<bool>,
    days: Vec<Vec<Where>>,
    pairs: Vec<Two>,
    seats: Vec<Picture>,
    cars: Vec<Picture>,
    before: Vec<(f64, f64, f64, Option<usize>)>,
    sit: Vec<(f64, f64, f64, Option<usize>)>,
    path: Vec<Step>,
    faced: Vec<Option<String>>,
    battles: Vec<Battle>,
    beats: Vec<Beat>,
    stood: Vec<Stood>,
    watched: Vec<Vec<[f64; 4]>>,
    look: Vec<[f64; 3]>,
}

#[derive(Deserialize)]
struct Where {
    sec: f64,
    at: Vec3,
    yaw: f64,
    motion: u16,
    since: f64,
}

#[derive(Deserialize)]
struct Two {
    me: Vec3,
    them: Vec3,
    what: String,
    ground: Option<Ends>,
    seen: Vec<Moment>,
}

#[derive(Deserialize)]
struct Ends {
    a: Vec3,
    b: Vec3,
}

#[derive(Deserialize)]
struct Moment {
    me: Vec3,
    them: Vec3,
    yaw: [f64; 2],
    pose: [Option<String>; 2],
    shot: Picture,
}

#[derive(Deserialize)]
struct Step {
    f: usize,
    at: Vec3,
    seen: bool,
}

#[derive(Deserialize)]
struct Battle {
    id: i64,
    deck: Vec<String>,
    reels: Vec<[Reel; 2]>,
}

#[derive(Deserialize)]
struct Reel {
    from: usize,
    out: f64,
    at: [f64; 7],
}

#[derive(Deserialize)]
struct Beat {
    t: f64,
    round: u32,
    since: f64,
    known: u32,
    counted: u32,
    called: bool,
    takes: bool,
    arrives: bool,
    push: f64,
    spun: u32,
}

#[derive(Deserialize)]
struct Stood {
    at: Vec3,
    yaw: f64,
    pose: String,
}

fn told() -> (Moments, Lot) {
    let m: Moments = serde_json::from_str(include_str!("moments.json")).unwrap();
    let boxes = m.boxes.iter().map(|[a, b, c, d, e, f]| Aabb { min: [*a, *b, *c], max: [*d, *e, *f] }).collect();
    let lot = Lot::of(boxes, m.hidden.clone());
    (m, lot)
}

fn close(got: &[f64], want: &[f64], by: f64, what: &str) {
    let off = got.iter().zip(want).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
    assert!(off < by && got.len() == want.len(), "{what}: {got:.4?} for {want:.4?}");
}

fn flat(s: &Shot) -> Picture {
    [s.at[0], s.at[1], s.at[2], s.yaw, s.pitch, s.fov]
}

#[test]
fn everybody_sees_the_residents_in_the_same_place() {
    let (m, _) = told();
    for (r, all) in tables().places.residents.iter().zip(&m.days) {
        for w in all {
            let now = r.day.at(w.sec);
            let (got, want) =
                ([now.feet.as_slice(), &[now.yaw, now.since]].concat(), [w.at.as_slice(), &[w.yaw, w.since]].concat());
            close(&got, &want, 1e-4, &format!("{} at {}", r.name, w.sec));
            assert_eq!(now.motion, w.motion, "{} at {}", r.name, w.sec);
        }
    }
    for [t, yaw, up] in m.look {
        close(&look_round(t), &[yaw, up], 1e-6, "looks round");
    }
}

#[test]
fn two_who_trade_or_battle_stand_as_the_web_has_them() {
    let (m, lot) = told();
    for (i, p) in m.pairs.iter().enumerate() {
        let mut pair = Pair::default();
        pair.begin("them", [0.4, 2.0]);
        let from = Shot { at: [p.me[0] + 0.5, p.me[1] + 1.9, p.me[2] + 2.2], yaw: 0.2, pitch: -0.1, fov: 60.0 };
        let mid = Point { x: (p.me[0] + p.them[0]) / 2.0, y: 0.0, z: (p.me[2] + p.them[2]) / 2.0 };
        let yaw = (p.me[0] - p.them[0]).atan2(p.me[2] - p.them[2]);
        let ground = Grounds::default().of(&battle(1, mid, yaw), &lot);
        assert_eq!(ground.is_some(), p.ground.is_some(), "room for {i}");
        if let (Some(g), Some(w)) = (ground, &p.ground) {
            close(&[g.a, g.b].concat(), &[w.a, w.b].concat(), 1e-6, &format!("ground {i}"));
        }
        let mut seen = p.seen.iter();
        for f in 0..700 {
            match (f, p.what.as_str()) {
                (90, "shake") => pair.shake(&lot.boxes),
                (90, _) => pair.fight(ground, i % 2 == 0),
                (300, "fight") => pair.call([Pose::Won, Pose::Lost], Some(true)),
                (420, _) => pair.over(),
                _ => {}
            }
            pair.step(p.me, (f < 500).then_some(p.them), DT, &lot.boxes);
            let shot = pair.place(&from, Room { boxes: &lot.boxes, aspect: WIDE }, DT, false);
            if f % 50 != 20 {
                continue;
            }
            let w = seen.next().unwrap();
            let what = format!("pair {i}, frame {f}");
            assert_eq!(
                pair.pose.map(|p| p.map(|p| p.name().to_string())),
                w.pose[0].clone().zip(w.pose[1].clone()).map(|(a, b)| [a, b]),
                "{what}"
            );
            close(&flat(&shot), &w.shot, 2e-3, &what);
            if pair.active() {
                close(&pair.at.concat(), &[w.me, w.them].concat(), 1e-4, &what);
                close(&pair.yaw.map(f64::sin), &w.yaw.map(f64::sin), 1e-4, &what);
            }
        }
    }
}

fn battle(id: i64, at: Point, yaw: f64) -> Seen {
    let one = |id: &str| Named { id: id.into(), name: id.into() };
    Seen {
        id,
        a: one("a"),
        b: one("b"),
        at,
        yaw,
        case_id: "hat".into(),
        rounds: 3,
        start_at: 5000.0,
        drops: vec![],
        won: None,
    }
}

#[test]
fn seats_and_cars_are_seen_from_the_same_places() {
    let (m, lot) = told();
    let from = Shot { at: [0.0, 30.0, 0.0], yaw: 0.0, pitch: 0.0, fov: 60.0 };
    for (i, (seat, want)) in tables().places.seats.iter().zip(&m.seats).enumerate() {
        let mut view = SeatView::default();
        view.start(seat, &from, &lot.boxes);
        view.place(&from, &lot.boxes, DT, true);
        close(&flat(&view.place(&from, &lot.boxes, DT, true)), want, 1e-4, &format!("seat {i}"));
    }
    for (i, want) in m.cars.iter().enumerate() {
        let mut view = CarView::default();
        view.start(i);
        close(&flat(&view.place(&from, &lot.boxes, WIDE, DT, true)), want, 1e-4, &format!("car {i}"));
    }
    for (x, z, yaw, want) in m.before {
        assert_eq!(spot_before([x, 0.0, z], yaw, &tables().places.stalls, None), want, "the car before {x} {z}");
    }
    let mut corner = Corner::default();
    corner.open = true;
    for (x, z, yaw, want) in m.sit {
        assert_eq!(corner.before([x, 0.0, z], yaw, &lot.boxes, None), want, "the seat before {x} {z}");
    }
}

#[test]
fn over_the_shoulder_and_whom_we_look_at() {
    let (m, lot) = told();
    let mut view = Shoulder::default();
    view.on = true;
    let mut path = m.path.iter();
    for f in 0..400 {
        let t = f as f64;
        let eyes = Eyes {
            edges: [0.7, 1.25],
            at: [-20.0 + t * 0.05, 1.6, 17.0 + (t / 40.0).sin() * 2.0],
            vel: [3.0, 0.0, (t / 40.0).cos() * 3.0],
            yaw: 0.5 + t * 0.01,
            pitch: (t / 50.0).sin() * 0.5,
        };
        view.place(&eyes, DT, &lot.boxes, f > 200 && f < 300, false);
        if f % 25 == 0 {
            let want = path.next().unwrap();
            close(&view.at, &want.at, 1e-4, &format!("frame {}", want.f));
            assert_eq!(view.seen, want.seen, "frame {f}");
        }
    }
    let all = [("p0", [0.0, 0.0, 16.0]), ("p1", [0.9, 0.0, 15.6]), ("p2", [-1.2, 0.0, 14.0])];
    let mut facing = Facing::default();
    for f in 0..240 {
        let me = Looker { feet: [0.0, 0.0, 18.4], from: [0.3, 1.9, 20.0], yaw: 0.5 - f as f64 * 0.005, pitch: -0.1 };
        facing.update(&me, all.iter().map(|(id, feet)| Person { id, bot: *id == "p2", feet: *feet }), &lot.boxes, DT);
        if f % 10 == 0 {
            assert_eq!(facing.at.as_ref().map(|(id, _)| id), m.faced[f / 10].as_ref(), "frame {f}");
        }
    }
}

#[test]
fn the_reels_turn_as_everywhere() {
    let (m, _) = told();
    for b in &m.battles {
        let deck: Vec<_> = deck_of(b.id, "hat").iter().map(|d| d.id.clone()).collect();
        assert_eq!(deck, b.deck, "the cards of battle {}", b.id);
        for (round, want) in [0, 1, 4].into_iter().zip(&b.reels) {
            for (got, want) in reels_of(b.id, round).iter().zip(want) {
                let at = [0.0, 0.3, 0.9, 1.7, 2.6, 3.4, 4.0].map(|t| got.spin.at(t));
                close(&at, &want.at, 1e-5, &format!("battle {} round {round}", b.id));
                assert_eq!((got.from, got.out), (want.from, want.out));
            }
        }
    }
    for w in &m.beats {
        let b = beat_at(1000.0, 3, 1000.0 + w.t);
        let got = (b.round, b.known, b.counted, b.called, b.takes, b.arrives);
        assert_eq!(got, (w.round, w.known, w.counted, w.called, w.takes, w.arrives), "{} ms in", w.t);
        close(&[b.t, b.push()], &[w.since, w.push], 1e-6, "since it is known, and how near");
        assert_eq!(spun_at(1000.0, 3, 1000.0 + w.t), w.spun);
    }
}

#[test]
fn a_battle_brings_the_same_crowd() {
    let (m, lot) = told();
    let at = Point { x: 0.0, y: 0.0, z: 18.5 };
    let battles = BTreeMap::from([(9, battle(9, at, 0.7))]);
    let (mut stands, mut grounds) = (Stands::default(), Grounds::default());
    for (f, want) in (0..90)
        .filter_map(|f| {
            let s = stands.place("a", [0.3, 0.0, 18.9], 0.2, &battles, &mut grounds, 7000.0, &lot, DT);
            (f % 15 == 14).then_some((f, s))
        })
        .zip(&m.stood)
        .map(|((f, s), w)| ((f, s.unwrap()), w))
    {
        let (f, got) = f;
        close(&got.feet, &want.at, 1e-6, &format!("stands, frame {f}"));
        close(&[got.yaw.sin()], &[want.yaw.sin()], 1e-6, "looks");
        assert_eq!(got.pose.name(), want.pose);
    }

    let mut crowd = Crowd::default();
    let people = [[1.3, 0.0, 19.7], [-1.3, 0.0, 17.4], [3.0, 0.0, 24.0]];
    for f in 0..2100 {
        let (sec, clock) = (50.0 + f as f64 * DT, 5000.0 + f as f64 * DT * 1000.0);
        let tiers = [Tier::Common, Tier::Legendary, Tier::Epic][..spun_at(5000.0, 3, clock) as usize].to_vec();
        let show = Show { id: 9, at: at.into(), start: 5000.0, rounds: 3, clock, tiers };
        let shows = if clock < 24_000.0 { vec![show] } else { vec![] };
        crowd.step(DT, sec, &shows, [4.0, 2.4, 24.0], &people, &lot.boxes);
        if f % 60 == 30 {
            for (i, want) in m.watched[f / 60].iter().enumerate() {
                let n = crowd.at(i, sec);
                let name = &tables().places.residents[i].name;
                close(&n.feet, &want[..3], 0.01, &format!("{name}, frame {f}"));
                let off = (n.yaw - want[3]) / (2.0 * PI);
                assert!((off - off.round()).abs() < 0.005, "{name}, frame {f}: {} for {}", n.yaw, want[3]);
            }
        }
    }
}
