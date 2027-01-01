//! Somebody comes back (`spawnInBurst` in `src/game/effects.ts`): thin bright rings, a line of light
//! as thin as a hair, and it is short. Whoever stands in it is seen all the while.

use ig_render::moments::{Form, tables};
use ig_render::{Flash, Shape};

use super::finishers::toward;
use super::{Fx, Kind, Scrap, TAU, UP, V3, about, add, times};
use crate::show::linear;

/// `SpawnEffectStyle` in the web's `cosmetics.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spawn {
    /// Everybody has it.
    #[default]
    Beam,
    Ring,
    Ember,
    Rift,
    Parcel,
}

const ALL: [(Spawn, &str); 5] = [
    (Spawn::Beam, "beam"),
    (Spawn::Ring, "ring"),
    (Spawn::Ember, "ember"),
    (Spawn::Rift, "rift"),
    (Spawn::Parcel, "parcel"),
];

/// What the web game draws lots with: FNV-1a of "bot-3".
pub(super) fn hash(number: usize) -> u32 {
    let more = |h: u32, b: u8| (h ^ u32::from(b)).wrapping_mul(16_777_619);
    let digits = (0..=number.checked_ilog10().unwrap_or(0)).rev().map(|d| b'0' + (number / 10usize.pow(d) % 10) as u8);
    b"bot-".iter().copied().chain(digits).fold(2_166_136_261, more)
}

/// Something that grew by so much of its size in every frame of sixty a second.
fn rate(grows: f32) -> f32 {
    60.0 * (grows / 60.0).ln_1p()
}

/// A handful of sparks out of the floor.
struct Spray {
    count: f32,
    high: f32,
    out: [f32; 2],
    up: [f32; 2],
    size: f32,
    life: f32,
    gravity: f32,
    fades: f32,
}

impl Spawn {
    /// By the id of the item, with or without its "spawn.".
    pub fn of(id: &str) -> Spawn {
        let id = id.strip_prefix("spawn.").unwrap_or(id);
        ALL.iter().find(|a| a.1 == id).map_or(Spawn::Beam, |a| a.0)
    }

    /// The bots of a match without a server each have one, and keep it.
    pub fn of_bot(number: usize) -> Spawn {
        ALL[hash(number) as usize % ALL.len()].0
    }
}

impl Fx {
    /// `feet`: where somebody stands who was not there. `near`: we look out of it, and nothing may
    /// rise through the camera.
    pub fn came(&mut self, how: Spawn, feet: V3, near: bool) {
        match how {
            Spawn::Beam => {
                let (hot, blue) = (linear("a8f0ff"), linear("37a6ff"));
                self.ground_ring(feet, times(blue, 2.2), [0.3, 5.0, 0.32, 1.4, 0.0]);
                if near {
                    return;
                }
                self.ground_ring(feet, times(hot, 1.6), [0.2, 3.0, 0.26, 1.6, 0.05]);
                self.scan_ring(feet, times(hot, 1.8));
                // Much thinner than the body.
                let hair = Scrap::new(Kind::Thing(Form::Column), add(feet, UP, 1.3), [0.0; 3]);
                let (size, color) = ([0.09, 2.6, 0.09], times(hot, 1.6));
                self.throw(Scrap { size, color, life: 0.2, grows: rate(-2.0), shrinks: false, fades: 1.8, ..hair });
                let (out, up) = ([0.4, 0.5], [3.5, 2.0]);
                self.spray(
                    feet,
                    hot,
                    &Spray { count: 8.0, high: 0.1, out, up, size: 0.035, life: 0.35, gravity: 4.0, fades: 1.2 },
                );
            }
            Spawn::Ring => {
                let hot = linear("bfeaff");
                self.ground_ring(feet, times(hot, 2.4), [0.3, 9.0, 0.3, 1.3, 0.0]);
                self.ground_ring(feet, times(hot, 1.5), [0.2, 6.0, 0.36, 1.5, 0.06]);
                let (out, up) = ([2.2, 1.4], [1.0, 1.0]);
                let spray = Spray { count: 8.0, high: 0.08, out, up, size: 0.04, life: 0.3, gravity: 7.0, fades: 1.2 };
                self.spray(feet, linear("8ad8ff"), &spray);
            }
            Spawn::Ember => {
                let (hot, warm) = (linear("ffb15a"), linear("ff7b3a"));
                self.ground_ring(feet, times(warm, 2.2), [0.28, 5.0, 0.32, 1.4, 0.0]);
                if near {
                    return;
                }
                self.scan_ring(feet, times(hot, 1.8));
                let (out, up) = ([0.3, 0.7], [3.0, 2.5]);
                self.spray(
                    feet,
                    warm,
                    &Spray { count: 12.0, high: 0.1, out, up, size: 0.035, life: 0.4, gravity: 6.0, fades: 1.1 },
                );
            }
            Spawn::Rift => self.rift(feet, near),
            Spawn::Parcel => self.parcel(feet, near),
        }
    }

    /// Thin, bright and fast, flat on the floor. How far from the middle, how quickly it grows, how
    /// long it is there, how it fades, and when it comes.
    fn ground_ring(&mut self, feet: V3, color: V3, [from, grows, life, fades, delay]: [f32; 5]) {
        let p = Scrap::new(Kind::Thing(Form::Ring), add(feet, UP, 0.03), [0.0; 3]);
        // It is brightest at 0.31 of its width.
        let (size, turn) = ([from / 0.31; 3], toward(UP));
        self.throw(Scrap { size, turn, color, grows: rate(grows), life, fades, delay, shrinks: false, ..p });
    }

