//! Instagib Arena as a program of its own. See docs/PLAN.md.

#[cfg(feature = "career")]
pub mod after;
pub mod board;
pub mod bots;
pub mod browser;
pub mod codes;
pub mod create;
pub mod discord;
pub mod dolls;
pub mod ears;
pub mod event;
pub mod front;
pub mod fx;
pub mod hands;
pub mod hud;
pub mod keys;
pub mod link;
pub mod live;
pub mod medals;
pub mod media;
pub mod menu;
pub mod options;
pub mod others;
pub mod people;
pub mod picture;
pub mod plate;
pub mod play;
pub mod portraits;
pub mod renewal;
pub mod runs;
pub mod schemes;
pub mod settings;
pub mod ship;
pub mod show;
pub mod signs;
pub mod song;
pub mod stage;
pub mod steps;
pub mod themed;
pub mod town;
pub mod walk;
pub mod wardrobe;
pub mod window;
pub mod world;

pub use ig_shell::{kit, pictures};
