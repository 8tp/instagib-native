//! The sounds of a match. [`open`] starts the output on a thread of its own; the game thread keeps
//! the [`Speaker`] and may call it at any time without waiting.
//!
//! `output`, `devices` and `wasapi` are aimperion-native's. The mixer is ours: it knows places,
//! rooms and who may drown out whom.
#![allow(clippy::type_complexity, clippy::too_many_arguments, reason = "the mixer is put together in one place")]

mod announcer;
mod bank;
mod book;
mod clip;
mod clock;
mod corner;
mod devices;
pub mod disk;
mod filter;
mod ground;
mod intro;
mod library;
mod mixer;
mod mp3;
mod music;
mod output;
mod pages;
mod press;
mod room;
mod scene;
mod skull;
mod speaker;
mod standing;
mod voice;
#[cfg(windows)]
mod wasapi;

pub use announcer::{Announcer, Banner, Say, Shown, Word};
pub use bank::{Bank, Sound, Sting, Stuff};
pub use book::{Book, Head};
pub use clock::Clock;
pub use corner::{Block, Corner, HallPlace, Stand, Won};
pub use intro::Intro;
pub use mixer::Mixer;
pub use music::{Mode, Music, Place, Playing, Result, Under, Verdict, Wishes, tune_for};
pub use output::{Audio, Info, open};
pub use pages::Pages;
pub use scene::{House, Scene, Splash};
pub use speaker::{Far, Play, Speaker, Tag, mixer};
pub use standing::Hold;
pub use voice::Pool;
