//! Controllers in the hands. [`Controllers`] lives with the match on the game thread; the rest is how they
//! are set, what they turn and press, and how their buttons look. The feel, the settings and their words
//! are the web game's (`src/pad`, `src/game/stick-look.ts`), because the server runs the same curve over
//! what we send.

mod aim;
pub mod assist;
pub mod code;
mod controllers;
pub mod glyphs;
mod gyro;
mod hands;
mod holds;
mod kind;
pub mod made;
mod menu;
pub mod place;
mod reader;
mod rumble;
pub mod setup;
pub mod signs;
pub mod stick;

pub use aim::{AimWatch, Sample, Trail};
pub use controllers::{Controllers, For, News, Reading};
pub use gyro::{Laid, Motion};
pub use hands::{Act, Hands, Look, Play, Press};
pub use holds::{Rest, WALK_STEPS, pressed, walk};
pub use kind::{Family, Kind, Make, Model};
pub use menu::{Said as Move, Way};
pub use reader::Pace;
pub use rumble::{Feel, Rumble, Shake};
pub use setup::{Binds, Button, Does, GyroWhen, Setup, Symbols};
