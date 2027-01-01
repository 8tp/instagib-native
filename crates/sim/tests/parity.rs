//! Holds the port against what the web game's own code did, recorded by `tools/export/vectors-moves.ts`:
//! walks on every map, in water, through doors and on belts, and answers to questions asked at random.

mod kit;

use ig_sim::carry::{Loud, carried_at};
use ig_sim::constants::{PITCH_LIMIT, RAIL_RANGE, TICK_DT};
use ig_sim::doors::{DoorWay, between, transit};
use ig_sim::hill::{Fighter, HillEvent, HillRules};
use ig_sim::maths::{atan2, cos, sin};
use ig_sim::spawns::{Memory, Place, Threat};
use ig_sim::{Arena, Input, Player, Vec3, nearest_wall, ray_box};
use kit::{Dice, Hash, Tape, arena, numbers};
use serde_json::Value;

const MS: f64 = TICK_DT * 1000.0;

fn recorded() -> Vec<Value> {
    serde_json::from_str(include_str!("moves.json")).expect("the exporter writes JSON")
}

fn on(flags: &[bool]) -> f64 {
    flags.iter().enumerate().fold(0, |sum, (n, on)| sum | u32::from(*on) << n).into()
}

#[test]
fn walks_like_the_web_game() {
    let mut ticks = 0;
    for map in recorded() {
        let id = map["map"].as_str().unwrap();
        let arena = arena(id);
        for (nth, walk) in map["walks"].as_array().unwrap().iter().enumerate() {
            ticks += walk_like(&arena, format!("{id} walk {nth}"), walk);
        }
    }
    println!("{ticks} ticks, the same to the last bit");
}

/// `walk` in `vectors-moves.ts`.
fn walk_like(arena: &Arena, at: String, walk: &Value) -> usize {
    let mut dice = Dice::new(walk["seed"].as_u64().unwrap() as u32);
    let from: Vec3 = numbers(&walk["at"]);
    let goal = walk.get("goal").map(numbers::<3>);
    let idle = walk["idle"].as_bool().unwrap_or(false);
    let ms = walk["ms"].as_f64().unwrap_or(0.0);
    let mut p = Player::new(from);
    let mut tape = Tape::new(at, walk);
    let (mut keys, mut pitch, mut turn, mut rise, mut held) = (1, 0.0, 0.0, 0.0, false);
    if let Some(goal) = goal {
        p.yaw = atan2(from[0] - goal[0], from[2] - goal[2]);
    }
    for t in 0..walk["steps"].as_u64().unwrap() {
        let (mut jump, mut dash, mut boost) = (false, false, false);
        if idle {
            keys = 0;
        } else if goal.is_some() {
            jump = dice.roll() < 0.02;
            dash = dice.roll() < 0.01;
        } else {
            if dice.roll() < 0.05 {
                keys = dice.below(16);
            }
            if dice.roll() < 0.06 {
                turn = (dice.roll() - 0.5) * 0.3;
                rise = (dice.roll() - 0.6) * 0.12;
            }
            jump = dice.roll() < 0.09;
            dash = dice.roll() < 0.15;
            boost = dice.roll() < 0.05;
            if dice.roll() < 0.04 {
                held = !held;
            }
        }
        p.yaw += turn;
        pitch = f64::clamp(pitch + rise, -PITCH_LIMIT, PITCH_LIMIT);
        p.pitch = pitch;
        p.hold_to_hop = t % 1000 < 700;
        let key = |n: usize| keys >> n & 1 == 1;
        let input = Input {
            forward: key(0),
            back: key(1),
            left: key(2),
            right: key(3),
            jump,
            dash,
            boost,
            boost_aim: None,
            jump_held: held,
            way: [0.0; 2],
        };
        p.step_on(input, TICK_DT, &arena.ground(ms + t as f64 * MS), t % 900 > 889);
        let e = p.events;
        let flags = on(&[
            p.on_ground,
            e.jumped,
            e.air_jumped,
            e.wall_jumped,
            e.boosted.is_some(),
            e.dashed.is_some(),
            e.landed.is_some(),
            p.boost_in_range,
            e.leapt,
            e.door.is_some(),
        ]);
        let ([x, y, z], [vx, vy, vz], [fx, fz]) = (p.pos, p.vel, p.floor.unwrap_or_default());
        tape.step(&[x, y, z, vx, vy, vz, p.yaw, flags, e.stepped, e.landed.unwrap_or(0.0), fx, fz]);
    }
    tape.end()
}

