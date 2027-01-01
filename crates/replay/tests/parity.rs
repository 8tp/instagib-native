//! Holds the port against what the web game's own replays did, recorded by
//! `tools/export/vectors-films.ts`. They use the machine's own sine and root, so the last bits may
//! differ; nobody sees a micrometre.

use ig_pack::{Map, Pack};
use ig_replay::camera::{board_spot, clear_line, lead_in, portrait_spot, room, shoulder_view, victim_view};
use ig_replay::chase::{Fall, KillerCam, Quarry};
use ig_replay::film::{Film, Happened, Set, Side};
use ig_replay::pick::{all_plays, best_play, facts};
use ig_replay::program::{Program, final_program, play_program};
use ig_replay::recorder::{Ending, Kill, Named, Point, Pose, Recorder};
use ig_sim::hill::HillKill;
use ig_sim::{Arena, Vec3, view_dir};
use serde_json::Value;

const NEAR: f64 = 2e-6;

fn recorded() -> Value {
    serde_json::from_str(include_str!("films.json")).expect("the exporter writes JSON")
}

fn arena(id: &str) -> Arena {
    let path = format!("{}/../../assets/maps/{id}.map", env!("CARGO_MANIFEST_DIR"));
    let file = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    Pack::<Map>::read(&file).unwrap_or_else(|e| panic!("{path}: {e}")).head.arena()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap_or_else(|| panic!("a list, not {v}"))
}

fn all(v: &Value) -> Vec<f64> {
    list(v).iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()
}

fn vec3(v: &Value) -> Vec3 {
    all(v)[..3].try_into().unwrap()
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("a number, not {v}"))
}

fn up(p: Vec3, y: f64) -> Vec3 {
    [p[0], p[1] + y, p[2]]
}

#[track_caller]
fn same(what: &str, ours: &[f64], theirs: &[f64], near: f64) {
    let close = ours.len() == theirs.len() && ours.iter().zip(theirs).all(|(a, b)| (a - b).abs() <= near);
    assert!(close, "{what}:\n ours   {ours:?}\n theirs {theirs:?}");
}

/// Somebody who walks in a circle round `c` and looks somewhere.
fn path(c: Vec3, t: f64, k: f64) -> Pose {
    Pose {
        at: [
            c[0] + 2.5 * (0.9 * t + k).sin(),
            c[1] + (2.3 * t + k).sin().max(0.0) * 1.2,
            c[2] + 2.5 * (1.1 * t + k).cos(),
        ],
        yaw: 2.0 * (0.7 * t + k).sin() + k,
        pitch: 0.4 * (1.3 * t + k).sin(),
        visible: true,
    }
}

fn track(c: Vec3, k: f64) -> Vec<Point> {
    let point = |i| {
        let t = f64::from(i) / 30.0;
        let p = path(c, t, k);
        Point { t, at: p.at, yaw: p.yaw }
    };
    (0..50).map(point).collect()
}

