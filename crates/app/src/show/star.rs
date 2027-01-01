//! The gun of whoever a film is about: it hops and lands as they do. Nothing in a recording says when, so
//! it is told from where they are, as for the sounds (`onStarEvent` in `replay.ts` and `game.ts`).

use super::Motion;
use crate::play::Game;
use crate::steps::{Move, Steps};

/// The film's own time, and how they moved until then.
#[derive(Default)]
pub struct Star(Option<(f64, Steps)>);

impl Star {
    /// One picture of the film on, slowed down or not. Without one it is forgotten.
    pub fn moves(&mut self, game: &Game, gun: &mut Motion) {
        if !game.filming() {
            self.0 = None;
            return;
        }
        let (now, feet) = (game.seen_ms() / 1000.0, game.me.pos);
        let (before, steps) = self.0.get_or_insert_with(|| (now, Steps::new(feet)));
        let dt = now - std::mem::replace(before, now);
        if dt < 0.0 {
            *steps = Steps::new(feet);
        } else if dt > 0.0 {
            steps.see(feet, dt, |what, speed| match what {
                Move::Jump | Move::AirJump => gun.jumped(),
                Move::Land => gun.landed(speed as f32),
                Move::Step | Move::Dash | Move::Boost => {}
            });
        }
    }
}
