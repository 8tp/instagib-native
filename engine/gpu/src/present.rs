//! One frame from "may I start" to "on its way to the screen".

use std::time::Duration;

use aim_rt::clock::now_ns;

use crate::pacing::{Pacer, Policy};
use crate::target::{Target, views};
use crate::turn::Turn;
use crate::vendor::{Marker, Vendor};
use crate::{Gpu, GpuError};

enum Output {
    /// No surface: `let_go` was called.
    Window {
        surface: Option<wgpu::Surface<'static>>,
        config: wgpu::SurfaceConfiguration,
        stale: bool,
    },
    Offscreen(Target),
}

/// The picture to draw into. Scene first, through `linear`; then the UI,
/// through `encoded`.
pub struct Frame {
    pub linear: wgpu::TextureView,
    pub encoded: wgpu::TextureView,
    pub size: (u32, u32),
    /// When the frame's own work began, after every wait.
    pub started: u64,
    image: Option<wgpu::SurfaceTexture>,
}

pub struct Presenter {
    gpu: Gpu,
    output: Output,
    pacer: Pacer,
    vendor: Vendor,
    turn: Turn,
    /// The last frame given to the GPU.
    queued: Option<wgpu::SubmissionIndex>,
    submitted: u64,
    trip: Option<u64>,
    screen: Option<u64>,
    /// Offscreen, as if another window lay over this one. For tests.
    pub covered: bool,
}

/// A shorter wait for the GPU means it was done before we asked, and nobody
/// saw when.
const SEEN: u64 = 20_000;

