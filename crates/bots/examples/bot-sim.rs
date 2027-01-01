//! The checks `scripts/bot-sim.ts` makes of the web game's bots, made of ours, in the same words, so that
//! the two can be laid side by side: do they get stuck or lost, how often do they hit.
//!
//!     cargo run --release -p ig-bots --example bot-sim [nav|aim|brawl] [map …]
//!
//! Every map begins with the same dice. Give the web's script mulberry32 from 1 for its `Math.random`, one
//! map at a time, and it prints the same lines. (Its old way of aiming, kept there to compare with, is not
//! ported.) Ends with 1 if a spawn is off the ground the bots know, or one of them leaves the world.

#[path = "../../sim/tests/kit/mod.rs"]
mod kit;

use std::collections::HashSet;
use std::process::ExitCode;
use std::thread::scope;

use ig_bots::{Brain, HEIGHT, Nav, RADIUS, Shot, Target, World, pick_spawn};
use ig_sim::constants::{PLAYER_RADIUS, RAIL_RANGE, TICK_DT};
use ig_sim::maths::{exp, hypot};
use ig_sim::{Aabb, Arena, Vec3, ray_box};
use kit::{Dice, arena};

const MAPS: [&str; 10] = [
    "causeway",
    "reactor",
    "lounge",
    "nuketown",
    "containeryard",
    "derrick",
    "deepend",
    "library",
    "backrooms",
    "plaza",
];
const KINDS: [&str; 6] = ["walk", "jump", "double", "boost", "drop", "door"];
const LEVELS: [(&str, f64); 4] = [("rookie", -1.0), ("easy", 0.0), ("medium", 0.5), ("hard", 1.0)];
const SECS: f64 = 180.0;

/// `toFixed(1)` and a percentage without decimals: a half goes up.
fn f1(n: f64) -> String {
    format!("{:.1}", if (n * 4.0).fract() == 0.0 { n + 0.001 } else { n })
}

fn pct(n: f64) -> String {
    format!("{}%", (n * 100.0 + 0.5).floor())
}

fn body(p: Vec3, r: f64) -> Aabb {
    Aabb { min: [p[0] - r, p[1], p[2] - r], max: [p[0] + r, p[1] + HEIGHT, p[2] + r] }
}

/// Sizes of the map's ground, and the spawns that are not on it.
fn nav(id: &str) -> (String, usize) {
    let g = Nav::new(&arena(id));
    let mut kinds = [0; 6];
    (0..g.nodes.len() as u32).flat_map(|n| g.links(n)).for_each(|l| kinds[l.kind as usize] += 1);
    let off = g.spawn_nodes.iter().filter(|n| n.is_none_or(|n| !g.nodes[n as usize].core)).count();
    let kinds: Vec<String> = KINDS.iter().zip(kinds).map(|(k, n)| format!("{k} {n}")).collect();
    let core = pct(g.core.len() as f64 / g.nodes.len() as f64);
    let error = if off > 0 { format!("  ERROR {off} spawn(s) off the core graph") } else { String::new() };
    (format!("{id:14} nodes {:<5} core {core:5} {}{error}", g.nodes.len(), kinds.join(" · ")), off)
}

struct Fighter {
    brain: Brain,
    alive: bool,
    back_in: f64,
    /// Ticks alive, and those of them on the move, in the water, and under it.
    ticks: [u32; 4],
    frags: u32,
    deaths: u32,
    /// Where it has been, in pieces of 8 by 8 by 3 metres.
    been: HashSet<[i64; 3]>,
}

fn piece([x, y, z]: Vec3) -> [i64; 3] {
    [x / 8.0, y / 3.0 + 0.5, z / 8.0].map(|v| v.floor() as i64)
}

