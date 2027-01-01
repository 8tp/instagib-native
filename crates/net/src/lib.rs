//! The line to the game server.
//!
//! [`Client::connect`] starts a thread that owns the socket and does nothing but wait on it. The
//! game thread calls [`Client::poll`] once a frame: it takes what arrived, keeps the clock, and
//! says what happened. [`Client::others`] is where everybody else was a moment ago, smooth between
//! snapshots; the server turns the same moment back when it judges a shot.
//!
//! The protocol is the web game's (`src/game/net.ts`, `src/game/netcodec.ts`), unchanged.

mod client;
mod clock;
pub mod codec;
mod id;
mod line;
pub mod message;
mod past;

pub use client::{Client, Event, Other, Profile, Status};
pub use clock::{Clock, Delay};
pub use id::Id;
pub use past::Past;
