//! What one walks on, and which room one is in: on most maps the same everywhere, on some not.
//! `src/game/sfx/floor-ears.ts` and `rooms.ts`.

use ig_pack::RoomShape;
use serde::Deserialize;

/// A floor is looked for so far below; for how far a step carries, only so far.
const DROP: f32 = 2.5;
const REACH_DROP: f32 = 0.6;
/// Seconds somebody has to be in a room before it sounds like it, for doorways.
const DWELL: f64 = 0.25;

/// The sounds of one map.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Place {
    /// The floors by the names of their sounds. The first is where nothing else is said.
    pub grounds: Vec<String>,
    /// What is heard when nothing happens.
    pub bed: String,
    /// Recordings that only this map needs.
    pub set: Option<String>,
    /// x and z from, x and z to, its top, which ground it is, and how far a step on it carries.
    floors: Vec<[f32; 7]>,
    pub rooms: Option<Rooms>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Rooms {
    /// Where walls cut the map along x, z and y, and the room between each of them.
    cuts: [Vec<f32>; 3],
    which: Vec<usize>,
    list: Vec<Room>,
    /// The second echo: of the rooms further down.
    pub far: RoomShape,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Room {
    ground: usize,
    pub bed: String,
    /// How much of the second echo is heard here instead of the first.
    pub far: f32,
}

impl Rooms {
    fn at(&self, [x, y, z]: [f32; 3]) -> usize {
        let [a, b, c]: [usize; 3] =
            std::array::from_fn(|i| self.cuts[i].iter().filter(|cut| [x, z, y][i] >= **cut).count());
        let many = |i: usize| self.cuts[i].len() + 1;
        self.which.get((a * many(1) + b) * many(2) + c).copied().unwrap_or(0)
    }

    pub fn room(&self, nth: usize) -> Option<&Room> {
        self.list.get(nth)
    }
}

impl Place {
    fn under(&self, [x, y, z]: [f32; 3], drop: f32) -> Option<&[f32; 7]> {
        let here =
            |f: &&[f32; 7]| f[0] <= x && x <= f[2] && f[1] <= z && z <= f[3] && f[4] <= y + 0.1 && f[4] >= y - drop;
        // Of two at the same height the first.
        self.floors.iter().filter(here).fold(None, |best: Option<&[f32; 7]>, f| match best {
            Some(b) if b[4] >= f[4] => best,
            _ => Some(f),
        })
    }

    /// Which of the grounds is under somebody there.
    pub fn ground(&self, at: [f32; 3]) -> usize {
        match &self.rooms {
            Some(rooms) => rooms.list.get(rooms.at(at)).map_or(0, |r| r.ground),
            None => self.under(at, DROP).map_or(0, |f| f[5] as usize),
        }
    }

    /// How far a step made there carries, 1 being the usual.
    pub fn reach(&self, at: [f32; 3]) -> f32 {
        self.under(at, REACH_DROP).map_or(1.0, |f| f[6])
    }
}

/// The room we are in, by the map's own number for it.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Inside {
    now: Option<usize>,
    next: usize,
    since: f64,
}

impl Inside {
    /// Some: we are in another room from now on.
    pub fn step(&mut self, rooms: &Rooms, at: [f32; 3], now: f64) -> Option<usize> {
        let here = rooms.at(at);
        if here != self.next {
            (self.next, self.since) = (here, now);
        }
        if self.now == Some(here) || self.now.is_some() && now - self.since < DWELL {
            return None;
        }
        self.now = Some(here);
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_highest_floor_that_is_not_above_the_feet() {
        let floors = vec![
            [-10.0, -10.0, 10.0, 10.0, 0.0, 1.0, 2.0],
            [0.0, 0.0, 5.0, 5.0, 3.0, 2.0, 1.0],
            [0.0, 0.0, 5.0, 5.0, 3.0, 3.0, 1.0],
        ];
        let place = Place { floors, ..Place::default() };
        assert_eq!(place.ground([1.0, 3.0, 1.0]), 2, "of two the first");
        assert_eq!(place.ground([1.0, 2.0, 1.0]), 1, "that one is over the head");
        assert_eq!(place.ground([1.0, 5.4, 1.0]), 2, "somebody jumps");
        assert_eq!(place.ground([-1.0, 2.6, 1.0]), 0, "nothing near enough");
        assert_eq!((place.reach([-1.0, 0.0, 1.0]), place.reach([-1.0, 1.0, 1.0])), (2.0, 1.0));
    }

    #[test]
    fn a_doorway_is_no_room() {
        let room = |far: f32| Room { ground: 0, bed: String::new(), far };
        let rooms = Rooms {
            cuts: [vec![0.0], vec![], vec![]],
            which: vec![0, 1],
            list: vec![room(0.0), room(1.0)],
            far: RoomShape { seconds: 1.0, predelay: 0.0, damp: 0.0, wet: 0.1 },
        };
        let mut inside = Inside::default();
        let mut at = |x: f32, now: f64| inside.step(&rooms, [x, 1.0, 1.0], now);
        assert_eq!(at(-1.0, 0.0), Some(0), "the first at once");
        assert_eq!([at(1.0, 1.0), at(1.0, 1.2), at(-1.0, 1.3), at(1.0, 1.4)], [None; 4], "only passing");
        assert_eq!(at(1.0, 1.7), Some(1));
        assert_eq!(at(1.0, 1.8), None);
    }
}