/// Six bots, two of each skill, everybody against everybody, for three minutes.
fn brawl(id: &str) -> (Vec<String>, usize) {
    let (arena, mut dice) = (arena(id), Dice::new(1));
    let (nav, chance) = (Nav::new(&arena), &mut || dice.roll());
    let mut bots: Vec<Fighter> = Vec::new();
    for i in 0..6 {
        let others: Vec<Vec3> = bots.iter().map(|b| b.brain.pos).collect();
        let at = pick_spawn(&arena, &others, chance);
        let mut brain = Brain::new(i, at, LEVELS[1 + i / 2].1, chance);
        brain.respawn(at, &arena, chance);
        let (alive, been) = (true, HashSet::new());
        bots.push(Fighter { brain, alive, back_in: 0.0, ticks: [0; 4], frags: 0, deaths: 0, been });
    }
    let (mut bad, mut targets, mut shots) = (0, Vec::new(), Vec::<(usize, Shot)>::new());
    for t in 0..(SECS / TICK_DT).round() as u32 {
        let world = World::new(&arena, &nav, f64::from(t) * TICK_DT * 1000.0);
        targets.clear();
        let alive = bots.iter().filter(|b| b.alive);
        targets.extend(alive.map(|b| Target { id: b.brain.id, pos: b.brain.pos, team: None, invuln: false }));
        for i in 0..bots.len() {
            if !bots[i].alive {
                bots[i].back_in -= TICK_DT;
                if bots[i].back_in <= 0.0 {
                    let others: Vec<Vec3> = bots.iter().filter(|o| o.alive).map(|o| o.brain.pos).collect();
                    let at = pick_spawn(&arena, &others, chance);
                    bots[i].brain.respawn(at, &arena, chance);
                    bots[i].alive = true;
                }
                continue;
            }
            let b = &mut bots[i];
            shots.extend(b.brain.tick(TICK_DT, &world, &targets, None, chance).map(|s| (i, s)));
            let (p, vel) = (b.brain.pos, b.brain.vel);
            let depth = world.pool.map_or(0.0, |w| w.depth(p));
            if !(p[0] + p[1] + p[2]).is_finite() || p[1] < -3.0 {
                bad += 1;
                b.brain.respawn(pick_spawn(&arena, &[], chance), &arena, chance);
            }
            let is = [true, hypot(vel[0], vel[2]) > 1.0, depth > 0.25, depth > 1.8 && !b.brain.on_ground];
            b.ticks.iter_mut().zip(is).for_each(|(n, is)| *n += u32::from(is));
            b.been.insert(piece(p));
        }
        for (by, Shot { from, dir }) in shots.drain(..) {
            let (mut reach, mut hit) = (RAIL_RANGE, None);
            let walls = arena.boxes.iter().filter_map(|b| ray_box(from, dir, b));
            reach = walls.filter(|t| *t > 0.0).fold(reach, f64::min);
            for (i, _) in bots.iter().enumerate().filter(|(i, b)| *i != by && b.alive) {
                let t = ray_box(from, dir, &body(bots[i].brain.pos, RADIUS));
                if let Some(t) = t.filter(|t| *t > 0.0 && *t < reach) {
                    (reach, hit) = (t, Some(i));
                }
            }
            let end = std::array::from_fn(|i| from[i] + dir[i] * reach);
            bots.iter_mut().filter(|b| b.alive).for_each(|b| b.brain.hear(from, end, by, None, chance));
            if let Some(v) = hit {
                bots[by].frags += 1;
                let v = &mut bots[v];
                (v.alive, v.back_in, v.deaths) = (false, 1.5, v.deaths + 1);
            }
        }
    }
    let all: HashSet<[i64; 3]> = nav.core.iter().map(|n| piece(nav.at(*n))).collect();
    let (mins, mut line, mut lines) = (SECS / 60.0, Vec::new(), Vec::new());
    for (pair, (name, _)) in bots.chunks(2).zip(&LEVELS[1..]) {
        let sum = |of: &dyn Fn(&Fighter) -> f64| pair.iter().map(of).sum::<f64>();
        let (shots, frags) = (sum(&|b| b.brain.stats.shots.into()), sum(&|b| b.frags.into()));
        let (made, failed) = (sum(&|b| b.brain.stats.made.into()), sum(&|b| b.brain.stats.failed.into()));
        let been: HashSet<_> = pair.iter().flat_map(|b| &b.been).collect();
        line.push(format!(
            "{} k/m {} d/m {} acc {} stuck {}s/m trav {made}/{} mov {} cov {}",
            name[..1].to_uppercase(),
            f1(frags / mins / 2.0),
            f1(sum(&|b| b.deaths.into()) / mins / 2.0),
            pct(frags / shots.max(1.0)),
            f1(sum(&|b| b.brain.stats.stuck) / mins / 2.0),
            made + failed,
            pct(sum(&|b| b.ticks[1].into()) / sum(&|b| b.ticks[0].into()).max(1.0)),
            pct(been.len() as f64 / all.len() as f64),
        ));
    }
    if bad > 0 {
        lines.push(format!("{id}: ERROR {bad} NaN/out-of-world resets"));
    }
    lines.push(format!("{id:14} {}", line.join(" | ")));
    if arena.water.is_some() {
        let part = |k: usize| {
            let sum = |k: usize| bots.iter().map(|b| f64::from(b.ticks[k])).sum::<f64>();
            pct(sum(k) / sum(0))
        };
        lines.push(format!("{:14} in water {} of the time, head under {}", "", part(2), part(3)));
    }
    let kinds = KINDS.iter().enumerate().map(|(k, name)| {
        let of = |f: fn(&Brain) -> &[u32; 6]| bots.iter().map(|b| f(&b.brain)[k]).sum::<u32>();
        format!("{name} {}/{}", of(|b| &b.stats.made_kind), of(|b| &b.stats.failed_kind))
    });
    lines.push(format!("traversal ok/fail by kind: {}", kinds.collect::<Vec<_>>().join(" · ")));
    (lines, bad)
}

/// Somebody who runs to and fro across the line of fire, in short steps and long, and hops and dashes now
/// and then. Or stands still.
struct Dummy {
    pos: Vec3,
    strafes: bool,
    vel: [f64; 2],
    way: f64,
    flip: f64,
    dash: f64,
}

