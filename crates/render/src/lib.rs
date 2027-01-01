//! Draws a match. One pass into a picture of light with four samples a pixel: our gun first, for it
//! hides the most, then walls and sky, what flies about, the players, and then what only glows. After it come the glow, the
//! film curve and the corners (`post.rs`).
//!
//! Everything drawn is told anew each frame ([`Scene`]); the renderer remembers only what is on the
//! graphics card.

mod arms;
mod boards;
mod cloud;
mod driver;
#[cfg(test)]
mod every;
mod extras;
mod figure;
mod figures;
mod frame;
mod gear;
mod guns;
mod held;
mod lit;
mod looks;
mod make;
mod map;
mod math;
pub mod moments;
mod outline;
mod paper;
pub mod plaza;
mod post;
mod program;
mod rails;
mod robot;
mod scene;
mod sheet;
mod showcase;
mod solo;
mod squeezed;
mod still;
mod stock;
mod things;
mod wear;
mod world;

pub use boards::{Boards, Corner};
pub use cloud::{effect, in_eyes};
pub use driver::Trigger;
pub use figure::{Dress, Fallen, Figure, Pose, Wreck};
pub use frame::Camera;
pub use gear::{Gear, wardrobe};
pub use held::{Hands, Owner, carried};
pub use looks::{Catalog, GunLook, Rail, Reader, all, read_with};
pub use make::in_background;
pub use math::{Mat4, mul as joined, placed, turn_of};
pub use outline::Outline;
pub use paper::{Bit, Facing, Flash, MOST_MARKS, Mark, Paper, Pulse, Shape};
pub use rails::Beam;
pub use robot::{BONES, Now, Paint, people};
pub use scene::{Assets, Lamp, Quality, Renderer, Scene, View};
pub use showcase::{Exhibit, MOST_SHOWN, Subject};
pub use solo::Solo;
pub use still::{Number, Posed, Still, Taken};
pub use things::Thing;
pub use world::{FarEdge, FlatLook, HillNow, Lab, Life, WallLook, WallTone, Worn};
