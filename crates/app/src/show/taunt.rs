//! Somebody's taunt, for as long as it goes on.

use ig_sim::Vec3;

use crate::play::Who;

pub(super) struct Taunt {
    pub who: Who,
    /// Seconds.
    pub left: f32,
    /// Where they stood.
    pub began: Vec3,
}

impl Taunt {
    /// It ends with its last move, or when they go away.
    pub fn goes_on(&self, feet: Vec3, dt: f32) -> bool {
        let [x, y, z]: Vec3 = std::array::from_fn(|i| feet[i] - self.began[i]);
        self.left > dt && x.hypot(z) <= 0.6 && y <= 0.5
    }
}