impl Dummy {
    fn step(&mut self, dt: f64, dice: &mut Dice) {
        if !self.strafes {
            return;
        }
        self.flip -= dt;
        let off = self.pos[0];
        if self.flip <= 0.0 || off.abs() > 9.0 {
            self.way = if off.abs() > 9.0 { -off.signum() } else { -self.way };
            let short = dice.roll() < 0.5;
            self.flip = if short { 0.25 + dice.roll() * 0.5 } else { 0.8 + dice.roll() * 1.2 };
            if dice.roll() < 0.15 {
                self.dash = 0.15;
            }
        }
        let fast = self.way * if self.dash > 0.0 { 22.0 } else { 9.0 };
        self.dash = (self.dash - dt).max(0.0);
        self.vel[0] += (fast - self.vel[0]) * (1.0 - exp(-14.0 * dt));
        if self.pos[1] <= 0.001 && dice.roll() < dt * 0.8 {
            self.vel[1] = 9.0;
        }
        self.vel[1] -= 25.0 * dt;
        self.pos[0] += self.vel[0] * dt;
        self.pos[1] = (self.pos[1] + self.vel[1] * dt).max(0.0);
        if self.pos[1] == 0.0 {
            self.vel[1] = self.vel[1].max(0.0);
        }
    }
}

/// An empty hall of 140 by 140 metres: `shell(70, 70, 24)`.
fn hall() -> Arena {
    let (r, h) = (70.0, 24.0);
    let wall = |min: Vec3, max: Vec3| Aabb { min, max };
    let boxes = vec![
        wall([-r, -1.0, -r], [r, 0.0, r]),
        wall([-r, h, -r], [r, h + 1.0, r]),
        wall([-r, 0.0, -r], [1.0 - r, h, r]),
        wall([r - 1.0, 0.0, -r], [r, h, r]),
        wall([-r, 0.0, -r], [r, h, 1.0 - r]),
        wall([-r, 0.0, r - 1.0], [r, h, r]),
    ];
    let spawns = [[-40.0, 0.0], [40.0, 0.0], [0.0, -40.0], [0.0, 40.0]].map(|[x, z]| [x, 0.05, z]).to_vec();
    Arena { boxes, spawns, spawn: [0.0, 0.05, 0.0], bounds: [-r, -1.0, -r, r, h + 1.0, r], ..Arena::default() }
}

/// How often a bot hits somebody 12, 22 and 35 metres away who stands still, and who strafes.
fn aim() {
    let (arena, mut dice) = (hall(), Dice::new(1));
    let nav = Nav::new(&arena);
    let world = World::new(&arena, &nav, 0.0);
    for (name, level) in LEVELS {
        let mut parts = Vec::new();
        for (strafes, range) in [false, true].into_iter().flat_map(|s| [12.0, 22.0, 35.0].map(|r| (s, r))) {
            let (mut hits, mut shots, mut first) = (0.0, 0.0, 0.0);
            for _ in 0..6 {
                let mut them = Dummy { pos: [0.0, 0.0, range], strafes, vel: [0.0; 2], way: 1.0, flip: 0.5, dash: 0.0 };
                let mut bot = Brain::new(0, arena.spawn, level, &mut || dice.roll());
                bot.respawn(arena.spawn, &arena, &mut || dice.roll());
                bot.yaw = 0.0;
                let mut began = None;
                for t in 0..(40.0 / TICK_DT) as u32 {
                    them.step(TICK_DT, &mut dice);
                    let target = [Target { id: 1, pos: them.pos, team: None, invuln: false }];
                    let Some(shot) = bot.tick(TICK_DT, &world, &target, None, &mut || dice.roll()) else { continue };
                    shots += 1.0;
                    began.get_or_insert(f64::from(t) * TICK_DT);
                    hits += f64::from(u8::from(ray_box(shot.from, shot.dir, &body(them.pos, PLAYER_RADIUS)).is_some()));
                }
                first += began.unwrap_or(-1.0);
            }
            let rate = pct(hits / f64::max(1.0, shots));
            parts.push(match strafes {
                true => format!("strafe@{range} {rate:>4}"),
                false => format!("still@{range} {rate:>4} (1st {:.2}s)", first / 6.0),
            });
        }
        println!("{name:7} {}", parts.join("  "));
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (modes, maps): (Vec<&str>, Vec<&str>) =
        args.iter().map(String::as_str).partition(|a| ["nav", "aim", "brawl"].contains(a));
    let maps = if maps.is_empty() { MAPS.to_vec() } else { maps };
    let wanted = |mode| modes.is_empty() || modes.contains(&mode);
    let mut errors = 0;
    if wanted("nav") {
        println!("== nav ==");
        for id in &maps {
            let (line, off) = nav(id);
            println!("{line}");
            errors += off;
        }
    }
    if wanted("aim") {
        println!("== aim ==");
        aim();
    }
    if wanted("brawl") {
        println!("== brawl ==");
        scope(|s| {
            let all: Vec<_> = maps.iter().map(|id| s.spawn(|| brawl(id))).collect();
            for map in all {
                let (lines, bad) = map.join().expect("a brawl that ends");
                println!("{}", lines.join("\n"));
                errors += bad;
            }
        });
    }
    println!("{errors} errors");
    ExitCode::from(u8::from(errors > 0))
}
