//! Holds the rules of the range against the web game's own, recorded by
//! `tools/export/vectors-training.ts`: whole runs tick by tick, with the bytes of their tapes.

#[path = "hands/mod.rs"]
mod hands;
#[path = "../../sim/tests/kit/mod.rs"]
mod kit;

use std::rc::Rc;
use std::sync::OnceLock;
use std::thread::scope;

use hands::{Hands, What, number, played, restless, snappy, taped};
use ig_sim::constants::TICK_DT;
use ig_sim::{Input, Player};
use ig_training::first::{FirstEvent, FirstMinute};
use ig_training::pattern::pattern;
use ig_training::places::Places;
use ig_training::robots::{Me, put};
use ig_training::session::{Actor, Event, Free, Phase, Session, ShotMark};
use ig_training::shots::{Flick, aim_at};
use ig_training::tables::{Drill, Part, tables};
use ig_training::weekly::{Weekly, week_of};
use ig_training::{sens, tables::Moves};
use kit::{Dice, Tape, arena, numbers};
use serde::de::DeserializeOwned;
use serde_json::Value;

fn all() -> &'static Value {
    static ALL: OnceLock<Value> = OnceLock::new();
    ALL.get_or_init(|| serde_json::from_str(include_str!("runs.json")).expect("the exporter writes JSON"))
}

fn list(v: &Value) -> &[Value] {
    v.as_array().expect("a list")
}

fn read<T: DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).expect("as the exporter writes it")
}

fn on(b: bool) -> f64 {
    f64::from(u8::from(b))
}

fn told(e: &Event, out: &mut Vec<f64>) {
    match *e {
        Event::Fire { who, from, to, hit } => {
            out.extend([0.0, number(who)]);
            out.extend(from);
            out.extend(to);
            out.push(on(hit));
        }
        Event::Spawn(who) => out.extend([1.0, number(who)]),
        Event::Gone(who) => out.extend([2.0, number(who)]),
        Event::Go => out.push(3.0),
        Event::Gate(i) => out.extend([4.0, i as f64]),
        Event::Back { pos, yaw } => {
            out.push(5.0);
            out.extend(pos);
            out.push(yaw.unwrap_or(9.0));
        }
        Event::Done => out.push(6.0),
    }
}

fn stood(a: &Actor, out: &mut Vec<f64>) {
    let name = tables().bots.iter().position(|b| b == a.name).expect("a bot's name");
    out.extend([number(a.who), name as f64]);
    out.extend(a.pos);
    out.extend([a.yaw, a.pitch, on(a.heads_only), on(a.ready)]);
}

fn part(p: Part) -> f64 {
    let all = [
        Part::Flick,
        Part::Strafe,
        Part::Air,
        Part::Doors,
        Part::Behind,
        Part::Heads,
        Part::Duel,
        Part::Course,
        Part::Free,
        Part::Roam,
    ];
    1.0 + all.iter().position(|a| *a == p).expect("all of them") as f64
}

fn state(run: &Session, p: &Player, seen: &[Event]) -> Vec<f64> {
    let mut out = Vec::new();
    out.extend(p.pos);
    out.extend(p.vel);
    out.extend([p.yaw, p.pitch, run.t]);
    out.extend([run.score, run.shots, run.landed, run.lost].map(f64::from));
    out.extend([run.pace, run.phase as u8 as f64, run.lives().map_or(-1.0, f64::from)]);
    out.extend([on(run.frozen()), on(run.can_fire()), run.falls.into(), run.gate as f64]);
    out.extend(run.duel.map(f64::from));
    out.push(part(run.now()));
    out.extend(run.last_miss.map_or([0.0; 3], |m| [m.n.into(), m.side, m.up]));
    out.push(run.actors().count() as f64);
    run.actors().for_each(|a| stood(&a, &mut out));
    out.push(seen.len() as f64);
    seen.iter().for_each(|e| told(e, &mut out));
    out
}

