//! What a map's rules need besides its boxes, and the numbers that drawing its water and its doors
//! takes. `tools/export/rules.ts` writes both. A file from before them has neither.

use std::collections::BTreeMap;

use ig_sim::carry::{Belt, Loud};
use ig_sim::doors::{Door, DoorWay, door_ways};
use ig_sim::hill::Hill;
use ig_sim::tide::TideSpec;
use ig_sim::water::Water;
use ig_sim::{Aabb, Arena};
use serde::Deserialize;

use crate::{Map, PackError, Rgb};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Rules {
    /// What the map calls its boxes, and which of these each box is.
    pub tag_names: Vec<String>,
    pub tags: Vec<usize>,
    /// Boxes that take along whoever stands on them.
    pub belts: Vec<BeltSpec>,
    /// Pairs: in at one and out at the other.
    pub doors: Vec<[DoorSpec; 2]>,
    pub water: Option<WaterSpec>,
    /// How far steps carry on a floor of that name, against the usual one.
    pub floors: BTreeMap<String, f64>,
    pub stairs: Vec<Vec<[f64; 3]>>,
    pub duel: Option<[[f64; 3]; 2]>,
    pub look: Option<[f64; 3]>,
    pub hills: Vec<HillSpec>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct BeltSpec {
    pub index: usize,
    pub by: [f64; 2],
}

#[derive(Clone, Debug, Deserialize)]
pub struct DoorSpec {
    pub id: String,
    /// The middle of the threshold, on the floor, and the way one walks out of it.
    pub at: [f64; 3],
    pub out: [f64; 2],
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct WaterSpec {
    pub area: [f64; 4],
    pub well: [f64; 2],
    pub tide: Tide,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Tide {
    pub low: f64,
    pub high: f64,
    pub high_hold: f64,
    pub drain: f64,
    pub low_hold: f64,
    pub rise: f64,
    pub warn: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HillSpec {
    pub id: String,
    pub at: [f64; 3],
    pub size: [f64; 2],
}

/// Ways through doors a map can have, two for each pair.
pub const MOST_WAYS: usize = 16;
/// Square metres of water: whoever draws it has a grid over all of it, four cells to the metre.
const MOST_WATER: f64 = 40_000.0;

/// For whoever draws them. Nothing here is a rule.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Looks {
    pub water: Option<WaterLook>,
    pub doors: Option<DoorLook>,
    pub clock: Option<Clock>,
    #[serde(default)]
    pub edge: Option<Edge>,
}

/// Where the walls around a map go on unseen: over `from`, up to `to`, along this rectangle.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Edge {
    pub area: [f32; 4],
    pub from: f32,
    pub to: f32,
}

/// The names are those of `src/game/water/shade.ts`, whose shaders use them.
#[derive(Clone, Debug, Deserialize)]
pub struct WaterLook {
    /// What far water looks like, in light.
    pub haze: Rgb,
    /// How far the sun leans: metres sideways for each one down, along x and z.
    pub sun: [f32; 2],
    /// Half the width and half the depth of the hall, its ceiling, and how high its tiles go.
    pub hall: [f32; 4],
    pub tiled_to: Option<Tiled>,
    /// The bays of glass the sun comes through. None where there are `rooms`.
    pub roof: Option<Roof>,
    pub rooms: Option<Rooms>,
    /// How much of what is behind it the surface hides at most, and how strongly it mirrors.
    pub cover: f32,
    pub mirror: f32,
    /// The same of its foam, from above and from below.
    pub foam: [f32; 2],
    pub wave: Wave,
    pub net: Net,
    pub shore: Shore,
}

impl WaterLook {
    /// Nothing that something else is divided by is nothing.
    pub(crate) fn is_sound(&self) -> bool {
        let (w, n, s) = (&self.wave, &self.net, &self.shore);
        let some = [w.tile, w.seconds, n.tile, s.dist, s.top, self.roof.as_ref().map_or(1.0, |r| r.pane)];
        let rest = [w.height, w.slope, n.range, self.cover, self.mirror].into_iter().chain(self.hall);
        some.iter().all(|v| v.is_finite() && *v > 0.0) && rest.chain(self.sun).chain(self.foam).all(f32::is_finite)
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Tiled {
    pub y: f32,
    pub color: Rgb,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Roof {
    pub y: f32,
    /// The middle of each bay along z, and half its width.
    pub bays: Vec<f32>,
    pub half: f32,
    /// Half the length of them all, and of one pane.
    pub x: f32,
    pub pane: f32,
}

/// Low tiled rooms under a floor with holes in it.
#[derive(Clone, Debug, Deserialize)]
pub struct Rooms {
    /// The lower ceiling, the floor above it and the ceiling of that.
    pub y: [f32; 3],
    /// The large hole, x and z from and to.
    pub pit: [f32; 4],
    /// Where the carpet is wet: x, z and how far around.
    pub damp: [f32; 3],
    /// Lamps that go out together: the middle and half the size.
    pub blocks: Vec<[f32; 4]>,
    /// The one that never quite works.
    pub buzz: [f32; 3],
}

/// The loop of ripples: metres to its repeat, their height and slope, seconds to its repeat.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Wave {
    pub tile: f32,
    pub height: f32,
    pub slope: f32,
    pub seconds: f32,
}

/// The light the ripples gather on the tiles.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Net {
    pub tile: f32,
    pub range: f32,
}

/// How far from a wall foam begins, and how high a bottom is told apart.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Shore {
    pub dist: f32,
    pub top: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DoorLook {
    pub half: f32,
    pub height: f32,
    /// How deep the recess is, and how far in the black sheet hangs.
    pub depth: f32,
    pub black: f32,
    /// The light of the room each way leads to, in the order of `Arena::ways`.
    pub glow: Vec<Rgb>,
}

/// A clock on the wall that runs backwards.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Clock {
    pub at: [f32; 3],
    pub out: [f32; 3],
    pub r: f32,
}

impl Map {
    /// Everything of it the rules ask about. The file has to have been checked.
    pub fn arena(&self) -> Arena {
        let r = &self.rules;
        let boxes: Vec<Aabb> = self.boxes.iter().map(|b| Aabb::from_six(*b)).collect();
        let tags: Vec<String> = r.tags.iter().map(|t| r.tag_names[*t].clone()).collect();
        let loud = (!r.floors.is_empty()).then(|| Loud {
            boxes: tags.iter().map(|t| r.floors.get(t).copied().unwrap_or(1.0)).collect(),
            most: r.floors.values().copied().fold(1.0, f64::max),
        });
        Arena {
            id: self.id.clone(),
            boxes,
            tags,
            belts: r.belts.iter().map(|b| Belt { index: b.index, by: b.by }).collect(),
            ways: r.ways(),
            water: r.water.map(|w| {
                let Tide { low, high, high_hold, drain, low_hold, rise, warn } = w.tide;
                Water {
                    area: w.area,
                    well: w.well,
                    tide: TideSpec { low, high, high_hold, drain, low_hold, rise, warn },
                }
            }),
            loud,
            stairs: r.stairs.clone(),
            spawn: self.spawn,
            spawns: self.spawns.clone(),
            facing: Vec::new(),
            duel: r.duel,
            bounds: self.bounds,
            look: r.look,
            hills: r.hills.iter().map(|h| Hill { id: h.id.clone(), at: h.at, size: h.size }).collect(),
        }
        .face()
    }
}

impl Rules {
    /// Every way through its doors.
    pub fn ways(&self) -> Vec<DoorWay> {
        let doors = self.doors.iter().map(|d| d.each_ref().map(|d| Door { at: d.at, out: d.out }));
        door_ways(&doors.collect::<Vec<_>>())
    }

    /// Whether it fits a map of so many boxes.
    pub(crate) fn check(&self, boxes: usize) -> Result<(), PackError> {
        let fail = |what: &str| Err(PackError(what.to_owned()));
        let finite = |v: &[f64]| v.iter().all(|v| v.is_finite());
        let near = crate::check::near;
        if !self.tags.is_empty() && self.tags.len() != boxes || self.tags.iter().any(|t| *t >= self.tag_names.len()) {
            return fail("names for other boxes");
        }
        if !self.floors.values().all(|v| v.is_finite()) || !self.floors.is_empty() && self.tags.is_empty() {
            return fail("floors that are not there");
        }
        if self.belts.iter().any(|b| b.index >= boxes || !finite(&b.by)) {
            return fail("a belt that is not there");
        }
        let axis = |out: [f64; 2]| matches!(out.map(f64::abs), [0.0, 1.0] | [1.0, 0.0]);
        if self.doors.iter().flatten().any(|d| !near(&d.at) || !axis(d.out)) {
            return fail("a door to nowhere");
        }
        if let Some(WaterSpec { area, well, tide }) = self.water {
            let [x0, z0, x1, z1] = area;
            let Tide { low, high, high_hold, drain, low_hold, rise, warn } = tide;
            // Still water has one phase and no others.
            let parts = [high_hold, drain, low_hold - warn, rise, warn];
            let whole = near(&area) && near(&well) && finite(&parts) && near(&[low, high]);
            let runs = high_hold + drain + low_hold + rise > 0.0 && parts.iter().all(|s| *s >= 0.0);
            // At least one cell of the widest grid, which is a metre.
            let small = x1 - x0 < 1.0 || z1 - z0 < 1.0 || (x1 - x0) * (z1 - z0) > MOST_WATER;
            if !whole || !runs || small || low > high {
                return fail("water that runs nowhere");
            }
        }
        let places = self.stairs.iter().flatten().chain(self.duel.iter().flatten()).chain(&self.look);
        let hills = self.hills.iter();
        if !places.into_iter().all(|p| near(p)) || !hills.into_iter().all(|h| near(&h.at) && near(&h.size)) {
            return fail("a place that is nowhere");
        }
        Ok(())
    }
}
