//! The GPU: device, window surface, when to start a frame, and offscreen
//! pictures. The rest of the client talks to this and never to a swapchain.

mod device;
mod pacing;
mod present;
mod target;
mod timing;
mod turn;
mod vendor;
mod words;

pub use device::{Gpu, GpuError, NoCard, cards};
pub use pacing::{Policy, vrr_cap};
pub use present::{Frame, Presenter};
pub use target::{ENCODED, Target, write_png};
pub use timing::{FrameTimes, Given, GpuTimer, Seen};
pub use vendor::{Answer, Help, Marker, Vendor};
