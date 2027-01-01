//! Frame times, kept without allocating.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use aim_rt::clock::now_ns;
use aim_rt::histogram::Histogram;

use crate::Gpu;

/// What one frame cost, over many frames. All in nanoseconds.
#[derive(Default)]
pub struct FrameTimes {
    /// Start of one frame to the start of the next.
    pub interval: Histogram,
    /// The newest mouse report to handing the GPU the frame that shows it.
    pub input_to_submit: Histogram,
    /// Our own work, without waits.
    pub cpu: Histogram,
    pub gpu: Histogram,
    /// Handing over a frame to the GPU starting on it. Only where [`Seen::waited`] is known.
    pub queue: Histogram,
    /// The newest mouse report to the GPU being done with the frame that shows it.
    pub input_to_done: Histogram,
}

impl FrameTimes {
    pub fn clear(&mut self) {
        let ours = [&mut self.interval, &mut self.input_to_submit, &mut self.cpu];
        let cards = [&mut self.gpu, &mut self.queue, &mut self.input_to_done];
        ours.into_iter().chain(cards).for_each(Histogram::clear);
    }

    pub fn see(&mut self, seen: Seen) {
        self.gpu.record(seen.took);
        seen.waited.inspect(|ns| self.queue.record(*ns));
        seen.since_report.inspect(|ns| self.input_to_done.record(*ns));
    }
}

/// A frame as we handed it over.
#[derive(Clone, Copy)]
pub struct Given {
    pub submitted: u64,
    /// The newest mouse report it shows.
    pub report: Option<u64>,
}

/// What the GPU did with a frame, in nanoseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub took: u64,
    /// From handing it over to its start, and from its report to its end. Only DX12 says how the
    /// GPU's clock and ours go together.
    pub waited: Option<u64>,
    pub since_report: Option<u64>,
}

/// One moment on the GPU's clock and on ours.
#[derive(Clone, Copy)]
struct Moment {
    ticks: u64,
    ns: u64,
}

/// The two clocks drift apart by a few microseconds a second.
const CLOCKS_AGREE: u64 = 20_000_000;

impl Moment {
    #[cfg(windows)]
    fn now(queue: &wgpu::Queue) -> Option<Moment> {
        let (mut ticks, mut qpc) = (0, 0);
        // SAFETY: the queue lives in the guard, and both pointers are to live locals.
        unsafe {
            let queue = queue.as_hal::<wgpu::hal::api::Dx12>()?;
            queue.as_raw().GetClockCalibration(&mut ticks, &mut qpc).ok()?;
        }
        Some(Moment { ticks, ns: aim_rt::clock::from_qpc(qpc as i64) })
    }

    #[cfg(not(windows))]
    fn now(_: &wgpu::Queue) -> Option<Moment> {
        None
    }

    /// When the GPU's clock said `ticks`, on ours.
    fn ours(self, ticks: u64, period: f64) -> u64 {
        let since = (i128::from(ticks) - i128::from(self.ticks)) as f64 * period;
        self.ns.saturating_add_signed(since as i64)
    }
}

const FREE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;
const SLOTS: usize = 4;

struct Slot {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    given: Option<Given>,
}

/// Times whole frames on the GPU. For benchmarks and the stats overlay only:
/// reading a result back allocates.
pub struct GpuTimer {
    queries: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    slots: [Slot; SLOTS],
    at: usize,
    /// Which pair of queries this frame writes, 0 or 1.
    pair: u32,
    /// The frame that wrote the other pair.
    before: Option<Given>,
    period: f64,
    queue: wgpu::Queue,
    clocks: Option<Moment>,
    /// When `clocks` was asked for.
    asked: u64,
}

