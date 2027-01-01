//! Shared-mode WASAPI at the smallest period the driver offers, often 2.7 ms
//! where the ordinary path has 10. Other programs keep their sound.

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, IAudioClient3, IAudioClock, IAudioRenderClient, IMMDevice, IMMDeviceEnumerator,
    MMDeviceEnumerator, WAVEFORMATEX, WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, CreateEventW, WaitForSingleObject,
};
use windows::core::{Error, HSTRING, Result, w};

use aim_rt::clock::now_ns;

use crate::output::{Event, Info, Lease};

/// Without a wake-up for this long, the device is not running.
const SILENT_MS: u32 = 500;
/// How often to look whether the user picked another device.
const LOOK_NS: u64 = 2_000_000_000;

/// Stops the thread when dropped.
pub struct Stream {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// `device`: the one to play on, or None for wherever Windows plays. Gives the lease back when
/// this machine cannot do it.
pub fn start(
    lease: Lease,
    events: mpsc::Sender<Event>,
    device: Option<cpal::DeviceId>,
) -> std::result::Result<(Stream, Info), Lease> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready, answer) = mpsc::channel();
    let flag = stop.clone();
    let thread = std::thread::Builder::new().name("audio output".into()).spawn(move || {
        // SAFETY: this thread's own COM apartment, closed below after the
        // last COM object is gone.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        play(lease, ready, &flag, &events, device.as_ref().map(cpal::DeviceId::id));
        if com {
            // SAFETY: pairs with the successful call above.
            unsafe { CoUninitialize() };
        }
    });
    let mut stream = Stream { stop, thread: thread.ok() };
    match answer.recv() {
        Ok(Ok(info)) => Ok((stream, info)),
        Ok(Err(lease)) => {
            if let Some(thread) = stream.thread.take() {
                let _ = thread.join();
            }
            Err(lease)
        }
        // The thread could not even start; the lease went with it, and its
        // mixer is on the way back.
        Err(_) => Ok((stream, Info { backend: "none", rate: 0, buffer: 0 })),
    }
}

type Ready = mpsc::Sender<std::result::Result<Info, Lease>>;

fn play(mut lease: Lease, ready: Ready, stop: &AtomicBool, events: &mpsc::Sender<Event>, device: Option<&str>) {
    let output = match Output::open(device) {
        Ok(output) => output,
        Err(_) => {
            let _ = ready.send(Err(lease));
            return;
        }
    };
    lease.set_rate(output.rate);
    // Some drivers open and then refuse to play. Then the ordinary way may still do.
    if output.begin(&mut lease).is_err() {
        drop(output);
        let _ = ready.send(Err(lease));
        return;
    }
    let _ = ready.send(Ok(Info { backend: "WASAPI low latency", rate: output.rate, buffer: output.period }));
    if output.run(&mut lease, stop).is_err() || !stop.load(Ordering::Relaxed) {
        let _ = events.send(Event::Reopen);
    }
}

/// The id of the device Windows plays on now.
fn default_device() -> Result<(IMMDevice, Vec<u16>)> {
    // SAFETY: COM is ready on this thread; the id string is copied before it
    // is freed, once.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = all.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let id = device.GetId()?;
        let copy = id.as_wide().to_vec();
        CoTaskMemFree(Some(id.0.cast()));
        Ok((device, copy))
    }
}

/// The device with this id, which is the system's own word for it.
fn device_called(id: &str) -> Result<IMMDevice> {
    // SAFETY: COM is ready on this thread; the string lives through the call.
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDevice(&HSTRING::from(id))
    }
}

struct Output {
    client: IAudioClient3,
    writer: IAudioRenderClient,
    /// What has been heard so far, and in which steps it counts in a second.
    clock: IAudioClock,
    steps: u64,
    /// Frames handed over so far.
    written: Cell<u64>,
    event: HANDLE,
    /// The default device it plays on, to notice when that changes. None: the player picked one.
    device: Option<Vec<u16>>,
    rate: u32,
    channels: usize,
    period: u32,
    buffer: u32,
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: our own event, closed once, after the client that uses it
        // has stopped.
        unsafe {
            let _ = self.client.Stop();
            let _ = CloseHandle(self.event);
        }
    }
}

