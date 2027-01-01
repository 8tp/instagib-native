//! One of the two of a battle: where they stand, their wheel, and what they have won so far.

use ig_render::plaza::Kind;

use super::apart;
use super::case::Case;
use super::ring::{Reel, Sight};
use crate::wire::SeenDrop;
use crate::world::fly::Flyer;
use crate::world::space::{Spring, V3};
use crate::world::star::{Light, Star};

/// Of the ring around somebody, at most.
pub(super) const RADIUS: f32 = 1.35;
/// The thing: how high, how large, and that much of the radius before them, out of its card, towards us.
pub(super) const HERO: [f32; 3] = [2.16, 0.86, 1.25];

pub(super) fn rank(d: &SeenDrop) -> u8 {
    d.tier as u8
}

pub(super) struct Thing {
    pub(super) fly: Flyer,
    pub(super) drop: SeenDrop,
    /// Of which round.
    pub(super) n: u32,
    /// It has left its card; it is over a head, not before one.
    pub(super) out: bool,
    pub(super) over: bool,
}

pub(super) struct Half {
    pub(super) things: Vec<Thing>,
    pub(super) star: Star,
    pub(super) light: Light,
    pub(super) sight: Sight,
    pub(super) reel: Reel,
    /// Theirs: the feet, and where the case is, on the floor.
    pub(super) head: Option<V3>,
    pub(super) spot: V3,
    /// Where the cards come from: its case.
    pub(super) from: V3,
    pub(super) case: Option<Case>,
    /// The round whose thing is before them.
    pub(super) hero: Option<u32>,
    /// The round whose ring is on, or was last; that it stands; and where it was in the last picture.
    pub(super) spins: Option<u32>,
    pub(super) stopped: bool,
    pub(super) was: f64,
    pub(super) sum: Option<i64>,
    pub(super) said: String,
    pub(super) bump: Spring,
}

impl Half {
    pub(super) fn new(kind: &Kind) -> Half {
        Half {
            things: Vec::new(),
            star: Star::default(),
            light: Light::default(),
            sight: Sight::default(),
            reel: Reel::new(kind, RADIUS),
            head: None,
            spot: [0.0; 3],
            from: [0.0; 3],
            case: None,
            hero: None,
            spins: None,
            stopped: false,
            was: 0.0,
            sum: None,
            said: String::new(),
            bump: Spring::new(1.0, 4.0, 0.4),
        }
    }

    pub(super) fn feet(&self) -> V3 {
        self.head.unwrap_or_default()
    }

    /// Where a thing floats before its owner.
    pub(super) fn before(&self, eye: V3) -> V3 {
        let [high, _, out] = HERO;
        let (far, head) = (self.reel.radius * out, self.feet());
        let k = far / (far + 1.0).max(apart(eye, head));
        let up = head[1] + high + (eye[1] - head[1] - high) * k;
        [head[0] + self.reel.yaw.sin() * far, up, head[2] + self.reel.yaw.cos() * far]
    }

    /// From there over the head.
    pub(super) fn lift(&mut self) {
        let Some(hero) = self.hero.take() else { return };
        for t in self.things.iter_mut().filter(|t| t.n == hero) {
            t.over = true;
            t.fly.go(0.55, 0.3, 0.0);
        }
        self.star.hide();
        self.light.hide();
    }

    pub(super) fn hide(&mut self) {
        self.star.hide();
        self.light.hide();
        self.sight.show(false);
        self.reel.hide();
    }
}
