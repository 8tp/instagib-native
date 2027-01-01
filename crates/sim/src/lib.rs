//! The rules on the player's own machine: movement, collision, water, doors, floors that move, the hill
//! and what a shot runs into.
//!
//! A line by line port of `constants.ts`, `collision.ts`, `sim-math.ts`, `player.ts`, `spawns.ts` and
//! of `water/`, `doors/`, `carry.ts`, `floors.ts` and `hill/` of the web game, in the same `f64`. The
//! server checks how players move, and people play each other across both clients, so nothing here may
//! be "improved": `tests/parity.rs` holds it against walks recorded from the web game's own code.
//!
//! A map is an [`Arena`]. Each tick: `player.step_on(input, TICK_DT, &arena.ground(match_ms), frozen)`,
//! where `match_ms` is the match's own clock, which the tide follows. What a body did, doors included,
//! is in `player.events`. Somebody else between two snapshots is at `doors::between(&arena.ways, …)`
//! when that says so, else on the straight line; a belt takes them along as `carry::carried_at` says.
//! Shots know nothing of water or doors: a door is solid a little way in.

mod arena;
mod boxes;
pub mod carry;
pub mod constants;
pub mod doors;
pub mod hill;
pub mod maths;
mod player;
mod shot;
pub mod spawns;
pub mod tide;
pub mod water;

pub use arena::{Arena, Ground};
pub use boxes::{Aabb, Moved, Vec3, floor_under, ray_box, ray_box_normal, slide, slide_stepped};
pub use player::{Events, Input, Player};
pub use shot::{Hit, Target, nearest_wall, shoot, shoot_through, view_dir};
pub use spawns::{body_in_sight, spawn_yaw};
