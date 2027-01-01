//! `src/game/water/view.ts`: the pool as one sees it. Its height follows from the match clock; what
//! bodies, rails and boosts do near it becomes ripples and splashes. It reads the match and never
//! changes it: how one swims and what is hit knows nothing of this.

use ig_pack::{Map, WaterLook, WaterSpec};
use ig_sim::Aabb;
use ig_sim::tide::{Phase, Tide, TideSpec};

use crate::world::Detail;
use crate::world::lens::Lens;
use crate::world::loops::Dice;
use crate::world::ripples::Ripples;
use crate::world::shore::{Grid, Shore, Shores};
use crate::world::splash::{Burst, Splashes};

/// The wet band on the walls: so many heights, all of them told anew so many times a second.
pub const WET_ROWS: usize = 48;
const WET_A_SECOND: f32 = 5.0;
/// Further between two pictures nobody swims.
const LEAP: f32 = 4.0;
/// The level moves this fast at most, in metres a second.
const RUSH: f64 = 0.32;

struct Body {
    id: u64,
    at: [f32; 3],
    /// Below 0 it is out of the water.
    depth: f32,
    told: f32,
    seen: u64,
    /// Metres since its last wake.
    travel: f32,
}

pub struct Pool {
    low: bool,
    spec: WaterSpec,
    clock: TideSpec,
    look: WaterLook,
    /// What may stand in the water.
    walls: Vec<Aabb>,
    shores: Shores,
    shore: Option<usize>,
    pub shore_changed: bool,
    pub ripples: Ripples,
    pub splashes: Splashes,
    pub lens: Lens,
    /// Seconds since each height was under water, four to one.
    pub wet: [u8; WET_ROWS],
    wet_due: f32,
    wet_next: usize,
    bodies: Vec<Body>,
    dice: Dice,
    frames: u64,
    /// Seconds of the last picture.
    took: f32,
    pub tide: Tide,
    pub seconds: f32,
    /// How bright the amber lights of the pumps are, and how hard the water moves: 0 to 1.
    pub warn: f32,
    pub rush: f32,
    /// The eye is under the surface.
    pub under: bool,
    lap: f32,
}

impl Pool {
    /// `seed`: no two matches ripple the same.
    pub fn new(map: &Map, detail: Detail, seed: u32) -> Option<Pool> {
        let low = detail != Detail::Rich;
        let (spec, look) = (map.rules.water?, map.looks.water.clone()?);
        let arena = map.arena();
        let clock = arena.water?.tide;
        let grid = Grid::over(&spec, if low { 0.5 } else { 0.25 });
        let [x0, z0, x1, z1] = spec.area;
        let inside = |b: &Aabb| b.max[0] > x0 && b.min[0] < x1 && b.max[2] > z0 && b.min[2] < z1;
        let mut dice = Dice(seed);
        Some(Pool {
            low,
            shores: Shores::new(&arena.boxes, &spec, &grid, &look.shore),
            // The first two are the floor and the ceiling.
            walls: arena.boxes.iter().skip(2).copied().filter(inside).collect(),
            spec,
            clock,
            look,
            shore: None,
            shore_changed: false,
            ripples: Ripples::new(grid, if low { 1.0 / 30.0 } else { 1.0 / 60.0 }),
            splashes: Splashes::new(if low { 90 } else { 360 }),
            lens: Lens::new(detail == Detail::Plain),
            wet: [0; WET_ROWS],
            wet_due: WET_ROWS as f32,
            wet_next: 0,
            bodies: Vec::with_capacity(16),
            seconds: dice.one() * 500.0,
            dice,
            frames: 0,
            took: 0.0,
            tide: clock.at(0.0),
            warn: 0.0,
            rush: 0.0,
            under: false,
            lap: 0.0,
        })
    }

    pub fn look(&self) -> &WaterLook {
        &self.look
    }

    pub fn grid(&self) -> Grid {
        Grid::over(&self.spec, if self.low { 0.5 } else { 0.25 })
    }