impl Presenter {
    pub fn window(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
        policy: Policy,
    ) -> Result<Presenter, GpuError> {
        let caps = surface.get_capabilities(&gpu.adapter);
        // 8-bit UNORM, in the byte order the screen likes.
        let format = [wgpu::TextureFormat::Bgra8Unorm, wgpu::TextureFormat::Rgba8Unorm]
            .into_iter()
            .find(|f| caps.formats.contains(f))
            .ok_or_else(|| GpuError(format!("the screen takes no 8-bit format, only {:?}", caps.formats)))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode: present_mode(policy, &caps.present_modes),
            desired_maximum_frame_latency: 1,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![format.add_srgb_suffix()],
        };
        let vendor = Vendor::detect(gpu);
        let output = Output::Window { surface: Some(surface), config, stale: true };
        Ok(Presenter {
            gpu: gpu.clone(),
            output,
            pacer: Pacer::new(policy),
            vendor,
            turn: Turn::default(),
            queued: None,
            submitted: 0,
            trip: None,
            screen: None,
            covered: false,
        })
    }

    /// The same loop into memory, never shown.
    pub fn offscreen(gpu: &Gpu, size: (u32, u32), policy: Policy) -> Presenter {
        Presenter {
            gpu: gpu.clone(),
            output: Output::Offscreen(Target::new(gpu, size.0, size.1)),
            pacer: Pacer::new(policy),
            vendor: Vendor::none(),
            turn: Turn::default(),
            queued: None,
            submitted: 0,
            trip: None,
            screen: None,
            covered: false,
        }
    }

    /// The format of `Frame::encoded`. The scene's is the same with sRGB.
    pub fn format(&self) -> wgpu::TextureFormat {
        match &self.output {
            Output::Window { config, .. } => config.format,
            Output::Offscreen(target) => target.texture.format(),
        }
    }

    /// Pixels of the next frame.
    pub fn size(&self) -> (u32, u32) {
        match &self.output {
            Output::Window { config, .. } => (config.width, config.height),
            Output::Offscreen(target) => target.size,
        }
    }

    /// With VSync, how long before the refresh frames are meant to be ready.
    pub fn margin(&self) -> Option<u64> {
        self.pacer.margin()
    }

    pub fn policy(&self) -> Policy {
        self.pacer.policy
    }

    /// Frames per second our limiter holds now, if it holds any.
    pub fn cap(&self) -> Option<f64> {
        self.pacer.cap()
    }

    /// What the swapchain was really given, for the settings screen.
    pub fn present_mode(&self) -> Option<wgpu::PresentMode> {
        match &self.output {
            Output::Window { config, .. } => Some(config.present_mode),
            Output::Offscreen(_) => None,
        }
    }

    pub fn offscreen_target(&self) -> Option<&Target> {
        match &self.output {
            Output::Window { .. } => None,
            Output::Offscreen(target) => Some(target),
        }
    }

    pub fn vendor(&mut self) -> &mut Vendor {
        &mut self.vendor
    }

    /// Draw no more often than this for now, as on the menus.
    pub fn set_ceiling(&mut self, fps: Option<f64>) {
        self.pacer.ceiling = fps;
    }

    pub fn set_policy(&mut self, policy: Policy) {
        if policy == self.pacer.policy {
            return;
        }
        let ceiling = self.pacer.ceiling;
        self.pacer = Pacer::new(policy);
        self.pacer.ceiling = ceiling;
        self.turn.forget();
        if let Output::Window { surface: Some(surface), config, stale } = &mut self.output {
            let modes = surface.get_capabilities(&self.gpu.adapter).present_modes;
            config.present_mode = present_mode(policy, &modes);
            *stale = true;
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        // A minimised window says zero; keep the last real size.
        if width == 0 || height == 0 {
            return;
        }
        match &mut self.output {
            Output::Window { config, stale, .. } => {
                *stale |= (config.width, config.height) != (width, height);
                (config.width, config.height) = (width, height);
            }
            Output::Offscreen(target) if target.size != (width, height) => {
                *target = Target::new(&self.gpu, width, height);
            }
            Output::Offscreen(_) => {}
        }
    }

    /// Give up the window, so that another graphics card can draw in it.
    /// Nothing is shown from here on.
    pub fn let_go(&mut self) {
        if let Output::Window { surface, .. } = &mut self.output {
            *surface = None;
        }
    }

    /// A run is about to begin. Without a cap, whether the driver or our own limiter paces it is
    /// settled now, or as soon as enough frames were seen, but not once it is on.
    pub fn new_run(&mut self) {
        self.turn.new_run();
    }

    /// Whether a run is on, from its first moment to its last and with its pauses.
    pub fn in_run(&mut self, on: bool) {
        self.turn.in_run(on);
    }

    /// For measurements: the driver paces whenever it is on, however fast the card is.
    pub fn always_driver(&mut self, always: bool) {
        self.turn.always_drivers(always);
    }

    /// Wait until a frame may start, and take the picture to draw into. Read
    /// the mouse after this returns. None: nothing can be shown just now; try
    /// again.
    pub fn begin(&mut self) -> Result<Option<Frame>, GpuError> {
        self.gpu.check()?;
        let free = matches!(self.pacer.policy, Policy::Uncapped { .. }) && self.pacer.policy.cap().is_none();
        self.vendor.step_aside(free && self.turn.is_ours());
        if self.vendor.active() {
            // The driver's own limiter waits for the GPU and the cap at once.
            self.vendor.sleep(self.pacer.cap());
        } else {
            if let Some(queued) = self.queued.take() {
                let asked = now_ns();
                self.gpu.wait(Some(queued))?;
                let done = now_ns();
                self.trip = (done - asked > SEEN).then(|| done - self.submitted);
            }
            self.pacer.before_acquire();
        }
        let asked = now_ns();
        let Some((image, linear, encoded, size)) = self.acquire()? else { return Ok(None) };
        self.screen = self.pacer.after_acquire(asked);
        self.vendor.mark(Marker::SimulationStart);
        let started = now_ns();
        self.turn.frame(started, free && self.pacer.ceiling.is_none());
        Ok(Some(Frame { linear, encoded, size, started, image }))
    }

    /// How long the last frame took from `finish` until the GPU was done with
    /// it. None when that was not seen.
    pub fn take_trip(&mut self) -> Option<u64> {
        self.trip.take()
    }

    /// With VSync, how long the last frame lay ready until the screen took it.
    pub fn take_screen(&mut self) -> Option<u64> {
        self.screen.take()
    }

    #[allow(clippy::type_complexity)]
    fn acquire(
        &mut self,
    ) -> Result<Option<(Option<wgpu::SurfaceTexture>, wgpu::TextureView, wgpu::TextureView, (u32, u32))>, GpuError>
    {
        let (surface, config, stale) = match &mut self.output {
            Output::Offscreen(_) if self.covered => return Ok(None),
            Output::Offscreen(t) => return Ok(Some((None, t.linear.clone(), t.encoded.clone(), t.size))),
            Output::Window { surface: Some(surface), config, stale } => (surface, config, stale),
            Output::Window { surface: None, .. } => return Err(self.gpu.lose("the window has another graphics card")),
        };
        if *stale {
            surface.configure(&self.gpu.device, config);
            // Without a swapchain the next call would end the program.
            self.gpu.check()?;
            *stale = false;
        }
        use wgpu::CurrentSurfaceTexture as Current;
        let image = match surface.get_current_texture() {
            Current::Success(image) => image,
            Current::Suboptimal(image) => {
                *stale = true;
                image
            }
            Current::Outdated => {
                *stale = true;
                return Ok(None);
            }
            // Behind another window or minimised: do not spin.
            Current::Timeout | Current::Occluded => {
                std::thread::sleep(Duration::from_millis(5));
                return Ok(None);
            }
            Current::Lost => return Err(self.gpu.lose("the screen connection was lost")),
            Current::Validation => return Err(self.gpu.lose("the swapchain is not valid")),
        };
        let (linear, encoded) = views(&image.texture);
        Ok(Some((Some(image), linear, encoded, (config.width, config.height))))
    }

    /// Hand the frame to the GPU and the screen. Returns when it was handed
    /// over.
    pub fn finish(&mut self, frame: Frame, commands: wgpu::CommandBuffer) -> u64 {
        self.vendor.mark(Marker::SubmitStart);
        self.queued = self.gpu.queue.submit([commands]);
        let submitted = now_ns();
        self.submitted = submitted;
        self.vendor.mark(Marker::SubmitEnd);
        if let Some(image) = frame.image {
            self.vendor.mark(Marker::PresentStart);
            self.gpu.queue.present(image);
            self.vendor.mark(Marker::PresentEnd);
        }
        self.vendor.frame_done();
        submitted
    }
}

