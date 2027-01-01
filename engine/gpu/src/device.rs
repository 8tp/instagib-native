//! Picking and opening the graphics card.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

#[derive(Debug)]
pub struct GpuError(pub String);

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GpuError {}

/// Why there is no card for a window.
#[derive(Debug)]
pub enum NoCard {
    /// Windows draws by itself on the processor, which is what it does for a card without a driver.
    /// A few pictures a second are no game. The name is the one of that.
    Driver(String),
    Gpu(GpuError),
}

impl fmt::Display for NoCard {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            NoCard::Driver(name) => write!(f, "no graphics driver, only {name}"),
            NoCard::Gpu(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for NoCard {}

impl From<GpuError> for NoCard {
    fn from(e: GpuError) -> NoCard {
        NoCard::Gpu(e)
    }
}

/// Microsoft's number on the bus. Its virtual cards have it too, and are real ones behind it.
const MICROSOFT: u32 = 0x1414;

fn is_windows_itself(card: &wgpu::AdapterInfo) -> bool {
    card.vendor == MICROSOFT && card.device_type == wgpu::DeviceType::Cpu
}

/// The device and its queue. Cheap to clone.
#[derive(Clone)]
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    /// Whether passes can be timed on the GPU.
    pub timestamps: bool,
    trouble: Arc<Trouble>,
}

/// Why the card can no longer be used: a new driver, a reset, unplugged.
#[derive(Default)]
struct Trouble {
    there: AtomicBool,
    why: Mutex<String>,
}

impl Trouble {
    fn note(&self, why: String) {
        // The first reason explains the ones after it.
        if !self.there.load(Ordering::Acquire) {
            *self.why.lock().unwrap_or_else(PoisonError::into_inner) = why + &crate::words::take();
            self.there.store(true, Ordering::Release);
        }
    }

    /// Without this wgpu ends the program on the first error.
    fn watch(self: &Arc<Trouble>, device: &wgpu::Device) {
        let (lost, error) = (self.clone(), self.clone());
        device.set_device_lost_callback(move |why, words| lost.note(format!("{why:?}: {words}")));
        device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
            // Our own mistakes must fail loudly while we test, and a shader that this system takes for none is one.
            let ours = !matches!(e, wgpu::Error::OutOfMemory { .. }) && !error.there.load(Ordering::Acquire);
            assert!(!(cfg!(debug_assertions) && ours && !e.to_string().contains("lost")), "{e}");
            error.note(e.to_string());
        }));
    }
}

/// The graphics interfaces to try, best first. `WGPU_BACKEND` overrides.
fn backends(failed: u32) -> Vec<wgpu::Backends> {
    let mut all = known();
    let first = failed as usize / 2 % all.len();
    all.rotate_left(first);
    all
}

fn known() -> Vec<wgpu::Backends> {
    match wgpu::Backends::from_env() {
        Some(wanted) => vec![wanted],
        // Only DX12 gives the shortest way to the screen and the vendors'
        // latency features there.
        None if cfg!(windows) => vec![wgpu::Backends::DX12, wgpu::Backends::VULKAN],
        None => vec![wgpu::Backends::PRIMARY],
    }
}

fn instance(backends: wgpu::Backends) -> wgpu::Instance {
    crate::words::listen();
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends;
    // The validation layers cost milliseconds a frame; ask for them by
    // environment variable when needed.
    desc.flags = wgpu::InstanceFlags::empty().with_env();
    desc.backend_options = wgpu::BackendOptions::from_env_or_default();
    wgpu::Instance::new(desc)
}

/// The first of the backends that works, or why the last did not.
fn first<T>(failed: u32, mut open: impl FnMut(wgpu::Instance) -> Result<T, GpuError>) -> Result<T, GpuError> {
    let mut result = Err(GpuError("no graphics interface to try".into()));
    for backends in backends(failed) {
        result = open(instance(backends));
        if result.is_ok() {
            break;
        }
    }
    result
}

/// Every card any interface knows of, for a report about a start that found none it could use.
pub fn cards() -> Vec<wgpu::AdapterInfo> {
    let of = |backends| pollster::block_on(instance(backends).enumerate_adapters(backends));
    known().into_iter().flat_map(of).map(|card| card.get_info()).collect()
}

impl Gpu {
    /// Without a window, for pictures, benchmarks and tests.
    pub fn headless() -> Result<Gpu, GpuError> {
        first(0, |instance| pollster::block_on(open(&instance, None)))
    }

