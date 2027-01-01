//! What is around us: what a wall is made of that a rail struck, and what bodies do to water and to
//! doors that lead somewhere else. `fx/surfaces.ts`, `water/view.ts` and `doors/view.ts` of the web
//! game, as far as they are heard.

use std::collections::HashMap;

use ig_audio::{House, Splash, Stuff};
use ig_pack::Map;
use ig_sim::doors::{DoorWay, HALF, HEIGHT, transit};
use ig_sim::tide::{Phase, Tide};
use ig_sim::{Arena, Vec3};

use crate::play::Who;

/// How near to a face a rail has to end to have struck it.
const NEAR: f64 = 0.03;

/// The boxes of a map, and what each side of them is made of.
#[derive(Default)]
pub(super) struct Walls(Vec<([f64; 6], [u32; 6])>);

impl Walls {
    pub fn of(map: &Map) -> Walls {
        Walls(map.boxes.iter().copied().zip(map.surfaces.iter().copied()).collect())
    }

    /// What is at the end of a rail.
    pub fn stuff(&self, p: Vec3) -> Stuff {
        let on = |b: &[f64; 6]| (0..3).all(|i| p[i] >= b[i] - NEAR && p[i] <= b[i + 3] + NEAR);
        let Some((b, sides)) = self.0.iter().find(|(b, _)| on(b)) else { return Stuff::default() };
        let side = (0..3).find_map(|i| match () {
            _ if (p[i] - b[i + 3]).abs() < NEAR => Some(2 * i),
            _ if (p[i] - b[i]).abs() < NEAR => Some(2 * i + 1),
            _ => None,
        });
        Stuff::of(sides[side.unwrap_or(5)] >> 24)
    }
}

/// Something to be heard, where, and how loud.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Heard {
    Splash(Splash, Vec3, f64),
    Door(House, Vec3, f64),
    /// The water is about to rise.
    Alarm,
}

struct Body {
    at: Vec3,
    /// How deep its feet are, below 0 out of the water.
    depth: f64,
    /// Metres since its last stroke.
    stride: f64,
    seen: bool,
}

/// Somebody who runs at a door stirs it on the far side: so many metres and seconds before.
const WARN: f64 = 6.0;
const WARN_TIME: f64 = 0.4;
/// Further in one frame nobody swims.
const LEAP: f64 = 4.0;

#[derive(Default)]
pub(super) struct Around {
    arena: Arena,
    tide: Option<Tide>,
    warned: bool,
    bodies: HashMap<Who, Body>,
    /// For each way through a door: how much it stirs, and whether that was heard.
    stirs: Vec<(f64, bool)>,
    /// Since the last step.
    wants: Vec<f64>,
}

impl Around {
    pub fn of(map: &Map) -> Around {
        let arena = map.arena();
        let ways = arena.ways.len();
        Around { arena, stirs: vec![(0.0, false); ways], wants: vec![0.0; ways], ..Around::default() }
    }

    /// Where the pumps are.
    pub fn well(&self) -> Option<Vec3> {
        let water = self.arena.water?;
        Some([water.well[0], self.tide?.level, water.well[1]])
    }

    /// How hard the water pours in, and out: 0 to 1.
    pub fn rush(&self) -> [f64; 2] {
        let rate = self.tide.map_or(0.0, |t| t.rate) / 0.32;
        [rate.clamp(0.0, 1.0), (-rate).clamp(0.0, 1.0)]
    }

    fn in_pool(&self, [x, _, z]: Vec3) -> bool {
        let Some(w) = self.arena.water else { return false };
        let [x0, z0, x1, z1] = w.area;
        x > x0 && x < x1 && z > z0 && z < z1
    }

    /// Whether somewhere, a head for example, is under water.
    pub fn under(&self, at: Vec3) -> bool {
        self.in_pool(at) && self.tide.is_some_and(|t| at[1] < t.level)
    }

