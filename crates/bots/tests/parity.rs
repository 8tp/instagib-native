//! Holds the port against the web game's own bots, recorded by `tools/export/vectors-nav.ts` and
//! `vectors-bots.ts`: the map of the ground of every map, what it answers, and whole matches, of every
//! skill, with teams, water, doors and the hill.

#[path = "../../sim/tests/kit/mod.rs"]
mod kit;

use std::f64::consts::PI;
use std::thread::scope;

use ig_bots::hill::HillWays;
use ig_bots::skill::{HARD, Level, MEDIUM, ROOKIE};
use ig_bots::{MOST, Nav, PLAYER, Search, Squad, Target, Taste, World, free_spot, rank_spawns};
use ig_sim::constants::{EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS, RAIL_RANGE, TICK_DT};
use ig_sim::hill::{HillEvent, HillRules};
use ig_sim::maths::hypot3;
use ig_sim::spawns::{Memory, Threat};
use ig_sim::{Aabb, Arena, Input, Player, Vec3, ray_box};
use kit::{Dice, Hash, Tape, arena};
use serde_json::Value;

const MS: f64 = TICK_DT * 1000.0;

fn recorded(file: &str) -> Vec<Value> {
    serde_json::from_str(file).expect("the exporter writes JSON")
}

fn on(flag: bool) -> f64 {
    f64::from(u8::from(flag))
}

/// JavaScript's -1 for nothing.
fn node(id: Option<u32>) -> f64 {
    id.map_or(-1.0, f64::from)
}

#[test]
fn the_ground_is_the_web_games() {
    let maps = recorded(include_str!("nav.json"));
    assert_eq!(maps.len(), 11);
    scope(|s| maps.iter().for_each(|m| _ = s.spawn(|| ground(m))));
}

fn ground(m: &Value) {
    let id = m["map"].as_str().unwrap();
    let arena = arena(id);
    let nav = Nav::new(&arena);
    assert_eq!(Some(nav.nodes.len() as u64), m["nodes"].as_u64(), "{id}: nodes");
    let (mut nodes, mut links, mut lists) = (Hash::default(), Hash::default(), Hash::default());
    let mut kinds = [0u64; 6];
    for (i, n) in nav.nodes.iter().enumerate() {
        nodes.add(&n.at).add(&[on(n.core), n.vis]);
        let of = nav.links(i as u32);
        links.add(&[of.len() as f64]);
        for l in of {
            links.add(&[l.to.into(), l.kind as u8 as f64, l.cost]);
            kinds[l.kind as usize] += 1;
        }
    }
    let want: Vec<u64> = m["kinds"].as_array().unwrap().iter().map(|k| k.as_u64().unwrap()).collect();
    assert_eq!(kinds.to_vec(), want, "{id}: links of each kind");
    nav.core.iter().chain(&nav.power).for_each(|i| _ = lists.add(&[f64::from(*i)]));
    nav.spawn_nodes.iter().for_each(|i| _ = lists.add(&[node(*i)]));
    nav.doors.iter().for_each(|d| _ = lists.add(&[d.from.into(), d.to.into()]).add(&d.aim));
    for (what, hash, want) in [("nodes", nodes, 0), ("links", links, 1), ("lists", lists, 2)] {
        assert_eq!(Some(hash.hex().as_str()), m["hashes"][want].as_str(), "{id}: {what}");
    }
    answers(id, &arena, &nav, m);
}

/// As many answers to one hash as in `asked` of `vectors-nav.ts`.
fn asked(what: &str, want: &Value, mut ask: impl FnMut(&mut Hash)) {
    for (i, want) in want.as_array().unwrap().iter().enumerate() {
        let mut h = Hash::default();
        (0..100).for_each(|_| ask(&mut h));
        assert_eq!(Some(h.hex().as_str()), want.as_str(), "{what}, hundred {i}");
    }
}

