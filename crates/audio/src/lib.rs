//! The sounds of a match. [`open`] starts the output on a thread of its own; the game thread keeps
//! the [`Speaker`] and may call it at any time without waiting.
//!
//! `output`, `devices` and `wasapi` are aimperion-native's. The mixer is ours: it knows places,
//! rooms and who may drown out whom.

mod bank;
mod devices;
mod mixer;
mod output;
mod room;
mod speaker;
#[cfg(windows)]
mod wasapi;

pub use bank::{Bank, Sound, Sting, Word};
pub use mixer::{Mixer, Pool};
pub use output::{Audio, Info, open};
pub use speaker::{Far, Play, Speaker, mixer};
