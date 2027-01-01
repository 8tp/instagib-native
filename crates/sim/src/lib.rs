//! The rules on the player's own machine: movement, collision and what a shot runs into.
//!
//! A line by line port of `constants.ts`, `collision.ts`, `sim-math.ts` and `player.ts` of the web
//! game, in the same `f64`. The server checks how players move, and people play each other across both clients,
//! so nothing here may be "improved": `tests/parity.rs` holds it against walks recorded from the
//! web game's own code.
//!
//! Left out until their maps can be drawn: water (Deep End), doors (Backrooms) and floors that move
//! (the Drive-in).

mod boxes;
pub mod constants;
pub mod maths;
mod player;
mod shot;
pub mod spawns;

pub use boxes::{Aabb, Moved, Vec3, floor_under, ray_box, ray_box_normal, slide, slide_stepped};
pub use player::{Events, Input, Player};
pub use shot::{Hit, Target, nearest_wall, shoot, shoot_through, view_dir};
pub use spawns::{body_in_sight, spawn_yaw};