fn marked(m: &Value) -> ShotMark {
    let [x, y, hit, head, wall] = numbers(m);
    ShotMark { x, y, hit: hit > 0.0, head: head > 0.0, wall: wall > 0.0 }
}

fn flown(f: &Value) -> Flick {
    let [size, got, hit] = numbers(f);
    Flick { size, got, hit: hit > 0.0 }
}

/// The word, and where: that part of the web's uses the engine's own `hypot`.
fn says(drill: Drill, marks: &[ShotMark], want: &Value) {
    let p = pattern(drill, marks);
    assert_eq!(p.map(|p| p.word), want["word"].as_str());
    if let Some(p) = p {
        let of = |k: &str| want[k].as_f64().unwrap();
        assert!((p.x - of("x")).abs() < 1e-12 && (p.y - of("y")).abs() < 1e-12 && (p.r - of("r")).abs() < 1e-12);
    }
}

fn run_is_the_webs(m: &Value) {
    let drill: Option<Drill> = (m["id"] != "free").then(|| read(&m["id"]));
    let (seed, level) = (read(&m["seed"]), read(&m["level"]));
    let what = What { drill, seed, level, rule: read(&m["rule"]) };
    let name = format!("{} {} {seed}", m["id"], m["rule"]);
    let (hand, about) = (read(&m["hands"]), m["about"].as_f64().unwrap());
    let hands: Hands = match &m["keys"] {
        Value::Null if about < 0.0 => snappy(hand),
        Value::Null => restless(hand, about),
        keys => played(read(keys)),
    };
    let places = Rc::new(Places::new(&arena("training")));
    let free: Vec<Free> = list(&all()["free"]).iter().map(free).collect();
    let every = all()["free_ticks"].as_u64().unwrap() as u32;
    let mut tape = Tape::new(name.clone(), m);
    let (run, bytes) = taped(&places, &what, hands, |run, p, seen, tick| {
        if drill.is_none() && tick.is_multiple_of(every) {
            run.free = free[(tick / every) as usize % free.len()];
        }
        tape.step(&state(run, p, seen));
    });
    tape.end();
    let end = &m["end"];
    assert_eq!(run.per_hit(), end["per_hit"].as_f64(), "{name}: seconds a hit");
    assert_eq!(run.marks, list(&end["marks"]).iter().map(marked).collect::<Vec<_>>(), "{name}: where the shots went");
    assert_eq!(run.flicks, list(&end["flicks"]).iter().map(flown).collect::<Vec<_>>(), "{name}: flicks");
    assert_eq!(run.splits, read::<Vec<f64>>(&end["splits"]), "{name}: splits");
    if let Some(drill) = drill {
        assert_eq!(run.phase, Phase::Done, "{name}");
        says(drill, &run.marks, &end["says"]);
    }
    let mut ghost = Tape::new(format!("{name}, ghost"), &m["ghost"]);
    run.ghost().xyz.chunks(3).for_each(|at| ghost.step(at));
    ghost.end();
    let mut written = Tape::new(format!("{name}, tape"), &m["tape"]);
    for piece in bytes.chunks(64) {
        written.step(&piece.iter().map(|b| f64::from(*b)).collect::<Vec<_>>());
    }
    written.end();
    assert_eq!(Some(bytes.len() as u64), end["bytes"].as_u64(), "{name}: the tape's length");
}

fn free(v: &Value) -> Free {
    let moves: Moves = read(&v["moves"]);
    Free { robots: read(&v["robots"]), moves, shoot: read(&v["shoot"]), fast: read(&v["fast"]) }
}

#[test]
fn every_run_is_the_webs_and_so_is_its_tape() {
    let runs = list(&all()["runs"]);
    assert!(runs.len() > 30);
    scope(|s| {
        for m in runs {
            s.spawn(move || run_is_the_webs(m));
        }
    });
}