impl GpuTimer {
    /// None when the card cannot time passes.
    pub fn new(gpu: &Gpu) -> Option<GpuTimer> {
        if !gpu.timestamps {
            return None;
        }
        let queries = gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("frame time"),
            ty: wgpu::QueryType::Timestamp,
            count: 4,
        });
        let buffer = |usage| {
            let desc = wgpu::BufferDescriptor { label: Some("frame time"), size: 16, usage, mapped_at_creation: false };
            gpu.device.create_buffer(&desc)
        };
        Some(GpuTimer {
            queries,
            resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            slots: std::array::from_fn(|_| Slot {
                buffer: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
                state: Arc::new(AtomicU8::new(FREE)),
                given: None,
            }),
            at: 0,
            pair: 0,
            before: None,
            period: gpu.queue.get_timestamp_period() as f64,
            queue: gpu.queue.clone(),
            clocks: None,
            asked: 0,
        })
    }

    /// For the frame's first pass, its last, or its only one.
    pub fn writes(&self, first: bool, last: bool) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: first.then_some(self.pair * 2),
            end_of_pass_write_index: last.then_some(self.pair * 2 + 1),
        }
    }

    /// After the last pass. Reads the frame before: Metal may resolve a pass's
    /// own times before the pass has ended.
    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        let slot = &self.slots[self.at];
        if slot.state.load(Ordering::Acquire) == FREE {
            let before = (1 - self.pair) * 2;
            encoder.resolve_query_set(&self.queries, before..before + 2, &self.resolved, 0);
            encoder.copy_buffer_to_buffer(&self.resolved, 0, &slot.buffer, 0, 16);
        }
    }

    /// After the submit: ask for the times of the frame before and take earlier ones.
    pub fn collect(&mut self, frame: Given, mut each: impl FnMut(Seen)) {
        self.pair = 1 - self.pair;
        let before = self.before.replace(frame);
        if now_ns().saturating_sub(self.asked) > CLOCKS_AGREE {
            (self.clocks, self.asked) = (Moment::now(&self.queue), now_ns());
        }
        let slot = &mut self.slots[self.at];
        if slot.state.compare_exchange(FREE, WAITING, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
            let state = slot.state.clone();
            slot.given = before;
            slot.buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                state.store(if result.is_ok() { READY } else { FAILED }, Ordering::Release);
            });
            self.at = (self.at + 1) % SLOTS;
        }
        for slot in &self.slots {
            match slot.state.load(Ordering::Acquire) {
                READY => {
                    if let (Some(times), Some(given)) = (read(&slot.buffer), slot.given)
                        && let Some(seen) = see(times, self.period, given, self.clocks)
                    {
                        each(seen);
                    }
                    slot.buffer.unmap();
                    slot.state.store(FREE, Ordering::Release);
                }
                FAILED => slot.state.store(FREE, Ordering::Release),
                _ => {}
            }
        }
    }
}

/// The GPU's clock at a frame's begin and end.
fn read(buffer: &wgpu::Buffer) -> Option<[u64; 2]> {
    let mapped = buffer.slice(..).get_mapped_range().ok()?;
    let word = |at: usize| Some(u64::from_le_bytes(mapped.get(at..at + 8)?.try_into().ok()?));
    Some([word(0)?, word(8)?])
}

fn see([begin, end]: [u64; 2], period: f64, given: Given, clocks: Option<Moment>) -> Option<Seen> {
    let took = between(begin, end, period)?;
    let ours = |ticks| clocks.map(|c| c.ours(ticks, period));
    Some(Seen {
        took,
        waited: ours(begin).map(|t| t.saturating_sub(given.submitted)),
        since_report: ours(end).zip(given.report).map(|(t, report)| t.saturating_sub(report)),
    })
}

/// None when there is no telling: Metal writes all ones for a time it could not take.
fn between(begin: u64, end: u64, period: f64) -> Option<u64> {
    let ticks = end.checked_sub(begin).filter(|_| end != u64::MAX)?;
    Some((ticks as f64 * period) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_followed_from_the_report_to_the_gpu() {
        let given = Given { submitted: 1_000_500, report: Some(1_000_000) };
        // 10 ns a tick; tick 5,000 was at 1,000,000 ns.
        let clocks = Moment { ticks: 5_000, ns: 1_000_000 };
        let seen = Seen { took: 2_000, waited: Some(300), since_report: Some(2_800) };
        assert_eq!(see([5_080, 5_280], 10.0, given, Some(clocks)), Some(seen));
        // A moment that was taken after the frame does as well.
        let later = Moment { ticks: 6_000, ns: 1_010_000 };
        assert_eq!(see([5_080, 5_280], 10.0, given, Some(later)), Some(seen));
        assert_eq!(see([5_080, 5_280], 10.0, given, None), Some(Seen { waited: None, since_report: None, ..seen }));
        assert_eq!(see([5_080, u64::MAX], 10.0, given, Some(clocks)), None);
    }

    #[test]
    fn a_time_the_gpu_could_not_take_is_none() {
        assert_eq!(between(100, 350, 2.0), Some(500));
        assert_eq!(between(100, u64::MAX, 1.0), None);
        assert_eq!(between(u64::MAX, 100, 1.0), None);
        assert_eq!(between(u64::MAX, u64::MAX, 1.0), None);
    }
}
