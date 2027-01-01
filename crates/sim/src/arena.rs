//! Everything of a map the rules ask about: what one bumps into, and the water, the doors, the belts
//! and the hills of the few maps that have them. `ig_pack::Map::arena` makes one from a map's file.

use crate::boxes::{Aabb, Vec3};
use crate::carry::{Belt, Loud};
use crate::doors::DoorWay;
use crate::hill::Hill;
use crate::maths::{atan2, hypot, hypot3};
use crate::spawns::spawn_yaw;
use crate::water::{Pool, Water};

#[derive(Clone, Debug, Default)]
pub struct Arena {
    pub id: String,
    pub boxes: Vec<Aabb>,
    /// What the map calls each box, mostly nothing: `grate`, `carpet` … Empty: no box has a name.
    pub tags: Vec<String>,
    pub belts: Vec<Belt>,
    pub ways: Vec<DoorWay>,
    pub water: Option<Water>,
    /// Floors that carry steps further than usual, or less far.
    pub loud: Option<Loud>,
    /// Lines the bots can walk that their own map of the ground cannot find: stairs whose treads are
    /// too short to stand on.
    pub stairs: Vec<Vec<Vec3>>,
    pub spawn: Vec3,
    pub spawns: Vec<Vec3>,
    /// Which way one looks at each of them, from [`Arena::face`]. Empty: nobody has asked yet.
    pub facing: Vec<f64>,
    /// Where the two players of a duel begin.
    pub duel: Option<[Vec3; 2]>,
    /// The corners of the map, smallest and largest.
    pub bounds: [f64; 6],
    /// What everybody looks at on arriving, in the Drive-in.
    pub look: Option<Vec3>,
    pub hills: Vec<Hill>,
}

/// What a body is on and in during one tick.
#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    pub boxes: &'a [Aabb],
    pub belts: &'a [Belt],
    pub ways: &'a [DoorWay],
    pub pool: Option<Pool>,
}

impl<'a> Ground<'a> {
    /// Nothing but boxes, as most maps are.
    pub fn plain(boxes: &'a [Aabb]) -> Ground<'a> {
        Ground { boxes, belts: &[], ways: &[], pool: None }
    }
}

impl Arena {
    /// `match_ms`: milliseconds since the match went live, on the server's clock online. The tide
    /// hangs on it and nothing else does.
    pub fn ground(&self, match_ms: f64) -> Ground<'_> {
        Ground { boxes: &self.boxes, belts: &self.belts, ways: &self.ways, pool: self.pool(match_ms) }
    }

    pub fn pool(&self, match_ms: f64) -> Option<Pool> {
        self.water.map(|w| w.pool(match_ms))
    }

    /// Finds out which way one looks at every spawn. It takes hundreds of rays for each, so it is done
    /// while the map is loaded.
    pub fn face(mut self) -> Arena {
        self.facing = self.spawns.iter().map(|s| spawn_yaw(*s, self.bounds, &self.boxes)).collect();
        self
    }

    /// Which way whoever comes back at (or within a step of) a spawn looks.
    pub fn spawn_yaw(&self, at: Vec3) -> f64 {
        if let Some(show) = self.look {
            return atan2(at[0] - show[0], at[2] - show[2]);
        }
        let (mut best, mut near) = (None, 4.0);
        for (i, s) in self.spawns.iter().enumerate() {
            let d = hypot(s[0] - at[0], s[2] - at[2]) + (s[1] - at[1]).abs();
            if d < near {
                (best, near) = (Some(i), d);
            }
        }
        let known = best.and_then(|i| self.facing.get(i).copied());
        known.unwrap_or_else(|| spawn_yaw(best.map_or(at, |i| self.spawns[i]), self.bounds, &self.boxes))
    }

    /// `src/game/duel-starts.ts`: the start for the next player of a duel, either for the first and the
    /// far one for the second. None: the map names none, or a third body is about; an ordinary spawn
    /// then. `roll`: 0 to 1.
    pub fn duel_start(&self, others: &[Vec3], roll: f64) -> Option<Vec3> {
        let [a, b] = self.duel?;
        let far = |s: Vec3, o: Vec3| (s[0] - o[0]) * (s[0] - o[0]) + (s[2] - o[2]) * (s[2] - o[2]);
        match others {
            [] => Some(if roll < 0.5 { a } else { b }),
            [o] => Some(if far(a, *o) >= far(b, *o) { a } else { b }),
            _ => None,
        }
    }

    /// Fell out of the map, or is nowhere at all.
    pub fn lost(&self, p: Vec3) -> bool {
        let [x0, y0, z0, x1, _, z1] = self.bounds;
        !hypot3(p[0], p[1], p[2]).is_finite()
            || p[1] < y0 - 6.0
            || p[0] < x0 - 4.0
            || p[0] > x1 + 4.0
            || p[2] < z0 - 4.0
            || p[2] > z1 + 4.0
    }
}