    /// With a window's surface. Call on the main thread; the results may move
    /// to the game thread. `failed`: how many opened for this window before and
    /// never got a picture onto it. Two of one interface, and it is the next one's turn.
    pub fn for_window(
        window: impl Into<wgpu::SurfaceTarget<'static>> + Clone,
        failed: u32,
    ) -> Result<(Gpu, wgpu::Surface<'static>), NoCard> {
        let mut itself = None;
        let opened = first(failed, |instance| {
            let surface =
                instance.create_surface(window.clone()).map_err(|e| GpuError(format!("window surface: {e}")))?;
            let gpu = pollster::block_on(open(&instance, Some(&surface)))?;
            // The next interface may still know the card.
            if is_windows_itself(&gpu.info) {
                itself = Some(gpu.info.name);
                return Err(GpuError("no graphics driver".into()));
            }
            Ok((gpu, surface))
        });
        opened.map_err(|e| itself.map_or(NoCard::Gpu(e), NoCard::Driver))
    }

    /// Fails once the card was lost. Everything made with it is then useless;
    /// open it again.
    pub fn check(&self) -> Result<(), GpuError> {
        if self.trouble.there.load(Ordering::Acquire) {
            let why = self.trouble.why.lock().unwrap_or_else(PoisonError::into_inner);
            return Err(GpuError(format!("the graphics card stopped: {why}")));
        }
        Ok(())
    }

    pub fn is_lost(&self) -> bool {
        self.trouble.there.load(Ordering::Acquire)
    }

    pub(crate) fn lose(&self, why: &str) -> GpuError {
        self.trouble.note(why.into());
        GpuError(why.into())
    }

    /// Block until the GPU has finished `work`, or everything given so far.
    pub fn wait(&self, work: Option<wgpu::SubmissionIndex>) -> Result<(), GpuError> {
        let wait = wgpu::PollType::Wait { submission_index: work, timeout: Some(patience(self.info.device_type)) };
        self.device.poll(wait).map(|_| ()).map_err(|e| self.lose(&format!("waiting for the GPU: {e}")))?;
        self.check()
    }
}

/// A card that does not answer for that long is as good as gone. Where the processor draws nothing can go, and the
/// first picture takes it seconds: that is when it makes its shaders, beside whatever else there is to do.
fn patience(kind: wgpu::DeviceType) -> Duration {
    Duration::from_secs(if kind == wgpu::DeviceType::Cpu { 60 } else { 5 })
}

async fn open(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'static>>) -> Result<Gpu, GpuError> {
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: surface,
        ..Default::default()
    };
    let adapter = instance.request_adapter(&options).await.map_err(|e| GpuError(format!("no graphics card: {e}")))?;
    let timing = wgpu::Features::TIMESTAMP_QUERY;
    // A video adds pictures up in them.
    let wanted = timing | wgpu::Features::FLOAT32_BLENDABLE;
    let desc = wgpu::DeviceDescriptor {
        label: Some("aimperion"),
        required_features: adapter.features() & wanted,
        memory_hints: wgpu::MemoryHints::Performance,
        ..Default::default()
    };
    let (device, queue) =
        adapter.request_device(&desc).await.map_err(|e| GpuError(format!("opening the graphics card: {e}")))?;
    let timestamps = device.features().contains(timing) && queue.get_timestamp_period() > 0.0;
    let info = adapter.get_info();
    let trouble = Arc::new(Trouble::default());
    trouble.watch(&device);
    Ok(Gpu { adapter, device, queue, info, timestamps, trouble })
}

#[test]
fn only_what_windows_draws_by_itself_is_no_card() {
    let card = |vendor, kind| wgpu::AdapterInfo { vendor, ..wgpu::AdapterInfo::new(kind, wgpu::Backend::Dx12) };
    use wgpu::DeviceType::{Cpu, DiscreteGpu, VirtualGpu};
    assert!(is_windows_itself(&card(MICROSOFT, Cpu)));
    assert!(!is_windows_itself(&card(MICROSOFT, VirtualGpu)), "a real card is behind it");
    assert!(!is_windows_itself(&card(0x10de, DiscreteGpu)));
    assert!(!is_windows_itself(&card(0x10005, Cpu)), "a machine that tests");
    let said = NoCard::Driver("Microsoft Basic Render Driver".into()).to_string();
    assert_eq!(said, "no graphics driver, only Microsoft Basic Render Driver");
}

#[test]
fn an_interface_that_shows_nothing_gives_way() {
    let first = |failed| backends(failed)[0];
    let all = known();
    assert_eq!((first(0), first(1)), (all[0], all[0]), "once can be a driver that restarts");
    assert_eq!(first(2), all[1 % all.len()]);
    assert_eq!(backends(3).len(), all.len(), "the others stay behind it");
}
