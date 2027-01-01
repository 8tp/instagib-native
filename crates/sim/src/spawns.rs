//! `src/game/spawns.ts`: where to come back in a match alone, and which way one looks there. Online
//! the server decides both.

use std::f64::consts::{PI, TAU};

use crate::boxes::{Aabb, Vec3, ray_box};
use crate::constants::{EYE_HEIGHT, PLAYER_HEIGHT};
use crate::maths::{cos, hypot, max, min, sin};

/// Further than this from an enemy is no better.
const FAR: f64 = 30.0;
/// A watcher's crosshair matters this close, when it points this nearly at us (a cosine).
const AIM_RANGE: f64 = 50.0;
const AIM_DOT: f64 = 0.55;
const AIM_COST: f64 = 34.0;
/// Seconds, metres, and what it costs to come back where somebody just did.
const RECENT: f64 = 5.0;
const RECENT_RADIUS: f64 = 6.0;
const RECENT_COST: f64 = 16.0;
/// Never on top of a body.
const SEPARATION: f64 = 6.0;
const DEATH: f64 = 4.0;
const DEATH_RADIUS: f64 = 9.0;
/// Of the spawns this close to the best one chance decides.
const ABOUT_EQUAL: f64 = 4.0;
/// From best to worst: nothing against it, beside a fresh death (1), seen by an enemy, shut by the
/// mode, taken.
const SEEN: f64 = 2.0;
const SHUT: f64 = 2.5;
const TAKEN: f64 = 3.0;

/// What a mode has against a spawn: whether it is out of the question, and what it costs in metres.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub shut: bool,
    pub cost: f64,
}

/// Nothing solid between two points.
pub fn sight_clear(a: Vec3, b: Vec3, walls: &[Aabb]) -> bool {
    let way: Vec3 = std::array::from_fn(|i| b[i] - a[i]);
    let len = way.iter().map(|v| v * v).sum::<f64>().sqrt();
    if len < 1e-4 {
        return true;
    }
    let dir = way.map(|v| v / len);
    let (low, high): (Vec3, Vec3) =
        (std::array::from_fn(|i| a[i].min(b[i]) - 1e-6), std::array::from_fn(|i| a[i].max(b[i]) + 1e-6));
    !walls.iter().any(|wall| {
        // Most are nowhere near the line.
        (0..3).all(|i| wall.min[i] <= high[i] && wall.max[i] >= low[i])
            && ray_box(a, dir, wall).is_some_and(|t| t > 0.0 && t < len)
    })
}

/// Whether any of a body at `feet` can be seen from there: its knees, its chest or its head.
pub fn body_in_sight(eye: Vec3, feet: Vec3, walls: &[Aabb]) -> bool {
    [0.5, 1.1, 1.7].iter().any(|h| {
        let to = [feet[0], feet[1] + h, feet[2]];
        let way: Vec3 = std::array::from_fn(|i| to[i] - eye[i]);
        let len = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        let dir = way.map(|v| v / len.max(1e-6));
        !walls.iter().any(|w| ray_box(eye, dir, w).is_some_and(|t| t > 0.05 && t < len - 0.1))
    })
}

/// Whether whoever stands at `from` sees somebody at `at`.
pub fn can_see(from: Vec3, at: Vec3, walls: &[Aabb]) -> bool {
    let eye = [from[0], from[1] + EYE_HEIGHT, from[2]];
    // In the web's order, which decides about a look along the very edge of a wall.
    [at[1] + PLAYER_HEIGHT - 0.1, at[1] + 1.0].iter().any(|y| sight_clear(eye, [at[0], *y, at[2]], walls))
}

/// An enemy, and where they look when that matters.
#[derive(Clone, Copy, Debug)]
pub struct Threat {
    pub feet: Vec3,
    pub yaw: Option<f64>,
}

/// Who came back where, and who died, in the last seconds.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    recent: Vec<([f64; 2], f64)>,
    deaths: Vec<([f64; 2], f64)>,
    /// What the last choice made of each spawn, kept for its room only.
    ranked: Vec<(f64, f64)>,
}

impl Memory {
    pub fn step(&mut self, dt: f64) {
        for (list, lasts) in [(&mut self.recent, RECENT), (&mut self.deaths, DEATH)] {
            list.iter_mut().for_each(|m| m.1 += dt);
            list.retain(|m| m.1 < lasts);
        }
    }

    pub fn died(&mut self, at: Vec3) {
        self.deaths.push(([at[0], at[2]], 0.0));
    }