#[test]
fn answers_like_the_web_game() {
    for map in recorded() {
        let id = map["map"].as_str().unwrap();
        let (arena, a) = (arena(id), &map["answers"]);
        let mut dice = Dice::new(a["seed"].as_u64().unwrap() as u32);
        type Ask = fn(&Arena, &mut Dice) -> Hash;
        let asked: [(&str, Ask); 5] =
            [("rays", rays), ("floors", floors), ("tide", tide), ("doors", doors), ("spawns", spawns)];
        for (what, ask) in asked {
            assert_eq!(a[what].as_str().unwrap(), ask(&arena, &mut dice).hex(), "{id}: {what}");
        }
        let mut yaws = Hash::default();
        arena.spawns.iter().for_each(|s| _ = yaws.add(&[arena.spawn_yaw(*s)]));
        arena.spawns[..3].iter().for_each(|s| _ = yaws.add(&[arena.spawn_yaw([s[0] + 1.0, s[1], s[2] - 0.5])]));
        assert_eq!(a["yaws"].as_str().unwrap(), yaws.hex(), "{id}: where one looks");
    }
}

fn rays(arena: &Arena, dice: &mut Dice) -> Hash {
    let mut hash = Hash::default();
    for _ in 0..400 {
        let o = arena.spawns[dice.below(arena.spawns.len())];
        let (a, up) = (dice.roll() * 6.25, (dice.roll() - 0.5) * 2.0);
        let (from, dir) = ([o[0], o[1] + 1.6, o[2]], [cos(a) * cos(up), sin(up), sin(a) * cos(up)]);
        let hits = arena.boxes.iter().filter_map(|b| ray_box(from, dir, b).filter(|t| *t > 0.0));
        let best = hits.fold(RAIL_RANGE, f64::min);
        hash.add(&[best]);
        // Ours for shots multiplies where the web game divides.
        let wall = nearest_wall(from, dir, &arena.boxes).map_or(RAIL_RANGE, |w| w.0);
        assert!((wall - best).abs() < 1e-12, "{wall} is not {best}");
    }
    hash
}

fn floors(arena: &Arena, dice: &mut Dice) -> Hash {
    let mut hash = Hash::default();
    for _ in 0..2000 {
        let b = arena.boxes[dice.below(arena.boxes.len())];
        let at = [
            b.min[0] + dice.roll() * (b.max[0] - b.min[0]),
            b.max[1] + (dice.roll() - 0.3) * 0.4,
            b.min[2] + dice.roll() * (b.max[2] - b.min[2]),
        ];
        let [x, z] = carried_at(&arena.boxes, &arena.belts, at).unwrap_or_default();
        let tag = Loud::box_under(&arena.boxes, at, 0.6).map_or(0, |i| arena.tags[i].len());
        let dist = dice.roll() * 30.0;
        let reach = arena.loud.as_ref().map_or(20.0, |l| l.reach(&arena.boxes, at, 20.0, dist));
        hash.add(&[x, z, tag as f64, reach]);
    }
    hash
}

fn tide(arena: &Arena, dice: &mut Dice) -> Hash {
    let mut hash = Hash::default();
    for _ in 0..if arena.water.is_some() { 1000 } else { 0 } {
        let spec = arena.water.unwrap().tide;
        let t = spec.at(dice.roll() * 400_000.0);
        let wet = spec.since_wet(dice.roll() * 200_000.0, dice.roll() * 7.0, 60.0);
        hash.add(&[t.level, t.rate, t.t, f64::from(t.phase as u8), wet]);
    }
    hash
}

fn doors(arena: &Arena, dice: &mut Dice) -> Hash {
    let mut hash = Hash::default();
    let ways: &[DoorWay] = &arena.ways;
    for _ in 0..if ways.is_empty() { 0 } else { 2000 } {
        let way = ways[dice.below(ways.len())];
        let mut near = |at: Vec3| {
            let x = at[0] + (dice.roll() - 0.5) * 5.0;
            let y = at[1] + (dice.roll() - 0.3) * 3.0;
            [x, y, at[2] + (dice.roll() - 0.5) * 5.0]
        };
        let (from, to) = (near(way.from.at), near(way.to.at));
        let (slack, f) = (dice.roll() * 0.5, dice.roll());
        match transit(ways, from, to, slack) {
            Some(t) => hash.add(&[t.way.index as f64, t.t]).add(&t.moved).add(&t.at).add(&t.out),
            None => hash.add(&[-1.0]),
        };
        let (a, b) = (dice.roll() * 9.0 - 4.0, dice.roll() * 9.0 - 4.0);
        match between(ways, (from, a), (to, b), f) {
            Some((at, yaw)) => hash.add(&at).add(&[yaw]),
            None => hash.add(&[0.0]),
        };
    }
    hash
}

