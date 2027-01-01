//! Draws a match. One pass into a picture of light with four samples a pixel: our gun first, for it
//! hides the most, then walls and sky, what flies about, the players, and then what only glows. After it come the glow, the
//! film curve and the corners (`post.rs`).
//!
//! Everything drawn is told anew each frame ([`Scene`]); the renderer remembers only what is on the
//! graphics card.

mod figures;
mod held;
mod make;
mod map;
mod math;
mod paper;
mod pose;
mod post;
mod rails;
mod scene;

pub use figures::{Figure, Wreck};
pub use held::Hands;
pub use math::{Mat4, placed};
pub use paper::{Bit, Facing, Flash, MOST_MARKS, Mark, Paper, Pulse, Shape};
pub use pose::{BONES, Clips, Pose};
pub use rails::Beam;
pub use scene::{Assets, Lamp, Quality, Renderer, Scene, View};
