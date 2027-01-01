//! The training range: nine drills with their bests and medals, the course, free practice, the first
//! minute, and this week's challenge. `src/game/training`, `src/ui/training` and `src/weekly-run.ts` of
//! the web game.
//!
//! [`Training`] has the pages, and everything the range shows over a match. The match itself speaks with
//! [`range::Range`] through a [`Link`].

pub mod bests;
pub mod dice;
mod drills;
pub mod first;
mod hud;
pub mod keys;
mod link;
mod pages;
pub mod pattern;
mod pilots;
pub mod places;
pub mod range;
pub mod robots;
pub mod runs;
pub mod sens;
pub mod session;
pub mod shots;
pub mod tables;
pub mod tape;
pub mod weekly;
mod words;

pub use keys::Keys;
pub use link::Link;
pub use pages::Training;