    pub fn area(&self) -> [f32; 4] {
        self.spec.area.map(|v| v as f32)
    }

    /// The lowest height of the wet band, and how high it is.
    pub fn band(&self) -> [f32; 2] {
        let low = self.clock.low as f32 - 0.2;
        [low, self.clock.high as f32 + 0.4 - low]
    }

    pub fn shore(&self) -> Option<&Shore> {
        self.shore.map(|i| self.shores.get(i))
    }

    fn level(&self) -> f32 {
        self.tide.level as f32
    }

    fn within(&self, x: f32, z: f32) -> bool {
        let [x0, z0, x1, z1] = self.area();
        x > x0 && x < x1 && z > z0 && z < z1
    }

    /// Water, and not something that stands in it.
    fn open(&self, x: f32, z: f32) -> bool {
        let at = [f64::from(x), self.tide.level, f64::from(z)];
        self.within(x, z) && !self.walls.iter().any(|b| (0..3).all(|i| at[i] > b.min[i] && at[i] < b.max[i]))
    }

    fn few(&self, low: usize, high: usize) -> usize {
        if self.low { low } else { high }
    }

    /// A rail from there to there. Tells where it went through the surface, and which way.
    pub fn shot(&mut self, from: [f32; 3], to: [f32; 3]) -> Option<([f32; 3], [f32; 2])> {
        let level = self.level();
        if (from[1] > level) == (to[1] > level) {
            return None;
        }
        let way: [f32; 3] = std::array::from_fn(|i| to[i] - from[i]);
        let t = (level - from[1]) / way[1];
        let (x, z) = (from[0] + way[0] * t, from[2] + way[2] * t);
        if !self.open(x, z) {
            return None;
        }
        // A thin column where it goes in, thrown on the way it was going, and a crown.
        let len = way[0].hypot(way[1]).hypot(way[2]).max(1e-3);
        let on = [way[0] / len, way[2] / len];
        let with = on.map(|v| v * 1.8);
        self.ripples.push([x, z], 1.0, -8.0, 0.75);
        let column = Burst { count: self.few(8, 24), up: 7.6, out: 0.45, spread: 0.08, with };
        let crown = Burst { count: self.few(6, 22), up: 3.6, out: 2.1, spread: 0.2, with: with.map(|v| v * 0.5) };
        for burst in [column, crown] {
            self.splashes.burst(&mut self.dice, [x, level, z], burst);
        }
        self.splashes.add([x, level + 0.2, z], [with[0] * 0.3, 2.6, with[1] * 0.3], 0.5, 0.55, true);
        Some(([x, level, z], on))
    }

    /// Somebody's boost goes off: its blast reaches the surface as a plume.
    pub fn boost(&mut self, [x, y, z]: [f32; 3]) {
        let level = self.level();
        let deep = level - y;
        if deep < -1.5 || !self.open(x, z) {
            return;
        }
        let k = (1.0 - deep.max(0.0) / 7.0).max(0.25) * if deep < 0.0 { 1.0 + deep / 1.5 } else { 1.0 };
        self.ripples.push([x, z], 1.5, 11.0 * k, 0.95);
        let plume = Burst { count: self.few(22, 90), up: 9.5 * k, out: 2.4, spread: 0.7, with: [0.0; 2] };
        self.splashes.burst(&mut self.dice, [x, level, z], plume);
        for _ in 0..self.few(3, 9) {
            let mut side = |wide: f32| (self.dice.one() - 0.5) * wide;
            let at = [x + side(0.9), level + 0.2, z + side(0.9)];
            let speed = [side(1.6), (6.0 + side(4.0)) * k, side(1.6)];
            let (size, seconds) = (0.5 + side(0.3), 0.9 + side(0.4));
            self.splashes.add(at, speed, size, seconds, true);
        }
    }