#[test]
fn cameras_stand_where_the_webs_stand() {
    for map in list(&recorded()["maps"]) {
        let id = map["map"].as_str().unwrap();
        let boxes = &arena(id).boxes;
        for (i, v) in list(&map["views"]).iter().enumerate() {
            let at = |what: &str| format!("{id} {i}: {what}");
            let (a, b, wanted) = (vec3(&v["a"]), vec3(&v["b"]), num(&v["wanted"]));
            let d = std::array::from_fn(|i| b[i] - a[i]);
            same(&at("room"), &[room(boxes, up(a, 1.1), d, 30.0, 0.3)], &[num(&v["room"])], NEAR);
            assert_eq!(clear_line(boxes, up(a, 1.6), up(b, 1.1)), v["clear"].as_bool().unwrap(), "{}", at("clear"));
            let board = board_spot(boxes, a, wanted).map(|s| [&s.feet[..], &[s.yaw, s.dist]].concat());
            assert_eq!(board.is_some(), !v["board"].is_null(), "{}", at("board"));
            if let Some(board) = board {
                same(&at("board"), &board, &all(&v["board"]), NEAR);
            }
            let (feet, yaw) = portrait_spot(boxes, &[a, b], (i % 3 != 0).then_some(wanted), 3.4);
            same(&at("portrait"), &[&feet[..], &[yaw]].concat(), &all(&v["portrait"]), NEAR);
            for (what, view) in [("victim", victim_view(boxes, a, b)), ("shoulder", shoulder_view(boxes, a, b))] {
                assert_eq!(view.is_some(), !v[what].is_null(), "{}", at(what));
                if let Some(o) = view {
                    let rides = f64::from(u8::from(o.rides.is_some()));
                    let ours = [&o.from[..], &o.to, &o.look, &[o.fov, rides]].concat();
                    same(&at(what), &ours, &all(&v[what]), NEAR);
                }
            }
            let k = i as f64;
            let tracks = [&track(a, k)[..], &track(b, k + 1.0)[..]];
            same(&at("lead"), &[lead_in(boxes, tracks, 1.5, (0.55, 1.15))], &[num(&v["lead"])], NEAR);
            let f = facts(boxes, 1.5, [a, b], tracks);
            let ours = [f.dist, f.speed, f.air, f.victim_speed, f.victim_air, f.flick];
            same(&at("facts"), &ours, &all(&v["facts"]), NEAR);
        }
    }
}

#[test]
fn the_killcam_flies_as_the_webs_flies() {
    for map in list(&recorded()["maps"]) {
        let id = map["map"].as_str().unwrap();
        let arena = arena(id);
        for (n, c) in list(&map["chases"]).iter().enumerate() {
            let (me, them) = (vec3(&c["me"]), vec3(&c["them"]));
            let (k, end) = (num(&c["k"]), num(&c["end"]));
            let on = |what: &str| c[what].as_bool().unwrap();
            let fall = Fall {
                eye: up(me, 1.6),
                yaw: num(&c["yaw"]),
                pitch: num(&c["pitch"]),
                fov: 75.0,
                from: on("from").then(|| up(them, 1.6)),
                hit: Some(up(me, 1.5)),
            };
            let mut cam = KillerCam::new(&arena.boxes, fall, on("calm"));
            let (dt, mut shown) = (1.0 / 90.0, list(&c["lens"]).iter());
            for i in 0..234 {
                let t = f64::from(i) * dt;
                let p = path(them, t, k);
                let quarry = Quarry { feet: p.at, yaw: p.yaw, alive: t < end, taunting: on("taunt") && t > 1.0 };
                cam.step(dt, (t <= end + 0.5).then_some(quarry));
                if i % 6 == 0 {
                    let ours = [&cam.at[..], &[cam.yaw, cam.pitch, cam.roll, cam.fov]].concat();
                    same(&format!("{id} {n}, frame {i}"), &ours, &all(shown.next().unwrap()), 1e-5);
                }
            }
            assert!(shown.next().is_none());
        }
    }
}

#[test]
fn the_same_play_is_chosen() {
    for (n, p) in list(&recorded()["plays"]).iter().enumerate() {
        let who = |v: &Value| v.as_u64().unwrap() as u8;
        let told = list(&p["kills"]);
        let kill = |(i, k): (usize, &Value)| {
            let shot = k[5].is_array().then(|| {
                let [dist, speed, air, victim_speed, victim_air, flick] = all(&k[5]).try_into().unwrap();
                ig_replay::pick::Facts { dist, speed, air, victim_speed, victim_air, flick }
            });
            Kill {
                t: num(&k[0]),
                killer: who(&k[1]),
                victim: who(&k[2]),
                headshot: who(&k[3]) == 1,
                server: None,
                hit: None,
                shot,
                streak_ended: who(&k[4]).into(),
                last: i + 1 == told.len(),
                hill: match k[6].as_str() {
                    Some("clear") => Some(HillKill::Clear),
                    Some(_) => Some(HillKill::Hold),
                    None => None,
                },
            }
        };
        let kills: Vec<_> = told.iter().enumerate().map(kill).collect();
        assert_eq!(all_plays(&kills).len() as u64, p["all"].as_u64().unwrap(), "{n}");
        let best = best_play(&kills).unwrap();
        assert_eq!((best.star, best.good), (who(&p["star"]), p["good"].as_bool().unwrap()), "{n}");
        same(&format!("{n}: score"), &[best.score], &[num(&p["score"])], 1e-9);
        let times: Vec<f64> = best.kills.iter().map(|k| k.t).collect();
        same(&format!("{n}: times"), &times, &all(&p["times"]), 1e-9);
    }
}