    /// The spawn to use: one nobody sees before one an enemy does, one away from a fresh death before
    /// one beside it. `chance` is asked once, for 0 to 1.
    pub fn choose(
        &mut self,
        spawns: &[Vec3],
        threats: &[Threat],
        bodies: &[Vec3],
        walls: &[Aabb],
        chance: impl FnOnce() -> f64,
    ) -> Option<usize> {
        self.choose_for(spawns, threats, bodies, walls, None, chance)
    }

    /// The same where the mode has a say, as King of the Hill does: `place` by the number of a spawn.
    pub fn choose_for(
        &mut self,
        spawns: &[Vec3],
        threats: &[Threat],
        bodies: &[Vec3],
        walls: &[Aabb],
        place: Option<&dyn Fn(usize) -> Place>,
        chance: impl FnOnce() -> f64,
    ) -> Option<usize> {
        let mut ranked = std::mem::take(&mut self.ranked);
        ranked.clear();
        ranked.extend(spawns.iter().enumerate().map(|(i, s)| {
            let (tier, score) = self.rank(*s, threats.iter().copied(), bodies, walls);
            match place {
                Some(of) => {
                    let Place { shut, cost } = of(i);
                    (if shut { max(SHUT, tier) } else { tier }, score - cost)
                }
                None => (tier, score),
            }
        }));
        let found = pick(&ranked, chance);
        self.ranked = ranked;
        let i = found?;
        self.recent.push(([spawns[i][0], spawns[i][2]], 0.0));
        Some(i)
    }

    /// How good a spawn is: the lower the first, the better; then the higher the second.
    pub fn rank(&self, s: Vec3, threats: impl Iterator<Item = Threat>, bodies: &[Vec3], walls: &[Aabb]) -> (f64, f64) {
        let far = |x: f64, z: f64| hypot(s[0] - x, s[2] - z);
        let taken = bodies.iter().any(|b| far(b[0], b[2]) < SEPARATION);
        let (mut nearest, mut aim, mut seen) = (f64::INFINITY, 0.0f64, false);
        for t in threats {
            let d = far(t.feet[0], t.feet[2]);
            nearest = min(nearest, d);
            let mut cost = 0.0;
            if let Some(yaw) = t.yaw.filter(|_| (0.01..AIM_RANGE).contains(&d)) {
                let dot = (-sin(yaw) * (s[0] - t.feet[0]) - cos(yaw) * (s[2] - t.feet[2])) / d;
                if dot > AIM_DOT {
                    cost = AIM_COST * ((dot - AIM_DOT) / (1.0 - AIM_DOT)) * (1.0 - 0.5 * (d / AIM_RANGE));
                }
            }
            // The look through the whole map only when the answer still changes something.
            if ((seen || taken) && cost <= aim) || !can_see(t.feet, s, walls) {
                continue;
            }
            (seen, aim) = (true, max(aim, cost));
        }
        let used = (self.recent.iter().filter(|(at, _)| far(at[0], at[1]) < RECENT_RADIUS))
            .map(|(_, age)| RECENT_COST * (1.0 - age / RECENT))
            .fold(0.0, f64::max);
        let killed = self.deaths.iter().any(|(at, _)| far(at[0], at[1]) < DEATH_RADIUS);
        let tier = match killed {
            _ if taken => TAKEN,
            _ if seen => SEEN,
            true => 1.0,
            false => 0.0,
        };
        (tier, min(nearest, FAR) - aim - used)
    }
}

/// One of those about as good as the best, by chance.
fn pick(ranked: &[(f64, f64)], chance: impl FnOnce() -> f64) -> Option<usize> {
    if ranked.is_empty() {
        return None;
    }
    let tier = ranked.iter().map(|r| r.0).fold(f64::INFINITY, f64::min);
    let best = ranked.iter().filter(|r| r.0 == tier).map(|r| r.1).fold(f64::NEG_INFINITY, f64::max);
    let good = || ranked.iter().enumerate().filter(|(_, r)| r.0 == tier && r.1 >= best - ABOUT_EQUAL);
    let count = good().count();
    let nth = ((chance() * count as f64) as usize).min(count.saturating_sub(1));
    good().nth(nth).map(|(i, _)| i)
}