fn answers(id: &str, arena: &Arena, nav: &Nav, m: &Value) {
    let mut dice = Dice::new(m["seed"].as_u64().unwrap() as u32);
    let [x0, y0, z0, x1, y1, z1] = arena.bounds;
    let spot = |dice: &mut Dice| -> Vec3 {
        let x = x0 + dice.roll() * (x1 - x0);
        let y = y0 + dice.roll() * f64::min(14.0, y1 - y0);
        [x, y, z0 + dice.roll() * (z1 - z0)]
    };
    let count = nav.nodes.len();
    let tastes = [ROOKIE, MEDIUM, HARD].map(|l| Level::new(l).kind_cost);
    let (mut search, mut found) = (Search::default(), 0);
    asked(&format!("{id}: paths"), &m["paths"], |h| {
        let (a, b, taste) = (dice.below(count) as u32, dice.below(count) as u32, dice.below(4));
        let most = if dice.roll() < 0.2 { 600 } else { MOST };
        let kind_cost = tastes.get(taste).unwrap_or(&[1.0; 5]);
        let mut ok = search.find(nav, a, b, Taste { kind_cost, banned: &[], most });
        if ok && search.path.len() > 2 && dice.roll() < 0.5 {
            let i = dice.below(search.path.len() - 1);
            let banned = [((search.path[i], search.path[i + 1]), f64::INFINITY)];
            ok = search.find(nav, a, b, Taste { kind_cost, banned: &banned, most: MOST });
        }
        found += u64::from(ok);
        h.add(&[if ok { search.path.len() as f64 } else { -1.0 }]);
        search.path.iter().filter(|_| ok).for_each(|i| _ = h.add(&[f64::from(*i)]));
    });
    assert_eq!(Some(found), m["found"].as_u64(), "{id}: ways found");
    let mut near = Vec::new();
    asked(&format!("{id}: spots"), &m["spots"], |h| {
        let (p, q) = (spot(&mut dice), spot(&mut dice));
        let r = 1.0 + dice.roll() * 20.0;
        h.add(&[node(nav.nearest(p, r, dice.roll() < 0.5))]);
        nav.near(p[0], p[2], r, &mut near);
        near.iter().for_each(|i| _ = h.add(&[f64::from(*i)]));
        h.add(&[on(nav.index.segment_clear(p, q, if dice.roll() < 0.5 { 0.3 } else { 0.0 }))]);
        h.add(&[nav.index.ground_below(p[0], p[2], p[1], dice.roll())]);
        let (wide, high) = (0.2 + dice.roll(), 1.0 + dice.roll());
        h.add(&[on(nav.index.capsule_free(p[0], p[1], p[2], wide, high))]);
        let n = dice.below(count) as u32;
        let to = match nav.links(n) {
            [] => n,
            links => links[dice.below(links.len())].to,
        };
        h.add(&[on(nav.walkable(nav.at(n), nav.at(to)))]);
    });
    let mut ranked = Vec::new();
    asked(&format!("{id}: spawns"), &m["spawns"], |h| {
        let n = dice.below(6);
        let avoid: Vec<Vec3> = (0..n).map(|_| spot(&mut dice)).collect();
        rank_spawns(arena, &avoid, &mut || dice.roll(), &mut ranked);
        ranked.iter().for_each(|r| _ = h.add(&r.at));
        h.add(&free_spot(arena, &avoid, ig_bots::RADIUS, &mut || dice.roll()));
    });
    // What the hill says about the spawns, for every hill and the one after it.
    let ways = HillWays::new(arena, nav);
    let Some(mut rules) = HillRules::new(&arena.hills, 0.0, &mut || 0.0) else { return };
    let hills = arena.hills.len();
    for (k, want) in m["places"].as_array().unwrap().iter().enumerate() {
        (rules.at, rules.next, rules.shows_next) = (k / hills, k % hills, k / hills != k % hills);
        let (place, mut h) = (ways.place(&rules), Hash::default());
        for p in (0..arena.spawns.len()).map(&place) {
            h.add(&[on(p.shut), p.cost]);
        }
        assert_eq!(Some(h.hex().as_str()), want.as_str(), "{id}: spawns for hills {k}");
    }
}

#[test]
fn matches_go_as_in_the_web_game() {
    // Any other recording of the same kind, for a longer look.
    let all = match std::env::var("IG_MATCHES") {
        Ok(path) => recorded(&std::fs::read_to_string(path).expect("a recording")),
        Err(_) => recorded(include_str!("matches.json")),
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let (threads, ticks) = (std::thread::available_parallelism().map_or(4, |n| n.get().min(6)), all.len());
    let played: Vec<usize> = scope(|s| {
        let work = || {
            let mut ticks = 0;
            while let Some(m) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                ticks += play(m);
            }
            ticks
        };
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        all.into_iter().map(|t| t.join().expect("a match that is not the web's")).collect()
    });
    println!("{ticks} matches, {} ticks, the same to the last bit", played.iter().sum::<usize>());
}

fn body([x, y, z]: Vec3) -> Aabb {
    Aabb {
        min: [x - PLAYER_RADIUS, y, z - PLAYER_RADIUS],
        max: [x + PLAYER_RADIUS, y + PLAYER_HEIGHT, z + PLAYER_RADIUS],
    }
}

/// How long the web game shows whoever shot us.
const KILLCAM: f64 = 2.4;

/// The player's enemies: who, where, and which way they look.
fn foes(squad: &Squad, team: Option<u8>) -> Vec<(usize, Vec3, f64)> {
    let all = squad.bots.iter().enumerate().filter(|(_, b)| b.alive && (team.is_none() || b.brain.team != team));
    all.map(|(i, b)| (i, b.brain.pos, b.brain.yaw)).collect()
}

