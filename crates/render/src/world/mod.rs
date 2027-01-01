//! What a map has besides its walls: water, doors that lead elsewhere, the hill, the grid where a wall
//! goes on unseen, a clock that is wrong.
//!
//! Whoever plays the match says what happens ([`Life`]); what follows from it, and when, is worked out
//! here. Without anybody who says anything the water goes by a clock of its own.

mod clock;
mod doors;
mod edge;
mod hill;
mod hill_shape;
mod kits;
mod lamps;
mod lens;
mod loops;
mod pool;
mod ripples;
mod shore;
mod splash;
mod water;

use aim_gpu::Gpu;
use ig_pack::{Map, Rgb};

use crate::world::clock::Clock;
use crate::world::doors::{Doors, Sheets};
use crate::world::edge::{Edge, Grid};
pub use crate::world::hill::HillNow;
use crate::world::hill::Hills;
use crate::world::kits::Maker;
use crate::world::pool::Pool;
use crate::world::water::Water;

/// For things that are not the building, while the eye is under water: a haze from here to there,
/// thin enough that nobody hides in it.
const UNDER: [f32; 2] = [5.0, 95.0];

/// What all maps share.
pub struct WorldKit {
    maker: Maker,
}

/// What moves in a map.
pub struct Life {
    match_ms: Option<f64>,
    /// Seconds of the last picture.
    last: Option<f32>,
    /// Our own eye, or that we have none there. Not told, it is the eye of the picture.
    eye: Option<Option<[f32; 3]>>,
    /// Seconds, of the time where one is before that in Greenwich.
    ahead: i32,
    water: Option<Water>,
    doors: Option<Sheets>,
    grid: Option<Grid>,
    clock: Option<Clock>,
    hills: Option<Hills>,
}

impl WorldKit {
    /// `layouts`: of the frame, and of a wall.
    pub fn new(gpu: &Gpu, layouts: [&wgpu::BindGroupLayout; 2], samples: u32, rich: bool) -> WorldKit {
        WorldKit { maker: Maker::new(gpu, layouts, samples, rich) }
    }

    pub fn load(&self, gpu: &Gpu, map: &Map) -> Life {
        let kits = &self.maker.kits;
        let look = &map.looks;
        let pool = Pool::new(map, !kits.rich, seed());
        let hills = !map.rules.hills.is_empty();
        Life {
            match_ms: None,
            last: None,
            eye: None,
            ahead: 0,
            water: pool.map(|pool| Water::new(gpu, kits.water(pool.look().rooms.is_some()), pool, kits.rich)),
            doors: Doors::new(map).map(|doors| Sheets::new(gpu, kits.doors(), doors)),
            grid: look.edge.as_ref().map(|look| Grid::new(gpu, kits.edge(), Edge::new(look))),
            clock: look.clock.as_ref().map(|look| Clock::new(gpu, kits.clock(), look)),
            hills: hills.then(|| Hills::new(gpu, kits.hill(), map)),
        }
    }

    /// What the walls of this map are drawn with, if not with the usual.
    pub fn walls<'a>(&'a self, life: &'a Life) -> Option<(&'a [wgpu::RenderPipeline; 3], &'a wgpu::BindGroup)> {
        let water = life.water.as_ref()?;
        Some((&self.maker.kits.water(water.rooms()).walls, &water.group))
    }

    /// What is not the building, and then everything one sees through: after the people and before what
    /// shines.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, life: &Life) {
        let kits = &self.maker.kits;
        if let Some(doors) = &life.doors {
            doors.draw(kits.doors(), pass);
        }
        if let Some(clock) = &life.clock {
            clock.draw(kits.clock(), pass);
        }
        if let Some(water) = &life.water {
            water.draw(kits.water(water.rooms()), pass);
        }
        if let Some(grid) = &life.grid {
            grid.draw(kits.edge(), pass);
        }
        if let Some(hills) = &life.hills {
            hills.draw(kits.hill(), pass);
        }
    }

    /// Over the whole picture.
    pub fn draw_lens(&self, pass: &mut wgpu::RenderPass, life: &Life) {
        if let Some(water) = &life.water {
            water.draw_lens(self.maker.kits.water(water.rooms()), pass);
        }
    }
}

