//! The boxes of the range as its robots know them: fewer to test at every step, and a pit that a bot
//! cannot leave.

use ig_bots::Nav;
use ig_sim::{Aabb, Arena, Vec3};

use crate::tables::tables;

/// Made once from the map of the training range. The ground of the pit takes some milliseconds.
#[derive(Debug)]
pub struct Places {
    /// All of it, as our own body and our shots meet it.
    pub all: Vec<Aabb>,
    pub range: Vec<Aabb>,
    /// The lane of the first minute.
    pub first: Vec<Aabb>,
    pub pit: Arena,
    pub nav: Nav,
}

impl Places {
    /// `map`: `assets/maps/training.map`.
    pub fn new(map: &Arena) -> Places {
        let t = tables();
        let pit = pit(&map.boxes);
        Places {
            all: map.boxes.clone(),
            range: cut(&map.boxes, &t.range.cut),
            first: cut(&map.boxes, &t.first.zone),
            nav: Nav::new(&pit),
            pit,
        }
    }
}

/// The floor, the lid, and what reaches into the area.
fn cut(boxes: &[Aabb], area: &Aabb) -> Vec<Aabb> {
    let meets = |b: &Aabb| (0..3).all(|a| b.max[a] > area.min[a] && b.min[a] < area.max[a]);
    boxes.iter().enumerate().filter(|(i, b)| *i < 2 || meets(b)).map(|(_, b)| *b).collect()
}

/// The pit as an arena of its own: walls to the sky around the hole.
fn pit(boxes: &[Aabb]) -> Arena {
    let t = tables();
    let [x0, z0, x1, z1] = t.pit;
    let h = 14.0;
    let walls = [
        [x0 - 1.0, -1.0, z0 - 1.0, x1 + 1.0, 0.0, z1 + 1.0],
        [x0 - 1.0, h, z0 - 1.0, x1 + 1.0, h + 1.0, z1 + 1.0],
        [x0 - 1.0, 0.0, z0 - 1.0, x0, h, z1 + 1.0],
        [x1, 0.0, z0 - 1.0, x1 + 1.0, h, z1 + 1.0],
        [x0, 0.0, z0 - 1.0, x1, h, z0],
        [x0, 0.0, z1, x1, h, z1 + 1.0],
    ];
    let inner = |b: &&Aabb| b.min[0] >= x0 && b.max[0] <= x1 && b.min[2] >= z0 && b.max[2] <= z1;
    let spawns: Vec<Vec3> = t.duel.spawns.iter().map(|m| m.at).collect();
    Arena {
        id: "pit".into(),
        boxes: walls.into_iter().map(Aabb::from_six).chain(boxes.iter().skip(2).filter(inner).copied()).collect(),
        spawn: spawns[0],
        spawns,
        bounds: [x0 - 1.0, -1.0, z0 - 1.0, x1 + 1.0, h + 1.0, z1 + 1.0],
        ..Arena::default()
    }
}