    /// Water, and not something that stands in it.
    fn wet(&self, at: Vec3, level: f64) -> bool {
        let [x, _, z] = at;
        self.in_pool(at)
            && !self.arena.boxes.iter().skip(2).any(|b| {
                b.min[1] < level && b.max[1] > level && x > b.min[0] && x < b.max[0] && z > b.min[2] && z < b.max[2]
            })
    }

    /// A rail from there to there may go through the surface.
    pub fn shot(&self, from: Vec3, to: Vec3) -> Option<Heard> {
        let level = self.tide?.level;
        if (from[1] > level) == (to[1] > level) {
            return None;
        }
        let t = (level - from[1]) / (to[1] - from[1]);
        let at = [from[0] + (to[0] - from[0]) * t, level, from[2] + (to[2] - from[2]) * t];
        self.wet(at, level).then_some(Heard::Splash(Splash::Shot, at, 0.8))
    }

    /// A boost goes off: its blast may reach the surface.
    pub fn boost(&self, at: Vec3) -> Option<Heard> {
        let level = self.tide?.level;
        let deep = level - at[1];
        if deep < -1.5 || !self.wet(at, level) {
            return None;
        }
        let loud = (1.0 - deep.max(0.0) / 7.0).max(0.25) * if deep < 0.0 { 1.0 + deep / 1.5 } else { 1.0 };
        Some(Heard::Splash(Splash::Plume, [at[0], level, at[2]], loud))
    }

    /// Everybody who is there, once a frame. `match_ms`: the match's own clock, for the water hangs on it.
    pub fn step(&mut self, match_ms: f64, dt: f64, people: impl Iterator<Item = (Who, Vec3)>) -> Vec<Heard> {
        let mut heard = Vec::new();
        if self.arena.water.is_none() && self.arena.ways.is_empty() {
            return heard;
        }
        self.tide = self.arena.water.map(|water| water.tide.at(match_ms));
        let warns = self.tide.is_some_and(|t| t.phase == Phase::Warn);
        if warns && !std::mem::replace(&mut self.warned, warns) {
            heard.push(Heard::Alarm);
        }
        self.warned = warns;
        self.bodies.values_mut().for_each(|b| b.seen = false);
        let dt = dt.max(1.0 / 240.0);
        for (who, at) in people {
            let depth = if self.in_pool(at) { self.tide.map_or(-1.0, |t| t.level - at[1]) } else { -1.0 };
            let new = Body { at, depth, stride: 0.0, seen: true };
            let Some(was) = self.bodies.insert(who, new) else { continue };
            self.doors(was.at, at, dt, &mut heard);
            let way: Vec3 = std::array::from_fn(|i| at[i] - was.at[i]);
            if way[0].hypot(way[1]).hypot(way[2]) <= LEAP
                && let Some(tide) = self.tide
            {
                let stride = swim(&was, way, dt, [at[0], tide.level, at[2]], depth, &mut heard);
                if let Some(body) = self.bodies.get_mut(&who) {
                    body.stride = stride;
                }
            }
        }
        self.bodies.retain(|_, b| b.seen);
        for ((stirs, warned), want) in self.stirs.iter_mut().zip(&mut self.wants) {
            let want = std::mem::take(want);
            *stirs += (want - *stirs) * (1.0 - (-(if want > *stirs { 22.0 } else { 6.0 }) * dt).exp());
            if want == 0.0 && *stirs < 0.05 {
                *warned = false;
            }
        }
        heard
    }