fn spawns(arena: &Arena, dice: &mut Dice) -> Hash {
    let (mut hash, mut memory) = (Hash::default(), Memory::default());
    let b = arena.bounds;
    for i in 0..120 {
        let people: Vec<Threat> = (0..1 + dice.below(9))
            .map(|_| {
                let feet = arena.spawns[dice.below(arena.spawns.len())];
                Threat { feet, yaw: if dice.roll() < 0.5 { None } else { Some(dice.roll() * 7.0 - 3.5) } }
            })
            .collect();
        let people: Vec<Threat> = people
            .iter()
            .map(|t| {
                let x = t.feet[0] + (dice.roll() - 0.5) * 16.0;
                Threat { feet: [x, t.feet[1], t.feet[2] + (dice.roll() - 0.5) * 16.0], yaw: t.yaw }
            })
            .collect();
        let foes: Vec<Threat> = people.iter().copied().filter(|_| dice.roll() < 0.7).collect();
        let bodies: Vec<Vec3> = people.iter().map(|t| t.feet).collect();
        let places: Vec<Place> =
            arena.spawns.iter().map(|_| Place { shut: dice.roll() < 0.5, cost: dice.roll() * 30.0 }).collect();
        if dice.roll() < 0.5 {
            let x = b[0] + dice.roll() * (b[3] - b[0]);
            let y = dice.roll() * 16.0;
            memory.died([x, y, b[2] + dice.roll() * (b[5] - b[2])]);
        }
        let place: &dyn Fn(usize) -> Place = &|i| places[i];
        let place = (i % 3 == 0).then_some(place);
        let at = memory.choose_for(&arena.spawns, &foes, &bodies, &arena.boxes, place, || dice.roll());
        hash.add(&arena.spawns[at.unwrap()]);
        memory.step(TICK_DT * 40.0);
    }
    hash
}

#[test]
fn the_hill_goes_like_the_web_games() {
    for map in recorded() {
        let arena = arena(map["map"].as_str().unwrap());
        for run in map["hills"].as_array().unwrap() {
            let teams = run["teams"].as_bool().unwrap();
            hill_like(&arena, format!("{} in teams: {teams}", arena.id), teams, run);
        }
    }
}

/// `hillOf` in `vectors-moves.ts`.
fn hill_like(arena: &Arena, at: String, teams: bool, run: &Value) {
    let mut dice = Dice::new(run["seed"].as_u64().unwrap() as u32);
    let mut tape = Tape::new(at, run);
    let mut rules = HillRules::new(&arena.hills, 0.0, &mut || dice.roll()).unwrap();
    let (mut people, mut points) = ([(0, 1.0, true); 6], 0);
    for t in 1..=run["steps"].as_u64().unwrap() {
        for (hill, off, up) in &mut people {
            if dice.roll() < 0.004 {
                *hill = dice.below(arena.hills.len());
            }
            if dice.roll() < 0.006 {
                *off = dice.roll() * 1.7;
            }
            if dice.roll() < 0.002 {
                *up = !*up;
            }
        }
        let up = people.iter().enumerate().filter(|(_, p)| p.2).map(|(id, &(hill, off, _))| {
            let h = &arena.hills[hill];
            let pos = [h.at[0] + (h.size[0] / 2.0) * off, h.at[1] + off, h.at[2]];
            Fighter { id, side: if teams { id % 2 } else { id }, pos }
        });
        let up: Vec<Fighter> = up.collect();
        rules.step(t as f64 * MS, MS, &up, true, &mut || dice.roll());
        let n = |v: Option<usize>| v.map_or(-1.0, |v| v as f64);
        let (at, next) = (rules.at as f64, rules.next as f64);
        let mut state = vec![at, next, rules.moves_at, n(rules.holder), n(rules.side), n(rules.rival)];
        state.extend([on(&[rules.contested]), on(&[rules.shows_next]), f64::from(rules.held)]);
        state.extend(rules.on.iter().map(|id| *id as f64));
        for e in &rules.events {
            state.push(match e {
                HillEvent::Taken { .. } => 0.0,
                HillEvent::Lost { .. } => 1.0,
                HillEvent::Contested => 2.0,
                HillEvent::Point { .. } => 3.0,
                HillEvent::Next => 4.0,
                HillEvent::Moved => 5.0,
            });
            points += u64::from(matches!(e, HillEvent::Point { .. }));
        }
        tape.step(&state);
    }
    tape.end();
    assert_eq!(Some(points), run["points"].as_u64());
}
