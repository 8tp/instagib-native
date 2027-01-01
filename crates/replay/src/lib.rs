//! The match as it was, once more. [`recorder`] keeps what everybody did, [`pick`] says which play
//! was the best of them, [`program`] which moment is on screen when, [`camera`] and [`chase`] where
//! the lens stands, [`film`] plays it, and [`finish`] is the order of all that at the end of a match.
//!
//! `src/game/replay-*.ts` of the web game, without a picture or a sound: those are made from what
//! [`film::Film`] says happens.

pub mod camera;
pub mod chase;
pub mod clock;
pub mod film;
pub mod finish;
pub mod pick;
pub mod program;
pub mod recorder;
mod vec;

pub use film::{Film, Happened, Lens};
pub use recorder::{Clip, Pose, Recorder, Tape};

/// Whoever is in a match, by whatever the game knows them.
pub trait Actor: Copy + Eq + Ord + std::hash::Hash + std::fmt::Debug {}
impl<T: Copy + Eq + Ord + std::hash::Hash + std::fmt::Debug> Actor for T {}
