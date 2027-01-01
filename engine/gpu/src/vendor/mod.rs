//! NVIDIA Reflex and AMD Anti-Lag 2. Both live in the graphics driver, are
//! found at run time, and are simply absent elsewhere. When one is on it
//! replaces our own frame limiter.

#[cfg(windows)]
mod antilag;
#[cfg(windows)]
mod reflex;

use crate::Gpu;

/// Points in a frame that Reflex wants to know about. The numbers are NVAPI's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Marker {
    SimulationStart = 0,
    SimulationEnd = 1,
    SubmitStart = 2,
    SubmitEnd = 3,
    PresentStart = 4,
    PresentEnd = 5,
}

/// What the player wants of the driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Help {
    Off,
    #[default]
    On,
    /// The card keeps its clock up between frames too. Only Reflex can; elsewhere it is `On`.
    Boost,
}

/// What the driver says it does, whatever it was asked for: its own control panel can overrule us.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Answer {
    pub on: bool,
    /// It knows that we let it choose when a frame begins.
    pub waits: bool,
    /// The shortest time between two frames, 0 for any.
    pub interval_us: u32,
    /// Frames go to the screen without the desktop in between.
    pub straight_to_screen: bool,
    pub vrr: bool,
    pub forced_vsync: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
trait LowLatency: Send {
    fn name(&self) -> &'static str;
    fn boosts(&self) -> bool {
        false
    }
    fn set(&mut self, help: Help, max_fps: u32) -> bool;
    /// Wait until the driver wants the next frame begun.
    fn sleep(&mut self);
    fn mark(&mut self, _frame: u64, _marker: Marker) {}
    fn ask(&mut self) -> Option<Answer> {
        None
    }
}

pub struct Vendor {
    api: Option<Box<dyn LowLatency>>,
    out_of_reach: bool,
    help: Help,
    /// Our own limiter paces in its place, whatever `help` says.
    aside: bool,
    /// The driver does as `help` says.
    on: bool,
    max_fps: Option<u32>,
    frame: u64,
}

impl Vendor {
    pub(crate) fn none() -> Vendor {
        Vendor { api: None, out_of_reach: false, help: Help::Off, aside: false, on: false, max_fps: None, frame: 1 }
    }

    #[cfg(not(windows))]
    pub(crate) fn detect(_: &Gpu) -> Vendor {
        Vendor::none()
    }

    #[cfg(windows)]
    pub(crate) fn detect(gpu: &Gpu) -> Vendor {
        const NVIDIA: u32 = 0x10de;
        const AMD: u32 = 0x1002;
        let Some(device) = d3d12_device(gpu) else {
            return Vendor { out_of_reach: matches!(gpu.info.vendor, NVIDIA | AMD), ..Vendor::none() };
        };
        let api: Option<Box<dyn LowLatency>> = match gpu.info.vendor {
            NVIDIA => reflex::Reflex::load(device).map(|r| Box::new(r) as _),
            AMD => antilag::AntiLag2::load(device).map(|a| Box::new(a) as _),
            _ => None,
        };
        Vendor { api, ..Vendor::none() }
    }

    /// The feature this PC has, whether or not it is on.
    pub fn available(&self) -> Option<&'static str> {
        self.api.as_ref().map(|api| api.name())
    }

    /// The card's maker has such a thing, but only for DX12, and that would not start.
    pub fn out_of_reach(&self) -> bool {
        self.out_of_reach
    }

    /// Whether [`Help::Boost`] is more than [`Help::On`] here.
    pub fn boosts(&self) -> bool {
        self.api.as_ref().is_some_and(|api| api.boosts())
    }

    pub fn active(&self) -> bool {
        self.on
    }

    /// Who paces the frames, if it is the driver.
    pub fn paces(&self) -> Option<&'static str> {
        self.available().filter(|_| self.on)
    }

    /// The driver's own word. Some frames after a change, and only with our window in front, it is
    /// about now. `None` where it has none.
    pub fn ask(&mut self) -> Option<Answer> {
        self.api.as_mut()?.ask()
    }

    /// Off until the player's setting turns it on. Returns whether it is on.
    pub fn enable(&mut self, help: Help) -> bool {
        self.help = help;
        self.tell();
        self.on
    }

    /// Leave the pacing to our own limiter, or take it back.
    pub(crate) fn step_aside(&mut self, aside: bool) {
        if aside != self.aside {
            self.aside = aside;
            self.tell();
        }
    }

    fn tell(&mut self) {
        let help = if self.aside { Help::Off } else { self.help };
        if help == Help::Off {
            // The driver would go on holding the cap it was last told.
            self.max_fps = None;
        }
        let max_fps = self.max_fps.unwrap_or(0);
        self.on = self.api.as_mut().is_some_and(|api| api.set(help, max_fps) && help != Help::Off);
    }

    pub(crate) fn sleep(&mut self, cap: Option<f64>) {
        let max_fps = cap.map_or(0, |c| c.round() as u32);
        let Some(api) = &mut self.api else { return };
        // The driver keeps its state; only tell it about changes.
        if self.max_fps.replace(max_fps) != Some(max_fps) {
            self.on = api.set(self.help, max_fps);
        }
        api.sleep();
    }

    #[inline]
    pub fn mark(&mut self, marker: Marker) {
        if self.on
            && let Some(api) = &mut self.api
        {
            api.mark(self.frame, marker);
        }
    }

    pub(crate) fn frame_done(&mut self) {
        self.frame += 1;
    }
}

/// A raw `ID3D12Device`, kept alive by the wgpu device for as long as the
/// presenter that owns the vendor API.
#[cfg(windows)]
#[derive(Clone, Copy)]
struct D3d12Device(*mut core::ffi::c_void);

// SAFETY: D3D12 devices may be used from any thread.
#[cfg(windows)]
unsafe impl Send for D3d12Device {}

#[cfg(windows)]
fn d3d12_device(gpu: &Gpu) -> Option<D3d12Device> {
    use windows_core::Interface;
    // SAFETY: the pointer is only used while `gpu.device` lives.
    let device = unsafe { gpu.device.as_hal::<wgpu::hal::api::Dx12>() }?;
    Some(D3d12Device(device.raw_device().as_raw()))
}

/// A driver that writes down what it is told.
#[cfg(test)]
pub(crate) mod stand_in {
    use std::sync::{Arc, Mutex};

    use super::*;

    pub type Told = Arc<Mutex<Vec<(Help, u32)>>>;

    struct Driver(Told);

    impl LowLatency for Driver {
        fn name(&self) -> &'static str {
            "a driver"
        }

        fn set(&mut self, help: Help, max_fps: u32) -> bool {
            self.0.lock().expect("one thread").push((help, max_fps));
            true
        }

        fn sleep(&mut self) {}
    }

    pub fn vendor() -> (Vendor, Told) {
        let told = Told::default();
        (Vendor { api: Some(Box::new(Driver(told.clone()))), ..Vendor::none() }, told)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_driver_that_is_switched_off_lets_go_of_the_cap() {
        let (mut vendor, told) = stand_in::vendor();
        vendor.enable(Help::On);
        vendor.sleep(Some(1000.0));
        vendor.sleep(Some(1000.0));
        assert!(!vendor.enable(Help::Off));
        vendor.enable(Help::Boost);
        vendor.sleep(Some(1000.0));
        let all = told.lock().expect("one thread").clone();
        let on = [(Help::On, 0), (Help::On, 1000)];
        assert_eq!(all, [on[0], on[1], (Help::Off, 0), (Help::Boost, 0), (Help::Boost, 1000)]);
    }
}
