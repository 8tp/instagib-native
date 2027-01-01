//! What the input, pacing and audio threads share: one clock, precise waits,
//! a lock-free ring, percentiles without allocation, and thread priorities.

pub mod clock;
pub mod histogram;
pub mod spsc;
pub mod thread;
pub mod wait;