    /// Where somebody is, once a picture. Who is not told of any more is forgotten.
    pub fn body(&mut self, id: u64, at: [f32; 3], alive: bool) {
        let [x, y, z] = at;
        let depth = if self.within(x, z) { self.level() - y } else { -1.0 };
        let Some(i) = self.bodies.iter().position(|b| b.id == id) else {
            if alive {
                self.bodies.push(Body { id, at, depth, told: self.seconds, seen: self.frames, travel: 0.0 });
            }
            return;
        };
        let b = &mut self.bodies[i];
        let way: [f32; 3] = std::array::from_fn(|i| at[i] - b.at[i]);
        b.seen = self.frames;
        if !alive {
            self.bodies.swap_remove(i);
            return;
        }
        if way[0].hypot(way[1]).hypot(way[2]) > LEAP {
            (b.at, b.depth, b.told, b.travel) = (at, depth, self.seconds, 0.0);
            return;
        }
        // Whoever moves in steps of the simulation stands still in between: that is no slow swimmer. But the tide
        // may come and go over one who stands.
        if way == [0.0; 3] && (depth > 0.0) == (b.depth > 0.0) {
            return;
        }
        // Since the last step, and not since they stood still before it.
        let dt = (self.seconds - b.told).clamp(1.0 / 240.0, self.took.max(1.0 / 60.0));
        let was = std::mem::replace(&mut b.depth, depth);
        (b.at, b.told) = (at, self.seconds);
        let moved = way[0].hypot(way[2]);
        let (up, along) = (way[1] / dt, moved / dt);
        let with = |k: f32| [way[0] / dt * k, way[2] / dt * k];
        let surface = [x, self.tide.level as f32, z];
        if depth > 0.0 && was <= 0.0 {
            let hard = (up.min(0.0).hypot(along * 0.35) / 15.0).min(1.0);
            self.ripples.push([x, z], 0.5 + hard * 0.7, -4.0 - hard * 12.0, 0.35 + hard * 0.65);
            let count = (self.few(14, 50) as f32 * (0.25 + hard)).round() as usize;
            let burst = Burst { count, up: 2.5 + hard * 5.0, out: 1.0 + hard * 1.6, spread: 0.35, with: with(0.3) };
            self.splashes.burst(&mut self.dice, surface, burst);
            for _ in 0..if hard > 0.35 { self.few(1, 4) } else { 0 } {
                let speed = [(self.dice.one() - 0.5) * 2.0, 2.0 + hard * 3.0, (self.dice.one() - 0.5) * 2.0];
                self.splashes.add([x, surface[1] + 0.2, z], speed, 0.3 + hard * 0.3, 0.6, true);
            }
        } else if depth <= 0.0 && was > 0.0 {
            self.ripples.push([x - way[0], z - way[2]], 0.6, 5.0, 0.4);
            let count = self.few(6, 20);
            let burst = Burst { count, up: 2.2 + up.max(0.0) * 0.25, out: 0.7, spread: 0.3, with: with(0.35) };
            self.splashes.burst(&mut self.dice, surface, burst);
        } else if depth > 0.0 && depth < 2.3 && moved > 0.0 {
            // A wake, denser the faster one goes.
            let skims = along > 11.0 && depth < 0.9;
            b.travel += moved;
            if b.travel <= if skims { 0.35 } else { 0.5 } {
                return;
            }
            b.travel = 0.0;
            let k = (along / 14.0).min(1.0) * if depth < 2.0 { 1.0 } else { 0.35 };
            self.ripples.push([x, z], 0.55, -3.4 * k, 0.24 * k + if skims { 0.4 } else { 0.0 });
            let burst = if skims {
                Burst { count: self.few(3, 9), up: 2.6, out: 1.6, spread: 0.25, with: with(0.4) }
            } else if self.dice.one() < 0.3 {
                Burst { count: 2, up: 1.5, out: 0.6, spread: 0.3, with: with(0.3) }
            } else {
                return;
            };
            self.splashes.burst(&mut self.dice, surface, burst);
        }
    }