/// Whether a mix format is 32-bit floats.
///
/// # Safety
/// `format` must point to a whole format, extension included.
unsafe fn is_float(format: *const WAVEFORMATEX) -> bool {
    // SAFETY: the caller's promise; the extension is only read when the tag
    // says it is there. The structs are packed, so fields are copied out.
    unsafe {
        let head = *format;
        match head.wFormatTag as u32 {
            WAVE_FORMAT_IEEE_FLOAT => head.wBitsPerSample == 32,
            WAVE_FORMAT_EXTENSIBLE => {
                let sub = (*format.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat;
                sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT && head.wBitsPerSample == 32
            }
            _ => false,
        }
    }
}

impl Output {
    fn open(device: Option<&str>) -> Result<Output> {
        let (device, id) = match device {
            Some(id) => (device_called(id)?, None),
            None => default_device().map(|(device, id)| (device, Some(id)))?,
        };
        // SAFETY: COM calls with live arguments. The format belongs to us
        // until it is freed at the end, on every path.
        unsafe {
            let client: IAudioClient3 = device.Activate(CLSCTX_ALL, None)?;
            let format = client.GetMixFormat()?;
            let result = Output::with_format(client, format, id);
            CoTaskMemFree(Some(format.cast()));
            result
        }
    }

    /// # Safety
    /// `format` must be the client's own mix format.
    unsafe fn with_format(
        client: IAudioClient3,
        format: *const WAVEFORMATEX,
        device: Option<Vec<u16>>,
    ) -> Result<Output> {
        // SAFETY: `format` by the caller's promise, the rest is ours.
        unsafe {
            if !is_float(format) {
                return Err(Error::empty());
            }
            let (rate, channels) = ((*format).nSamplesPerSec, (*format).nChannels as usize);
            let (mut usual, mut step, mut least, mut most) = (0, 0, 0, 0);
            client.GetSharedModeEnginePeriod(format, &mut usual, &mut step, &mut least, &mut most)?;
            client.InitializeSharedAudioStream(AUDCLNT_STREAMFLAGS_EVENTCALLBACK, least, format, None)?;
            let buffer = client.GetBufferSize()?;
            let writer = client.GetService()?;
            let clock: IAudioClock = client.GetService()?;
            let steps = clock.GetFrequency()?.max(1);
            let event = CreateEventW(None, false, false, None)?;
            let written = Cell::new(0);
            let output =
                Output { client, writer, clock, steps, written, event, device, rate, channels, period: least, buffer };
            output.client.SetEventHandle(event)?;
            Ok(output)
        }
    }

    /// When the next frame we hand over is heard, on `aim_rt::clock`: the driver says which one was
    /// heard when, the ones after it follow at their rate.
    fn heard(&self) -> i64 {
        let handed = self.written.get() as f64 / f64::from(self.rate);
        let (mut at, mut when) = (0, 0);
        // SAFETY: a plain call; both places are ours and live through it.
        let told = unsafe { self.clock.GetPosition(&mut at, Some(&mut when)) };
        // Before the first one was heard there is no time to it.
        let (at, when) = if told.is_ok() && at > 0 { (at, when * 100) } else { (0, now_ns()) };
        when as i64 + ((handed - at as f64 / self.steps as f64) * 1e9) as i64
    }

    /// Fill the queue up to `target` frames.
    fn fill(&self, lease: &mut Lease, target: u32) -> Result<()> {
        // SAFETY: the pointer is valid for `free` frames until it is released,
        // and nothing else writes there.
        unsafe {
            let free = target.min(self.buffer).saturating_sub(self.client.GetCurrentPadding()?);
            if free > 0 {
                let to = self.writer.GetBuffer(free)?;
                let out = std::slice::from_raw_parts_mut(to.cast::<f32>(), free as usize * self.channels);
                lease.render(out, self.channels, self.heard());
                self.writer.ReleaseBuffer(free, 0)?;
                self.written.set(self.written.get() + u64::from(free));
            }
        }
        Ok(())
    }

    /// The first sound, and the clock runs.
    fn begin(&self, lease: &mut Lease) -> Result<()> {
        self.fill(lease, self.period * 2)?;
        // SAFETY: a plain call on a ready client.
        unsafe { self.client.Start() }
    }

    /// Play until told to stop, or until the user changes the device.
    fn run(&self, lease: &mut Lease, stop: &AtomicBool) -> Result<()> {
        let mut task = 0;
        // SAFETY: affects this thread only; undone at the end.
        let boost = unsafe { AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task) };
        let result = self.periods(lease, stop);
        if let Ok(boost) = boost {
            // SAFETY: the handle from above.
            let _ = unsafe { AvRevertMmThreadCharacteristics(boost) };
        }
        result
    }

    fn periods(&self, lease: &mut Lease, stop: &AtomicBool) -> Result<()> {
        // One period waiting while the next is made; one more after every
        // time we were too late for that.
        let mut target = self.period * 2;
        let mut looked = now_ns();
        while !stop.load(Ordering::Relaxed) {
            // SAFETY: the event lives as long as `self`.
            if unsafe { WaitForSingleObject(self.event, SILENT_MS) } != WAIT_OBJECT_0 {
                return Err(Error::empty());
            }
            // SAFETY: a plain call.
            if unsafe { self.client.GetCurrentPadding()? } == 0 {
                target = (target + self.period).min(self.buffer);
            }
            self.fill(lease, target)?;
            if let Some(device) = &self.device
                && now_ns() - looked > LOOK_NS
            {
                looked = now_ns();
                if default_device().is_ok_and(|(_, id)| id != *device) {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}