/// Tearing first; where the system has none, the newest frame wins.
fn present_mode(policy: Policy, offered: &[wgpu::PresentMode]) -> wgpu::PresentMode {
    use wgpu::PresentMode::{Fifo, Immediate, Mailbox};
    let wanted: &[wgpu::PresentMode] = if policy.tears() { &[Immediate, Mailbox] } else { &[] };
    wanted.iter().copied().find(|mode| offered.contains(mode)).unwrap_or(Fifo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Help;
    use crate::turn::second;
    use crate::vendor::stand_in::{self, Told};

    const FREE: Policy = Policy::Uncapped { cap: None };

    /// With the driver's help on. None without a GPU.
    fn presenter(policy: Policy) -> Option<(Presenter, Told)> {
        let mut presenter = Presenter::offscreen(&Gpu::headless().ok()?, (8, 8), policy);
        let (vendor, told) = stand_in::vendor();
        presenter.vendor = vendor;
        presenter.vendor.enable(Help::On);
        Some((presenter, told))
    }

    /// Who paces the next frame, and what the driver was told last.
    fn next(presenter: &mut Presenter, told: &Told) -> (Option<&'static str>, (Help, u32)) {
        presenter.begin().expect("a GPU").expect("a frame");
        (presenter.vendor.paces(), *told.lock().expect("one thread").last().expect("something"))
    }

    #[test]
    fn without_a_cap_the_run_before_says_who_paces() {
        let Some((mut p, told)) = presenter(FREE) else { return };
        let (driver, ours) = ((Some("a driver"), (Help::On, 0)), (None, (Help::Off, 0)));
        p.new_run();
        assert_eq!(next(&mut p, &told), driver, "nothing is known yet");
        second(&mut p.turn, 2_000);
        assert_eq!(next(&mut p, &told), ours, "the room before the first run was fast");
        p.in_run(true);
        second(&mut p.turn, 300);
        assert_eq!(next(&mut p, &told), ours, "not in a run");
        p.new_run();
        assert_eq!(next(&mut p, &told), driver);
        p.in_run(true);
        second(&mut p.turn, 2_000);
        assert_eq!(next(&mut p, &told), driver, "not in a run");
        p.new_run();
        assert_eq!(next(&mut p, &told), ours);
        p.always_driver(true);
        assert_eq!(next(&mut p, &told), driver);
    }

    #[test]
    fn with_a_cap_the_driver_holds_it() {
        let Some((mut p, told)) = presenter(FREE) else { return };
        second(&mut p.turn, 2_000);
        assert_eq!(next(&mut p, &told).0, None);
        p.set_policy(Policy::Uncapped { cap: Some(1000.0) });
        assert_eq!(next(&mut p, &told), (Some("a driver"), (Help::On, 1000)));
        p.set_policy(Policy::VSync { refresh: 480.0 });
        assert_eq!(next(&mut p, &told), (Some("a driver"), (Help::On, 0)));
        p.vendor().enable(Help::Off);
        assert_eq!(next(&mut p, &told), (None, (Help::Off, 0)));
    }
}