    /// Somebody was there and is here now: through a door, or about to be.
    fn doors(&mut self, from: Vec3, to: Vec3, dt: f64, heard: &mut Vec<Heard>) {
        let ways = &self.arena.ways;
        let sill = |way: &DoorWay| {
            let [x, y, z] = way.from.at;
            [x, y + 1.4, z]
        };
        if let Some(gone) = transit(ways, from, to, 0.4) {
            let both = [Some(&gone.way), ways.get(gone.way.index ^ 1)];
            heard.extend(both.into_iter().flatten().map(|way| Heard::Door(House::Through, sill(way), 1.0)));
            return;
        }
        let (vx, vz) = ((to[0] - from[0]) / dt, (to[2] - from[2]) / dt);
        for (i, way) in ways.iter().enumerate() {
            let (door, [ox, oz]) = (&way.from, way.from.out);
            let out = door.out_of(to);
            if !(-0.2..=WARN).contains(&out) || (to[1] - door.at[1]).abs() > HEIGHT {
                continue;
            }
            let speed = -(vx * ox + vz * oz);
            let eta = out / speed;
            if speed < 3.0 || eta > WARN_TIME {
                continue;
            }
            // Will it be in the frame by then?
            let side = (to[0] + vx * eta - door.at[0]) * oz - (to[2] + vz * eta - door.at[2]) * ox;
            if side.abs() > HALF + 0.3 {
                continue;
            }
            let far = i ^ 1;
            self.wants[far] = self.wants[far].max(1.0 - 0.6 * (eta / WARN_TIME));
            if !std::mem::replace(&mut self.stirs[far].1, true) {
                heard.push(Heard::Door(House::Stir, way.carried(sill(way)), 0.6));
            }
        }
    }
}

/// What a body does in the water, and how far it has come since its last stroke.
fn swim(was: &Body, way: Vec3, dt: f64, at: Vec3, depth: f64, heard: &mut Vec<Heard>) -> f64 {
    let moved = way[0].hypot(way[2]);
    let (up, along) = (way[1] / dt, moved / dt);
    if depth > 0.0 && was.depth <= 0.0 {
        let hard = (up.min(0.0).hypot(along * 0.35) / 15.0).min(1.0);
        let what = if up < -9.0 { Splash::InBig } else { Splash::In };
        heard.push(Heard::Splash(what, at, 0.3 + hard * 0.7));
    } else if depth <= 0.0 && was.depth > 0.0 {
        heard.push(Heard::Splash(Splash::Out, at, 0.7));
    } else if depth > 0.0 && depth < 2.3 && moved > 0.0 {
        let wades = depth < 1.2;
        let stride = was.stride + moved;
        if stride <= if wades { 2.6 } else { 3.8 } {
            return stride;
        }
        let what = if wades { Splash::Wade } else { Splash::Swim };
        heard.push(Heard::Splash(what, at, 0.25 + (along / 14.0).min(1.0) * 0.45));
        return 0.0;
    }
    was.stride
}

#[cfg(test)]
mod tests {
    use super::*;
    use ig_sim::doors::{Door, door_ways};
    use ig_sim::tide::TideSpec;
    use ig_sim::water::Water;

    fn pool() -> Around {
        let tide = TideSpec { low: 0.0, high: 4.0, high_hold: 10.0, drain: 5.0, low_hold: 10.0, rise: 5.0, warn: 2.0 };
        let water = Water { area: [-10.0, -10.0, 10.0, 10.0], well: [3.0, 0.0], tide };
        Around { arena: Arena { water: Some(water), ..Arena::default() }, ..Around::default() }
    }

    /// Somebody goes this way, and what is heard of it.
    fn goes(around: &mut Around, from: Vec3, by: Vec3, steps: usize) -> Vec<Heard> {
        (0..=steps)
            .flat_map(|i| {
                let at = std::array::from_fn(|k| from[k] + by[k] * i as f64);
                around.step(0.0, 0.02, [(Who::Me, at)].into_iter())
            })
            .collect()
    }

    fn splashes(heard: &[Heard]) -> Vec<Splash> {
        heard.iter().filter_map(|h| if let Heard::Splash(what, ..) = h { Some(*what) } else { None }).collect()
    }