/// Down the longest open view and not at a wall: for each direction the mean of a fan of rays, with a
/// slight pull toward the middle of the map. `bounds`: its corners.
pub fn spawn_yaw(at: Vec3, bounds: [f64; 6], walls: &[Aabb]) -> f64 {
    const FAN: [f64; 7] = [-0.5, -0.33, -0.17, 0.0, 0.17, 0.33, 0.5];
    let eye = [at[0], at[1] + EYE_HEIGHT, at[2]];
    // The rays run flat.
    let level: Vec<&Aabb> = walls.iter().filter(|b| b.min[1] < eye[1] && b.max[1] > eye[1]).collect();
    let cast = |yaw: f64| {
        let dir = [-sin(yaw), 0.0, -cos(yaw)];
        level.iter().filter_map(|b| ray_box(eye, dir, b).filter(|t| *t > 0.0)).fold(60.0, f64::min)
    };
    let (cx, cz) = ((bounds[0] + bounds[3]) / 2.0 - at[0], (bounds[2] + bounds[5]) / 2.0 - at[2]);
    let away = hypot(cx, cz);
    let away = if away == 0.0 { 1.0 } else { away };
    let (mut best, mut most) = (0.0, f64::NEG_INFINITY);
    for k in 0..64 {
        let yaw = f64::from(k) / 64.0 * TAU;
        let (mut sum, mut least) = (0.0, f64::INFINITY);
        for f in FAN {
            let d = cast(yaw + f);
            sum += d;
            if f.abs() < 0.2 {
                least = least.min(d);
            }
        }
        let middle = (-sin(yaw) * cx - cos(yaw) * cz) / away;
        let score = sum / FAN.len() as f64 + middle * 5.0 + least.min(10.0) * 2.0;
        if score > most {
            (best, most) = (yaw, score);
        }
    }
    if best > PI { best - TAU } else { best }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(min: Vec3, max: Vec3) -> Aabb {
        Aabb { min, max }
    }

    /// 2.2 m and the smallest bit less: one of them passes over this wall.
    #[test]
    fn a_look_along_the_edge_of_a_wall_is_the_webs() {
        let edge = wall([5.0, 0.0, -1.0], [6.0, 1.9, 1.0]);
        assert!(!can_see([0.0; 3], [10.0, 0.5, 0.0], &[edge]));
        assert!(can_see([0.0; 3], [10.0, 0.5001, 0.0], &[edge]));
    }

    #[test]
    fn a_wall_between_two_hides_them() {
        let walls = [wall([-5.0, 0.0, -5.5], [5.0, 3.0, -5.0])];
        assert!(!sight_clear([0.0, 1.6, 0.0], [0.0, 1.6, -10.0], &walls));
        assert!(sight_clear([0.0, 1.6, 0.0], [0.0, 1.6, -4.0], &walls));
        assert!(!body_in_sight([0.0, 1.6, 0.0], [0.0, 0.0, -10.0], &walls));
        // Over a low one the head shows.
        let low = [wall([-5.0, 0.0, -5.5], [5.0, 1.3, -5.0])];
        assert!(body_in_sight([0.0, 1.6, 0.0], [0.0, 0.0, -10.0], &low));
    }

    #[test]
    fn one_comes_back_where_nobody_looks() {
        let walls = [wall([-20.0, 0.0, -0.5], [20.0, 5.0, 0.5])];
        let spawns = [[0.0, 0.0, 15.0], [5.0, 0.0, -15.0], [-5.0, 0.0, 12.0]];
        let enemy = Threat { feet: [0.0, 0.0, 30.0], yaw: None };
        let mut memory = Memory::default();
        assert_eq!(memory.choose(&spawns, &[enemy], &[enemy.feet], &walls, || 0.99), Some(1), "behind the wall");
        // Somebody stands there now.
        let here = [enemy.feet, [5.0, 0.0, -14.0]];
        assert_ne!(memory.choose(&spawns, &[enemy], &here, &walls, || 0.0), Some(1));
    }

    #[test]
    fn one_looks_into_the_open() {
        // A long corridor along x, and we stand at its left end.
        let walls = [
            wall([-1.0, 0.0, -2.5], [40.0, 4.0, -2.0]),
            wall([-1.0, 0.0, 2.0], [40.0, 4.0, 2.5]),
            wall([-1.5, 0.0, -2.5], [-1.0, 4.0, 2.5]),
        ];
        let yaw = spawn_yaw([0.0; 3], [-1.5, 0.0, -2.5, 40.0, 4.0, 2.5], &walls);
        assert!(-yaw.sin() > 0.95, "{yaw}");
    }
}