/// The second of the day, so many seconds ahead of Greenwich.
fn second_of_day(ahead: i32) -> u32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    (now.map_or(0, |t| t.as_secs() as i64) + i64::from(ahead)).rem_euclid(86_400) as u32
}

/// No two matches have the same waves.
fn seed() -> u32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(7, |t| t.subsec_nanos())
}

/// What happens, told by whoever plays the match.
impl Life {
    /// Milliseconds since the match began, on the server's clock: the tide and the lamps go by it.
    pub fn clock(&mut self, match_ms: f64) {
        self.match_ms = Some(match_ms);
    }

    /// Where somebody's feet are, once a picture, while they are there.
    pub fn body(&mut self, who: u64, feet: [f64; 3], alive: bool) {
        if let Some(w) = &mut self.water {
            w.pool.body(who, feet.map(|v| v as f32), alive);
        }
        if let Some(d) = &mut self.doors {
            d.doors.body(who, feet, alive);
        }
    }

    /// A rail. Tells where it struck the surface of water, and which way it was going, x and z.
    pub fn shot(&mut self, from: [f64; 3], to: [f64; 3]) -> Option<([f32; 3], [f32; 2])> {
        let [from, to] = [from, to].map(|p| p.map(|v| v as f32));
        if let Some(g) = &mut self.grid {
            g.edge.shot(to);
        }
        self.water.as_mut()?.pool.shot(from, to)
    }

    /// Somebody boosted there.
    pub fn boost(&mut self, at: [f64; 3]) {
        if let Some(w) = &mut self.water {
            w.pool.boost(at.map(|v| v as f32));
        }
    }

    /// Our own eye, once a picture: where a wall goes on unseen, a grid shows to who is near it. Nothing:
    /// one watches somebody else, or a replay.
    pub fn own_eye(&mut self, eye: Option<[f64; 3]>) {
        self.eye = Some(eye.map(|e| e.map(|v| v as f32)));
    }

    /// How many seconds the time where one is goes before that in Greenwich, for a clock on the wall.
    pub fn local_ahead(&mut self, seconds: i32) {
        self.ahead = seconds;
    }

    /// How things stand with the hill, once a picture. Nothing: there is none in this match, or the
    /// match is over.
    pub fn hill(&mut self, hill: Option<HillNow>) {
        if let Some(h) = &mut self.hills {
            h.set(hill);
        }
    }

    /// For one picture: `seconds` as in [`crate::Scene::time`].
    pub(crate) fn step(&mut self, gpu: &Gpu, seconds: f32, eye: [f32; 3], calm: bool, aspect: f32) {
        let dt = self.last.map_or(1.0 / 60.0, |last| (seconds - last).clamp(0.0, 0.1));
        self.last = Some(seconds);
        let match_ms = self.match_ms.unwrap_or(f64::from(seconds) * 1000.0);
        if let Some(w) = &mut self.water {
            w.pool.step(dt, match_ms, eye, calm);
            w.set(gpu, match_ms, calm, aspect);
        }
        if let Some(d) = &mut self.doors {
            d.step(gpu, dt);
        }
        if let Some(g) = &mut self.grid {
            g.step(gpu, dt, self.eye.unwrap_or(Some(eye)));
        }
        if let Some(c) = &mut self.clock {
            c.set(gpu, second_of_day(self.ahead));
        }
        if let Some(h) = &self.hills {
            h.step(gpu);
        }
    }

    /// The colour of the air and how far one sees in it, when the eye is not in air.
    pub(crate) fn air(&self) -> Option<(Rgb, [f32; 2])> {
        let w = self.water.as_ref().filter(|w| w.pool.under)?;
        Some((w.pool.look().haze, UNDER))
    }
}