#[test]
fn the_first_minute_is_the_webs() {
    let m = &all()["first"];
    let places = Rc::new(Places::new(&arena("training")));
    let (t, mut f, mut d) = (&tables().first, FirstMinute::new(&places), Dice::new(77));
    let mut p = Player::new(t.start.at);
    p.yaw = t.start.yaw;
    let mut tape = Tape::new("first".into(), m);
    for tick in 0..1000 {
        let robot = f.robot.as_ref().map(|r| r.body.pos);
        match robot.filter(|_| tick >= 60) {
            Some(at) => {
                let aim = aim_at(p.pos, at);
                (p.yaw, p.pitch) = (aim.yaw, aim.pitch);
            }
            None => p.yaw += (d.roll() - 0.5) * 0.1,
        }
        if let Some(to) = m["puts"].get(tick.to_string()) {
            p.pos = numbers(to);
        }
        let input = Input { forward: tick > 300 && tick < 320, ..Input::default() };
        p.step(input, TICK_DT, &places.all, false);
        f.update(TICK_DT, &Me::of(&p, 0.0));
        let hit = tick % 100 == 99 && robot.is_some() && f.robot.is_some();
        if hit {
            f.hit();
        }
        let mut out = p.pos.to_vec();
        out.extend([p.yaw, p.pitch, f.step as u8 as f64, f.up() as f64]);
        out.extend(f.goal());
        out.extend([on(hit), on(f.robot.is_some())]);
        if let Some(r) = &f.robot {
            out.extend(r.body.pos);
            out.extend([r.yaw, r.pitch]);
        }
        for e in std::mem::take(&mut f.events) {
            match e {
                FirstEvent::Step(s) => out.extend([1.0, s as u8 as f64]),
                FirstEvent::Back(to) => {
                    out.push(2.0);
                    out.extend(to);
                    p.pos = to;
                }
                FirstEvent::Left => out.push(3.0),
            }
        }
        // The web's `FirstMinute` takes the player's place before it is put back.
        tape.step(&out);
    }
    tape.end();
    put(&mut p, t.start.at);
    assert_eq!(p.vel, [0.0; 3]);
}

#[test]
fn what_is_said_of_shots_and_flicks_is_the_webs() {
    for p in list(&all()["patterns"]) {
        let marks: Vec<ShotMark> = list(&p["marks"]).iter().map(marked).collect();
        says(read(&p["drill"]), &marks, &p["says"]);
    }
    for t in list(&all()["tips"]) {
        let flicks: Vec<Flick> = list(&t["flicks"]).iter().map(flown).collect();
        assert_eq!(sens::tip(&flicks), t["tip"].as_f64());
    }
}

#[test]
fn the_weeks_their_points_and_medals_are_the_webs() {
    let weeks = &all()["weeks"];
    let turn = &tables().weekly.turn;
    for w in list(&weeks["all"]) {
        let [week, id, seed] = numbers(w);
        let w = Weekly::of(week as i64);
        assert_eq!((w.id(), f64::from(w.seed)), (turn[id as usize].id.as_str(), seed), "week {week}");
    }
    for t in list(&weeks["times"]) {
        let [now, week] = numbers(t);
        assert_eq!(week_of(now), week as i64);
    }
    for r in list(&weeks["runs"]) {
        let at = turn.iter().position(|t| Some(t.id.as_str()) == r["id"].as_str()).unwrap();
        let w = Weekly::of(tables().weekly.first + at as i64);
        let score = r["score"].as_f64().unwrap();
        let points = w.points(score as u32, r["t"].as_f64().unwrap(), r["perHit"].as_f64());
        assert_eq!((points, w.medal(score).into()), (read(&r["points"]), r["medal"].as_u64().unwrap()), "{r}");
    }
    for m in list(&weeks["medals"]) {
        let [drill, score, medal] = numbers(m);
        assert_eq!(f64::from(Drill::ALL[drill as usize].medal(score)), medal, "{m}");
    }
}