    /// A thin ring runs up the body from the feet to the head.
    fn scan_ring(&mut self, feet: V3, color: V3) {
        let life = 0.3;
        let p = Scrap::new(Kind::Thing(Form::Hoop), add(feet, UP, 0.05), times(UP, 1.75 / life));
        self.throw(Scrap { size: [0.42; 3], turn: toward(UP), color, life, fades: 1.2, shrinks: false, ..p });
    }

    fn spray(&mut self, feet: V3, color: V3, s: &Spray) {
        let share = if self.much.fine { 1.0 } else { 0.5 };
        for _ in 0..((s.count * share).round() as u32).max(2) {
            let (sin, cos) = (self.roll() * TAU).sin_cos();
            let out = s.out[0] + self.roll() * s.out[1];
            let vel = [cos * out, s.up[0] + self.roll() * s.up[1], sin * out];
            let p = Scrap::new(Kind::Thing(Form::Ball), add(feet, UP, s.high), vel);
            let (size, color) = ([s.size; 3], times(color, 1.15));
            self.throw(Scrap { size, color, gravity: s.gravity, life: s.life, fades: s.fades, shrinks: false, ..p });
        }
    }

    /// A violet tear as thin as a hair, and specks that are drawn into it.
    fn rift(&mut self, feet: V3, near: bool) {
        let (hot, violet) = (linear("e9d5ff"), linear("a855f7"));
        self.ground_ring(feet, times(violet, 2.2), [0.26, 6.0, 0.32, 1.4, 0.0]);
        if near {
            return;
        }
        let tear = Scrap::new(Kind::Solid(Shape::Streak), add(feet, UP, 1.05), [0.0; 3]);
        let (size, color) = ([0.025, 2.1, 0.025], times(hot, 1.6));
        self.throw(Scrap { size, color, life: 0.24, fades: 1.8, shrinks: false, ..tear });
        for i in 0..8 {
            let (sin, cos) = (i as f32 / 8.0 * TAU).sin_cos();
            let at = add(feet, [cos * 0.6, 0.9, sin * 0.6], 1.0);
            let p = Scrap::new(Kind::Light(Flash::Glow), at, [cos * -2.0, 1.2, sin * -2.0]);
            self.throw(Scrap { size: [0.08; 3], color: times(violet, 1.6), life: 0.3, shrinks: false, ..p });
        }
    }

    /// A cardboard box has landed, and its four sides fall open. It is lower than the hips.
    fn parcel(&mut self, feet: V3, near: bool) {
        const WIDE: f32 = 0.86;
        const HIGH: f32 = 0.66;
        let turn = self.roll() * TAU;
        for (i, color) in tables().card().iter().enumerate() {
            let a = turn + i as f32 * TAU / 4.0;
            let (sin, cos) = a.sin_cos();
            let at = add(feet, [sin * WIDE / 2.0, 0.02, cos * WIDE / 2.0], 1.0);
            let p = Scrap::new(Kind::Thing(Form::Panel), at, [0.0; 3]);
            // The first has the address on it, and is longer.
            let size = [WIDE, HIGH, if i > 0 { HIGH } else { HIGH * 1.25 }];
            let hinge = Some([TAU / 4.0 - 0.03, 0.24]);
            // It turns outwards round its lower edge.
            let axis = [cos, 0.0, -sin];
            self.throw(Scrap { size, turn: about(UP, a), axis, hinge, life: 0.85, color: *color, ..p });
        }
        // Dust from under it.
        for i in 0..8 {
            let a = turn + i as f32 / 8.0 * TAU;
            let (sin, cos) = a.sin_cos();
            let p = Scrap::new(Kind::Cloud, add(feet, [cos * 0.5, 0.08, sin * 0.5], 1.0), [cos * 3.4, 0.4, sin * 3.4]);
            let color = linear(if i % 2 == 1 { "cdbda2" } else { "b7a488" });
            self.throw(Scrap {
                drag: 6.0,
                size: [0.24; 3],
                swell: [0.8, 10.0],
                life: 0.34,
                turned: a * 3.0,
                color,
                ..p
            });
        }
        if near {
            return;
        }
        // The paper it was packed in.
        for i in 0..12 {
            let (sin, cos) = (self.roll() * TAU).sin_cos();
            let (r, out) = (0.3 + self.roll() * 0.25, [1.6 + self.roll(), 1.6 + self.roll()]);
            let vel = [cos * out[0], 2.6 + self.roll() * 1.8, sin * out[1]];
            let p = Scrap::new(Kind::Solid(Shape::Flake), add(feet, [cos * r, 0.35, sin * r], 1.0), vel);
            let spin = 6.0 + self.roll() * 8.0;
            let p = self.tumbling(p, spin);
            let color = linear(if i % 3 > 0 { "f0e7d6" } else { "d9c7a6" });
            let (life, floor) = (0.6 + self.roll() * 0.25, feet[1] + 0.01);
            self.throw(Scrap { drag: 2.4, gravity: 11.0, floor, size: [0.07, 0.13, 1.0], life, color, ..p });
        }
    }
}
