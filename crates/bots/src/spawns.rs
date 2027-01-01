//! The spawn helpers of `src/game/bot-nav.ts`. Which spawn is good is `ig_sim::spawns`; bots read it
//! too, for where somebody will be back is knowing the map.

use ig_sim::maths::hypot;
use ig_sim::spawns::{Memory, Threat};
use ig_sim::{Arena, Vec3};

use crate::{Chance, HEIGHT, RADIUS};

/// A spawn and how good it is, in the order the game would take them.
#[derive(Clone, Copy, Debug)]
pub struct Ranked {
    pub at: Vec3,
    tier: f64,
    score: f64,
    roll: f64,
}

/// Every spawn, the safest from all of `avoid` first, into `out`.
pub fn rank_spawns(arena: &Arena, avoid: &[Vec3], chance: Chance, out: &mut Vec<Ranked>) {
    // (Who looks where is not known here, so what a threat costs is only its sight.)
    let memory = Memory::default();
    out.clear();
    for at in &arena.spawns {
        let (tier, score) =
            memory.rank(*at, avoid.iter().map(|feet| Threat { feet: *feet, yaw: None }), avoid, &arena.boxes);
        out.push(Ranked { at: *at, tier, score, roll: chance() });
    }
    out.sort_by(|a, b| a.tier.total_cmp(&b.tier).then(b.score.total_cmp(&a.score)).then(a.roll.total_cmp(&b.roll)));
}

/// The safest spawn, with a little chance among equals; on a map without any, some free spot.
pub fn pick_spawn(arena: &Arena, avoid: &[Vec3], chance: Chance) -> Vec3 {
    let threats: Vec<Threat> = avoid.iter().map(|feet| Threat { feet: *feet, yaw: None }).collect();
    match Memory::default().choose(&arena.spawns, &threats, avoid, &arena.boxes, &mut *chance) {
        Some(i) => arena.spawns[i],
        None => free_spot(arena, avoid, RADIUS, chance),
    }
}

/// Somewhere on the floor with room for a body, and not beside anybody if that can be had.
pub fn free_spot(arena: &Arena, avoid: &[Vec3], radius: f64, chance: Chance) -> Vec3 {
    const Y: f64 = 0.05;
    let [x0, _, z0, x1, _, z1] = arena.bounds;
    let (wx, wz) = ((x1 - x0) / 2.0 - 1.5 - radius, (z1 - z0) / 2.0 - 1.5 - radius);
    let (cx, cz) = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    // All of a standing body, and not only its ends: a box may hang between.
    let heights = [0.15, 0.55, 0.95, 1.35, HEIGHT - 0.1];
    let inside = |x: f64, y: f64, z: f64| {
        arena.boxes.iter().any(|b| {
            x > b.min[0] - radius
                && x < b.max[0] + radius
                && y > b.min[1]
                && y < b.max[1]
                && z > b.min[2] - radius
                && z < b.max[2] + radius
        })
    };
    let mut free = None;
    for _ in 0..48 {
        let x = cx + (chance() - 0.5) * 2.0 * wx;
        let z = cz + (chance() - 0.5) * 2.0 * wz;
        if heights.iter().any(|h| inside(x, Y + h, z)) {
            continue;
        }
        if avoid.iter().all(|a| hypot(x - a[0], z - a[2]) > 5.0) {
            return [x, Y, z];
        }
        free = free.or(Some([x, Y, z]));
    }
    free.unwrap_or([arena.spawn[0], Y, arena.spawn[2]])
}
