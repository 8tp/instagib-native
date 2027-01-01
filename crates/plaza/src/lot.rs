//! What of the map the Drive-in has to know: its boxes, and which of them are only there to walk on, with
//! a slope drawn over them.

use ig_sim::{Aabb, Arena, Vec3};

/// The tag of a box nobody sees.
const HIDDEN: &str = "hidden";

#[derive(Clone, Debug, Default)]
pub struct Lot {
    pub boxes: Vec<Aabb>,
    hidden: Vec<bool>,
}

impl Lot {
    pub const NONE: Lot = Lot { boxes: Vec::new(), hidden: Vec::new() };

    pub fn new(arena: &Arena) -> Lot {
        let hidden = (0..arena.boxes.len()).map(|i| arena.tags.get(i).is_some_and(|t| t == HIDDEN));
        Lot::of(arena.boxes.clone(), hidden.collect())
    }

    /// `hidden`: for each box whether nobody sees it.
    pub fn of(boxes: Vec<Aabb>, hidden: Vec<bool>) -> Lot {
        Lot { boxes, hidden }
    }

    /// With these in it, too.
    pub fn with(&self, more: &[Aabb]) -> Lot {
        let mut all = self.clone();
        all.boxes.extend_from_slice(more);
        all.hidden.resize(all.boxes.len(), false);
        all
    }

    /// Those one sees.
    pub fn shown(&self) -> impl Iterator<Item = &Aabb> {
        self.boxes.iter().zip(&self.hidden).filter(|(_, hidden)| !*hidden).map(|(b, _)| b)
    }

    /// Only what reaches so far around a place; downwards 2 m.
    pub fn near(&self, o: Vec3, [x, up, z]: Vec3) -> Lot {
        let by = |b: &Aabb| {
            b.min[0] < o[0] + x
                && b.max[0] > o[0] - x
                && b.min[1] < o[1] + up
                && b.max[1] > o[1] - 2.0
                && b.min[2] < o[2] + z
                && b.max[2] > o[2] - z
        };
        let some = self.boxes.iter().zip(&self.hidden).filter(|(b, _)| by(b));
        let (boxes, hidden) = some.map(|(b, h)| (*b, *h)).unzip();
        Lot { boxes, hidden }
    }

    /// The floor one would stand on there, at most `step` up or down. None: there is none, or something
    /// with a slope drawn over it.
    pub fn floor_at(&self, x: f64, z: f64, y: f64, step: f64) -> Option<f64> {
        let mut top = (y - step, None);
        for (b, hidden) in self.boxes.iter().zip(&self.hidden) {
            let over = x > b.min[0] && x < b.max[0] && z > b.min[2] && z < b.max[2];
            if over && b.max[1] <= y + step && b.max[1] > top.0 {
                top = (b.max[1], Some(*hidden));
            }
        }
        top.1.filter(|hidden| !hidden).map(|_| top.0)
    }
}