/// The player shoots at the nearest, and not always well. Whether somebody fell.
fn shoot(
    arena: &Arena,
    squad: &mut Squad,
    me: &Player,
    team: Option<u8>,
    memory: &mut Memory,
    mine: &mut Dice,
    chance: &mut impl FnMut() -> f64,
) -> bool {
    let far = |p: Vec3| hypot3(p[0] - me.pos[0], p[1] - me.pos[1], p[2] - me.pos[2]);
    let mut near: Option<(usize, Vec3, f64)> = None;
    for f in foes(squad, team) {
        if near.is_none_or(|n| far(f.1) < far(n.1)) {
            near = Some(f);
        }
    }
    let Some((victim, at, _)) = near else { return false };
    let from = [me.pos[0], me.pos[1] + EYE_HEIGHT, me.pos[2]];
    let wild = if mine.roll() < 0.5 { 0.0 } else { 3.0 };
    let mut off = || (mine.roll() - 0.5) * wild;
    let d = [at[0] - from[0] + off(), at[1] + 1.0 - from[1] + off(), at[2] - from[2] + off()];
    let len = hypot3(d[0], d[1], d[2]);
    let dir = d.map(|v| v / len);
    let walls = arena.boxes.iter().filter_map(|b| ray_box(from, dir, b));
    let reach = walls.filter(|t| *t > 0.0).fold(RAIL_RANGE, f64::min);
    let end = std::array::from_fn(|i| from[i] + dir[i] * reach);
    squad.hear(from, end, PLAYER, team, chance);
    let hit = ray_box(from, dir, &body(at)).is_some_and(|t| t > 0.0 && t < reach);
    if hit {
        squad.kill(victim, memory);
    }
    hit
}