    /// As much later, for an eye there.
    pub fn step(&mut self, dt: f32, match_ms: f64, eye: [f32; 3], calm: bool) {
        self.frames += 1;
        self.took = dt;
        self.seconds = (self.seconds + dt) % 3000.0;
        self.tide = self.clock.at(match_ms);
        let level = self.level();
        let shore = self.shores.index(level);
        if self.shore != Some(shore) {
            self.shore = Some(shore);
            self.ripples.walls(&self.shores.get(shore).solid);
            self.shore_changed = true;
        }
        self.dry(dt, match_ms);

        // Amber light before the tide rises and while it does.
        let (phase, t) = (self.tide.phase, self.tide.t as f32);
        let amber = match phase {
            Phase::Warn => 0.55 + 0.45 * (t * std::f32::consts::PI * 9.0).sin(),
            Phase::Rise => (0.6 - t * 0.8).max(0.0),
            _ => 0.0,
        };
        self.warn += (amber - self.warn) * (1.0 - (-7.0 * dt).exp());
        self.rush = (self.tide.rate.abs() / RUSH).min(1.0) as f32;

        self.lap -= dt;
        if self.lap <= 0.0 {
            self.lap = if self.low { 0.5 } else { 0.22 };
            self.lap(level);
        }
        let ripples = &mut self.ripples;
        self.splashes.step(dt, level, |at| ripples.push(at, 0.3, -1.4, 0.12));
        ripples.step(dt);
        // (A second, at the web game's sixty pictures in one.)
        let long = (1.0 / dt.max(1e-3)) as u64;
        self.bodies.retain(|b| self.frames - b.seen <= long.max(60));
        self.under = self.within(eye[0], eye[2]) && eye[1] < level;
        self.lens.step(dt, self.under, calm, &mut self.dice);
    }

    /// Small laps, so that the pool never lies still; more of them while the level moves.
    fn lap(&mut self, level: f32) {
        let [x0, z0, x1, z1] = self.area();
        let well = self.spec.well.map(|v| v as f32);
        let (rate, rush) = (self.tide.rate, self.rush);
        let dice = &mut self.dice;
        let mut from = |a: f32, b: f32| a + dice.one() * (b - a);
        let at = [from(x0, x1), from(z0, z1)];
        let (radius, kick) = (from(0.9, 1.9), from(-0.5, 0.5) * (1.1 + rush * 3.0));
        self.ripples.push(at, radius, kick, rush * 0.12);
        // The pumps push up through the middle of the well, and the drain pulls down.
        if rate > 0.0 {
            let up = [well[0] + from(-0.9, 0.9), well[1] + from(-0.9, 0.9)];
            self.ripples.push(up, 1.5, 8.0 * rush, 0.28 * rush);
            let at = [well[0] + from(-0.6, 0.6), level, well[1] + from(-0.6, 0.6)];
            let count = self.few(2, 6);
            let burst = Burst { count, up: 2.2 * rush, out: 0.9, spread: 0.4, with: [0.0; 2] };
            self.splashes.burst(&mut self.dice, at, burst);
        } else if rate < 0.0 {
            let (sin, cos) = (self.seconds * 3.0).sin_cos();
            self.ripples.push([well[0] + cos * 0.5, well[1] + sin * 0.5], 1.2, -7.0 * rush, 0.3 * rush);
        }
    }

    /// How long ago each height was under water, a few heights a picture: looking back takes time.
    fn dry(&mut self, dt: f32, match_ms: f64) {
        let [low, high] = self.band();
        self.wet_due = (self.wet_due + dt * WET_A_SECOND * WET_ROWS as f32).min(WET_ROWS as f32);
        while self.wet_due >= 1.0 {
            self.wet_due -= 1.0;
            let i = self.wet_next;
            self.wet_next = (i + 1) % WET_ROWS;
            let y = low + (i as f32 + 0.5) / WET_ROWS as f32 * high;
            self.wet[i] = (self.clock.since_wet(match_ms, f64::from(y), 60.0) / 60.0 * 255.0) as u8;
        }
    }
}
