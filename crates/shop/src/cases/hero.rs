//! What was won, from its card into the light over our robot, and from there to where it stays.

use super::card::{final_size, on_card};
use super::deck::Card;
use super::eye::{ROBOT, V3, add, mix};
use super::plan::{ASIDE, LIFT, OUT, Plan, SEAT, stays};
use super::ring::Ring;
use super::spring::{lerp, out3, part};

/// Over the robot's head, and beside it.
pub const OVER: V3 = [ROBOT[0], 2.34, 18.5];
const BESIDE: V3 = [2.5, 1.38, 17.8];

pub struct Hero {
    pub card: Card,
    pub at: V3,
    pub size: f32,
    pub roll: f32,
}

impl Hero {
    /// Still on its card.
    pub fn new(card: Card) -> Hero {
        Hero { card, at: Ring::mark(0), size: on_card(), roll: 0.0 }
    }

    pub fn tween(&mut self, t: f32, plan: &Plan) {
        let (mine, large) = (Ring::mark(0), on_card());
        let out = add(mine, [0.0, 0.0, 0.4]);
        let full = final_size(self.card);
        if t < plan.free + OUT {
            let k = out3(part(t, plan.free, OUT));
            (self.at, self.size) = (mix(mine, out, k), large * (1.0 + 0.08 * k));
        } else if t < plan.hop {
            let k = out3(part(t, plan.free + OUT, LIFT));
            (self.at, self.size) = (mix(out, OVER, k), lerp(large * 1.08, full, k));
        } else if stays(self.card.slot) {
            let k = out3(part(t, plan.hop, ASIDE));
            (self.at, self.size, self.roll) = (mix(OVER, BESIDE, k), full, -k * 0.03);
        } else {
            let k = part(t, plan.hop, SEAT).powi(2);
            let up = (k * std::f32::consts::PI).sin() * 0.42;
            self.at = add(mix(OVER, add(ROBOT, [0.0, 1.75, 0.1]), k), [0.0, up, 0.0]);
            (self.size, self.roll) = (lerp(full, 0.5, k), -k * 0.35);
        }
    }
}