/// `play` of `vectors-bots.ts`.
fn play(m: &Value) -> usize {
    let id = m["map"].as_str().unwrap();
    let seed = m["seed"].as_u64().unwrap() as u32;
    let flag = |key: &str| m.get(key).and_then(Value::as_bool).unwrap_or(false);
    let (game, teams, starts) = (flag("game"), flag("teams"), m.get("ms").and_then(Value::as_f64).unwrap_or(0.0));
    let arena = arena(id);
    let nav = Nav::new(&arena);
    let (mut theirs, mut mine) = (Dice::new(seed), Dice::new(seed + 1));
    let mut chance = || theirs.roll();
    let levels: Vec<f64> = m["levels"].as_array().unwrap().iter().map(|l| l.as_f64().unwrap()).collect();
    let mut me = Player::new(arena.spawn);
    let mut squad = Squad::new(&World::new(&arena, &nav, starts), &levels, me.pos, &mut chance);
    squad.set_teams(teams);
    let team = teams.then_some(0);
    let mut hill = flag("hill").then(|| HillRules::new(&arena.hills, 0.0, &mut chance).expect("a map with hills"));
    let ways = HillWays::new(&arena, &nav);
    let mut memory = Memory::default();
    let mut tape = Tape::new(format!("{id} {seed}"), m);
    let (mut keys, mut turn, mut dead, mut safe, mut wait) = (1, 0.0, 0.0, 1.5, 2.0);
    let (mut now, mut score, mut says, mut up) = (0.0, 0, Vec::new(), Vec::new());
    for t in 0..m["steps"].as_u64().unwrap() {
        memory.step(TICK_DT);
        let world = World::new(&arena, &nav, starts + t as f64 * MS);
        let frozen = t < 64;
        says.clear();
        safe = f64::max(0.0, safe - TICK_DT);
        wait -= TICK_DT;
        let place = hill.as_ref().map(|rules| ways.place(rules));
        let place = place.as_ref().map(|p| p as &dyn Fn(usize) -> ig_sim::spawns::Place);
        let late = dead > 0.0;
        if dead > 0.0 {
            dead -= TICK_DT;
            if dead <= 0.0 && !game {
                let of = |f: (usize, Vec3, f64)| Threat { feet: f.1, yaw: Some(f.2 + PI) };
                let threats: Vec<Threat> = foes(&squad, team).into_iter().map(of).collect();
                let bodies: Vec<Vec3> = squad.bots.iter().filter(|b| b.alive).map(|b| b.brain.pos).collect();
                let to = memory.choose_for(&arena.spawns, &threats, &bodies, &arena.boxes, place, &mut chance);
                me = Player::new(to.map_or(arena.spawn, |i| arena.spawns[i]));
                me.yaw = arena.spawn_yaw(me.pos);
                safe = 1.5;
            }
        }
        if dead <= 0.0 && (game || !late) {
            if mine.roll() < 0.03 {
                keys = if mine.roll() < 0.7 { 1 } else { mine.below(16) };
            }
            if mine.roll() < 0.04 {
                turn = (mine.roll() - 0.5) * 0.12;
            }
            let (jump, dash, boost) = (mine.roll() < 0.02, mine.roll() < 0.01, mine.roll() < 0.006);
            me.yaw += turn;
            me.pitch = -0.4;
            let key = |n: usize| keys >> n & 1 == 1;
            let input = Input {
                forward: key(0),
                back: key(1),
                left: key(2),
                right: key(3),
                jump,
                dash,
                boost,
                jump_held: t % 200 < 60,
                ..Input::default()
            };
            me.step_on(input, TICK_DT, &arena.ground(starts + t as f64 * MS), frozen);
            if !game && !frozen && wait <= 0.0 {
                wait = 1.2 + mine.roll();
                score += u64::from(shoot(&arena, &mut squad, &me, team, &mut memory, &mut mine, &mut chance));
            }
        }
        let player = |dead: f64, pos: Vec3, safe: f64| {
            (dead <= 0.0).then_some(Target { id: PLAYER, pos, team, invuln: safe > 0.0 })
        };
        squad.tick(TICK_DT, &world, player(dead, me.pos, safe), frozen, &mut memory, place, &mut chance);
        for fired in std::mem::take(&mut squad.fired) {
            let hit =
                squad.resolve(fired, &world, player(dead, me.pos, safe), hill.is_none(), &mut memory, &mut chance);
            let victim = hit.victim.map_or(-1.0, |v| if v == PLAYER { 99.0 } else { v as f64 });
            says.push(fired.by as f64);
            [fired.shot.from, fired.shot.dir, hit.end].iter().for_each(|v| says.extend(v));
            says.push(victim);
            if hit.victim == Some(PLAYER) {
                memory.died(me.pos);
                dead = if game { KILLCAM } else { 2.0 };
                if game {
                    let of = |f: (usize, Vec3, f64)| Threat { feet: f.1, yaw: None };
                    let threats: Vec<Threat> = foes(&squad, team).into_iter().map(of).collect();
                    let bodies: Vec<Vec3> = squad.bots.iter().filter(|b| b.alive).map(|b| b.brain.pos).collect();
                    let to = memory.choose_for(&arena.spawns, &threats, &bodies, &arena.boxes, place, &mut chance);
                    me.respawn(to.map_or(arena.spawn, |i| arena.spawns[i]));
                    me.yaw = arena.spawn_yaw(me.pos);
                    safe = KILLCAM + 1.5;
                }
            }
        }
        if let Some(rules) = hill.as_mut().filter(|_| !frozen) {
            now += MS;
            squad.fighters(teams, player(dead, me.pos, safe), &mut up);
            rules.step(now, MS, &up, true, &mut chance);
            for e in &rules.events {
                match e {
                    HillEvent::Point { id: PLAYER, .. } => score += 1,
                    HillEvent::Point { id, .. } => squad.bots[*id].frags += 1,
                    _ => {}
                }
            }
            squad.seek_hill(rules, now, teams);
        }
        if game && dead <= 0.0 && !frozen && wait <= 0.0 {
            wait = 1.2 + mine.roll();
            let hit = shoot(&arena, &mut squad, &me, team, &mut memory, &mut mine, &mut chance);
            score += u64::from(hit && hill.is_none());
        }
        for b in &squad.bots {
            let s = &b.brain;
            let who = s.engaged.map_or(-1.0, |id| if id == PLAYER { 99.0 } else { id as f64 });
            says.push(on(b.alive) + on(s.on_ground) * 2.0 + on(b.taunting()) * 4.0);
            says.extend(s.pos.iter().chain(&s.vel));
            says.extend([s.yaw, s.pitch, who]);
        }
        says.extend(me.pos);
        says.push(on(dead > 0.0));
        tape.step(&says);
    }
    let ticks = tape.end();
    assert_eq!(Some(score), m["score"].as_u64(), "{id} {seed}: the player's score");
    for (b, want) in squad.bots.iter().zip(m["bots"].as_array().unwrap()) {
        assert_eq!(Some(b.name.as_str()), want["name"].as_str(), "{id} {seed}");
        let s = &b.brain.stats;
        let mut is = vec![s.shots.into(), s.made.into(), s.failed.into(), s.repaths.into(), s.stuck];
        is.extend(s.made_kind.iter().chain(&s.failed_kind).map(|n| f64::from(*n)));
        let numbers = |v: &Value| -> Vec<f64> { v.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect() };
        assert_eq!(is, numbers(&want["stats"]), "{id} {seed}: {}", b.name);
        assert_eq!([b.frags, b.deaths].map(f64::from), numbers(&want["score"])[..2], "{id} {seed}: {}", b.name);
    }
    ticks
}