#[test]
fn the_same_moment_is_on_screen() {
    let same_program = |what: String, ours: Program, theirs: &Value| {
        let lengths = [ours.total, ours.moving, ours.from, ours.to, ours.cut.unwrap_or(-1.0)];
        let cut = theirs["cut"].as_f64().unwrap_or(-1.0);
        let [total, moving, from, to] = ["total", "moving", "from", "to"].map(|k| num(&theirs[k]));
        same(&what, &lengths, &[total, moving, from, to, cut], NEAR);
        let at: Vec<f64> = (0..40).map(|i| ours.at(ours.total * f64::from(i) / 39.0)).collect();
        same(&what, &at, &all(&theirs["at"]), NEAR);
    };
    for (n, p) in list(&recorded()["programs"]).iter().enumerate() {
        let (kills, earliest) = (all(&p["kills"]), num(&p["earliest"]));
        let (good, outside) = (p["good"].as_bool().unwrap(), p["outside"].as_bool().unwrap());
        same_program(format!("{n}: final"), final_program(kills[0], earliest, outside), &p["final"]);
        let play = play_program(&kills, earliest, good, outside, num(&p["most"]));
        same_program(format!("{n}: play"), play, &p["play"]);
    }
}

#[test]
fn the_same_film_of_the_same_match() {
    for (n, f) in list(&recorded()["films"]).iter().enumerate() {
        let id = f["map"].as_str().unwrap();
        let arena = arena(id);
        let homes: Vec<Vec3> = list(&f["homes"]).iter().map(vec3).collect();
        // The last of them is ourselves.
        let mut r = Recorder::new(4_u8);
        let mut back = [-1.0; 5];
        let pose = |back: &[f64; 5], i: usize, t: f64| Pose { visible: t >= back[i], ..path(homes[i], t, i as f64) };
        let mut events = list(&f["events"]).iter().map(all).peekable();
        r.tape.lag = 0.08;
        for tick in 1..=f["ticks"].as_u64().unwrap() {
            let t = tick as f64 / 64.0;
            r.tick(1.0 / 64.0, |poses| poses.extend((0..5).map(|i| (i as u8, pose(&back, i, t)))));
            let Some(e) = events.next_if(|e| e[0] == tick as f64) else { continue };
            let (k, v, hit, delay) = (e[1] as usize, e[2] as usize, e[3] == 1.0, e[4]);
            let (from, at) = (up(pose(&back, k, t).at, 1.6), pose(&back, v, t).at);
            r.shot(k as u8, from, up(at, if hit { 1.0 } else { 4.0 }), delay);
            if hit {
                let kill = Kill {
                    t: 0.0,
                    killer: k as u8,
                    victim: v as u8,
                    headshot: false,
                    server: Some((t * 1000.0 + 0.5).floor()),
                    hit: Some([at[0] + 0.2, at[1], at[2]]),
                    shot: None,
                    streak_ended: 0,
                    last: false,
                    hill: None,
                };
                r.kill(kill, delay);
                back[v] = t + 2.4;
            }
        }
        assert_eq!(r.tape.frames.len() as u64, f["frames"].as_u64().unwrap(), "{n}: frames kept");
        assert_eq!(r.tape.kills.len() as u64, f["kills"].as_u64().unwrap(), "{n}: kills");
        let named = Named { star: f["named"][0].as_u64().unwrap() as u8, times: all(&f["named"][1]) };
        assert_eq!(r.play(Some(&named), Ending::Kill).unwrap().star, named.star);

        let set = Set { boxes: &arena.boxes, doors: &arena.ways, calm: false };
        for (what, side) in [("final", Side::Victim), ("play", Side::Shoulder)] {
            let (theirs, at) = (&f[what], format!("film {n} on {id}, {what}"));
            let clip = if what == "final" { r.finale() } else { r.play(None, Ending::Kill) }.unwrap();
            let times: Vec<f64> = clip.kills.iter().map(|k| k.t).collect();
            assert_eq!(u64::from(clip.star), theirs["star"].as_u64().unwrap(), "{at}");
            same(&at, &times, &all(&theirs["times"]), NEAR);
            let from = r.from(times[0], clip.star);
            same(&at, &[from], &[num(&theirs["from"])], NEAR);
            let mut film = Film::new(&clip, &r.tape, set, Some(side), |outside| match what {
                "final" => final_program(times[0], from, outside),
                _ => play_program(&times, from, true, outside, 5.8),
            });
            let (mut said, mut out) = (Vec::new(), Vec::new());
            let mut frames = list(&theirs["frames"]).iter();
            for i in 0..900 {
                film.step(1.0 / 75.0, &r.tape, set, &mut out);
                for e in out.drain(..) {
                    let i = f64::from(i);
                    match e {
                        Happened::Shot { by, .. } => said.push(vec![i, 0.0, by.into()]),
                        Happened::Kill { kill, at, chain } => {
                            said.push([&[i, 1.0, kill.killer.into()][..], &at].concat());
                            if kill.killer == clip.star {
                                said.push(vec![i, 2.0, chain.into()]);
                            }
                        }
                        Happened::Back(_) | Happened::Taunt(_) => {}
                    }
                }
                if film.done() {
                    break;
                }
                if i % 9 != 0 {
                    continue;
                }
                let f = frames.next().unwrap_or_else(|| panic!("{at}: the web's is over before frame {i}"));
                let at = format!("{at}, frame {i}");
                let flags = [film.outside(), film.frozen(), film.slow()];
                let theirs = ["outside", "frozen", "slow"].map(|k| f[k].as_bool().unwrap());
                assert_eq!(flags, theirs, "{at}: outside, frozen, slow");
                let fov = f["fov"].as_f64().unwrap_or(-1.0);
                same(
                    &format!("{at}: clock"),
                    &[film.now(), film.effects(), film.remaining(), film.lens.fov.unwrap_or(-1.0)],
                    &[num(&f["t"]), num(&f["fx"]), num(&f["left"]), fov],
                    1e-5,
                );
                let ours = [film.lens.at, view_dir(film.lens.yaw, film.lens.pitch)].concat();
                same(&format!("{at}: lens"), &ours, &all(&f["lens"]), 1e-4);
                for body in list(&f["bodies"]).iter().map(all) {
                    let m = film.member(body[0] as u8).unwrap_or_else(|| panic!("{at}: {} is not there", body[0]));
                    let p = m.pose;
                    assert_eq!(p.visible, body[6] == 1.0, "{at}: {} is to be seen", body[0]);
                    // Nobody sees the star while we are in their eyes: the web does not turn that body.
                    if p.visible && !(m.hidden && m.who == film.star) {
                        same(
                            &format!("{at}: {}", body[0]),
                            &[&p.at[..], &[p.yaw, p.pitch]].concat(),
                            &body[1..6],
                            1e-5,
                        );
                    }
                }
            }
            assert!(frames.next().is_none(), "{at}: the web's goes on");
            let kind = |v: &Value| ["shot", "kill", "chain"].iter().position(|k| v == k).unwrap() as f64;
            for (ours, theirs) in said.iter().zip(list(&theirs["said"])) {
                let theirs = list(theirs);
                let rest = theirs[2..].iter().map(num);
                let theirs: Vec<f64> = [num(&theirs[0]), kind(&theirs[1])].into_iter().chain(rest).collect();
                same(&at, ours, &theirs, 1e-4);
            }
            assert_eq!(said.len(), list(&theirs["said"]).len(), "{at}: as much happened");
        }
    }
}