    #[test]
    fn a_body_in_the_water() {
        let falls = goes(&mut pool(), [0.0, 5.0, 0.0], [0.0, -0.3, 0.0], 8);
        assert_eq!(splashes(&falls), [Splash::InBig], "15 m/s down");
        let walks = goes(&mut pool(), [0.0, 4.05, 0.0], [0.1, -0.02, 0.0], 5);
        assert_eq!(splashes(&walks), [Splash::In]);
        let swims = goes(&mut pool(), [-5.0, 2.3, 0.0], [0.16, 0.0, 0.0], 60);
        assert_eq!(splashes(&swims), [Splash::Swim; 2], "9.6 m");
        let wades = goes(&mut pool(), [-5.0, 3.0, 0.0], [0.16, 0.0, 0.0], 60);
        assert_eq!(splashes(&wades), [Splash::Wade; 3]);
        let rises = goes(&mut pool(), [0.0, 3.5, 0.0], [0.0, 0.1, 0.0], 8);
        assert_eq!(splashes(&rises), [Splash::Out]);
        assert!(goes(&mut pool(), [0.0, -3.0, 0.0], [0.1, 0.0, 0.0], 50).is_empty(), "deep down nobody hears it");
        assert!(goes(&mut pool(), [11.0, 3.0, 0.0], [0.1, 0.0, 0.0], 50).is_empty(), "beside the pool");
    }

    #[test]
    fn the_tide() {
        let mut around = pool();
        let mut alarms = 0;
        for i in 0..3000 {
            let ms = f64::from(i) * 10.0;
            let heard = around.step(ms, 0.01, std::iter::empty());
            alarms += heard.iter().filter(|h| **h == Heard::Alarm).count();
            let [rises, drains] = around.rush();
            assert!(rises == 0.0 || drains == 0.0);
            assert_eq!(rises > 0.0, (25_010.0..30_000.0).contains(&ms) && ms > 25_000.0, "{ms}");
        }
        assert_eq!(alarms, 1);
        assert!(around.shot([0.0, 9.0, 0.0], [0.0, -2.0, 0.0]).is_some());
        assert!(around.shot([0.0, 9.0, 0.0], [20.0, 5.0, 0.0]).is_none());
        assert!(around.boost([0.0, -1.0, 0.0]).is_some());
    }

    #[test]
    fn a_door_stirs_once_and_then_somebody_comes_out() {
        let door = |x: f64, out: f64| Door { at: [x, 0.0, 0.0], out: [out, 0.0] };
        let ways = door_ways(&[[door(0.0, 1.0), door(50.0, -1.0)]]);
        let arena = Arena { ways, ..Arena::default() };
        let mut around = Around { arena, stirs: vec![(0.0, false); 2], wants: vec![0.0; 2], ..Around::default() };
        let mut heard = goes(&mut around, [8.0, 0.0, 0.0], [-0.2, 0.0, 0.0], 40);
        let through = around.arena.ways[0].carried([-0.2, 0.0, 0.0]);
        heard.extend(around.step(0.0, 0.02, [(Who::Me, through)].into_iter()));
        let what = |h: &Heard| if let Heard::Door(what, at, _) = h { (*what, at[0]) } else { panic!("{h:?}") };
        let heard: Vec<_> = heard.iter().map(what).collect();
        assert!(
            matches!(heard[..], [(House::Stir, a), (House::Through, b), (House::Through, c)]
            if (a - 50.0).abs() < 0.3 && b == 0.0 && c == 50.0),
            "{heard:?}"
        );
    }

    #[test]
    fn a_wall_is_what_its_face_is_made_of() {
        let kinds = [1, 2, 3, 4, 5, 0].map(|k: u32| k << 24 | 0x00ff_ffff);
        let walls = Walls(vec![([0.0, 0.0, 0.0, 4.0, 4.0, 4.0], kinds)]);
        assert_eq!(walls.stuff([4.0, 1.0, 1.0]), Stuff::Tile);
        assert_eq!(walls.stuff([0.0, 1.0, 1.0]), Stuff::Wood);
        assert_eq!(walls.stuff([1.0, 4.01, 1.0]), Stuff::Metal);
        assert_eq!(walls.stuff([1.0, 1.0, 4.0]), Stuff::Grass);
        assert_eq!(walls.stuff([9.0, 1.0, 4.0]), Stuff::Stone, "nowhere");
    }
}
