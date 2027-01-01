//! Short, and different for each thing, so that you feel a hit without looking: `src/pad/rumble.ts`.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    Shot,
    Dash,
    Boost,
    Hit,
    Kill,
    Hurt,
}

/// What the motors are told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    pub ms: u32,
    /// The heavy motor and the light one, 0 to 1.
    pub heavy: f32,
    pub light: f32,
}

impl Feel {
    /// Milliseconds, the heavy motor, the light one, and what goes before what.
    fn all(self) -> (u32, f32, f32, u8) {
        match self {
            Feel::Shot => (55, 0.18, 0.4, 1),
            Feel::Dash => (70, 0.12, 0.3, 0),
            Feel::Boost => (90, 0.35, 0.25, 1),
            Feel::Hit => (70, 0.3, 0.6, 2),
            Feel::Kill => (150, 0.55, 0.7, 3),
            Feel::Hurt => (260, 0.8, 0.45, 4),
        }
    }
}

/// A bigger one is never cut off by a smaller one.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rumble {
    until: f64,
    rank: u8,
}

impl Rumble {
    /// `much`: how strong, 1 as it comes. `now`: seconds.
    pub fn feel(&mut self, what: Feel, much: f32, now: f64) -> Option<Shake> {
        let (ms, heavy, light, rank) = what.all();
        if now < self.until && rank < self.rank {
            return None;
        }
        (self.until, self.rank) = (now + f64::from(ms) / 1000.0, rank);
        Some(Shake { ms, heavy: (heavy * much).min(1.0), light: (light * much).min(1.0) })
    }
}
