//! Opening the sound card and keeping it open.

use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, ErrorKind, SampleFormat, SupportedBufferSize};

use aim_rt::clock::now_ns;

use crate::bank::Bank;
use crate::devices;
use crate::mixer::Mixer;
use crate::speaker::{Speaker, mixer};

/// Try again this long after the last device went away.
const RETRY: Duration = Duration::from_secs(2);
/// The smallest buffers that play without gaps on ordinary machines, in
/// samples. Doubled after every gap the system reports.
const SMALLEST: u32 = if cfg!(target_os = "macos") { 128 } else { 256 };
const LARGEST: u32 = 2048;

/// What the output turned out to be, for the settings screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// Which system interface plays it.
    pub backend: &'static str,
    pub rate: u32,
    /// Samples in one buffer: the most a sound waits for its turn.
    pub buffer: u32,
}

/// Keeps the sound playing. Dropping it stops the output.
pub struct Audio {
    events: mpsc::Sender<Event>,
    thread: Option<JoinHandle<()>>,
    shown: Arc<Mutex<Shown>>,
}

/// What the thread has found out.
#[derive(Default)]
struct Shown {
    info: Option<Info>,
    /// Until somebody takes them.
    outputs: Option<Vec<String>>,
}

pub(crate) enum Event {
    /// The device is gone or changed: open the current one.
    Reopen,
    /// It played a gap: the buffer is too small for this machine.
    Gap,
    /// Play on this one from now on. None: wherever the system does.
    Pick(Option<String>),
    /// List the outputs.
    Look,
    Stop,
}

/// Start the output on the device of this name. Without one it is the system's default, and
/// follows that. Without any device there is silence, never an error.
pub fn open(bank: Arc<Bank>, device: Option<String>) -> std::io::Result<(Audio, Speaker)> {
    let (speaker, mixer) = mixer(bank, 48_000);
    let mixer = Box::new(mixer);
    let (sender, events) = mpsc::channel();
    let shown = Arc::new(Mutex::new(Shown::default()));
    let mut keeper = Keeper { sender: sender.clone(), events, shown: shown.clone(), wanted: device };
    let thread = std::thread::Builder::new().name("audio".into()).spawn(move || keeper.keep_open(mixer))?;
    Ok((Audio { events: sender, thread: Some(thread), shown }, speaker))
}

impl Audio {
    /// None while no device is open.
    pub fn info(&self) -> Option<Info> {
        self.shown.lock().unwrap_or_else(PoisonError::into_inner).info.clone()
    }

    /// Play on the device of this name, and on the default one while it is not there.
    pub fn pick(&self, device: Option<String>) {
        let _ = self.events.send(Event::Pick(device));
    }

    /// Have the outputs listed. The sound goes on meanwhile.
    pub fn look(&self) {
        let _ = self.events.send(Event::Look);
    }

    /// The names of the outputs, once after each `look`. Never waits.
    pub fn take_outputs(&self) -> Option<Vec<String>> {
        self.shown.try_lock().ok()?.outputs.take()
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.events.send(Event::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The mixer while a callback has it. It comes back when the system lets go
/// of the callback, whenever that is.
pub(crate) struct Lease {
    mixer: Option<Box<Mixer>>,
    back: mpsc::Sender<Box<Mixer>>,
}

impl Lease {
    /// `_heard`: when its first sample is heard. Nothing of ours plays to a beat.
    pub fn render(&mut self, out: &mut [f32], channels: usize, _heard: i64) {
        if let Some(mixer) = &mut self.mixer {
            mixer.render(out, channels);
        }
    }

    #[cfg(windows)]
    pub fn set_rate(&mut self, rate: u32) {
        if let Some(mixer) = &mut self.mixer {
            mixer.set_rate(rate);
        }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(mixer) = self.mixer.take() {
            let _ = self.back.send(mixer);
        }
    }
}

/// Everything the thread that keeps the sound open knows.
struct Keeper {
    sender: mpsc::Sender<Event>,
    events: mpsc::Receiver<Event>,
    shown: Arc<Mutex<Shown>>,
    /// The device the player picked.
    wanted: Option<String>,
}

impl Keeper {
    fn keep_open(&mut self, mut mixer: Box<Mixer>) {
        let (back, returned) = mpsc::channel();
        let mut smallest = SMALLEST;
        loop {
            let lease = Lease { mixer: Some(mixer), back: back.clone() };
            let device = self.wanted.as_deref().and_then(devices::find);
            let missing = self.wanted.is_some() && device.is_none();
            let stream = start(lease, self.sender.clone(), smallest, device);
            self.show(|s| s.info = stream.as_ref().map(|s| s.1.clone()));
            let event = self.wait(stream.is_some(), missing);
            drop(stream);
            self.show(|s| s.info = None);
            match event {
                Event::Stop => return,
                Event::Gap => smallest = (smallest * 2).min(LARGEST),
                Event::Pick(device) => self.wanted = device,
                Event::Reopen | Event::Look => {}
            }
            // Two seconds are ample; past that the system still holds it.
            let Ok(m) = returned.recv_timeout(RETRY) else { return };
            mixer = m;
            // What the last stream still had to say no longer matters.
            while let Ok(event) = self.events.try_recv() {
                match event {
                    Event::Stop => return,
                    Event::Pick(device) => self.wanted = device,
                    Event::Look => self.list(),
                    Event::Gap | Event::Reopen => {}
                }
            }
        }
    }

    /// Until there is a reason to open the output again. `missing`: it plays, but not where the
    /// player wants it to.
    fn wait(&self, playing: bool, missing: bool) -> Event {
        loop {
            let event = if playing && !missing {
                self.events.recv().unwrap_or(Event::Stop)
            } else {
                match self.events.recv_timeout(RETRY) {
                    Ok(event) => event,
                    Err(_) if playing && self.wanted.as_deref().and_then(devices::find).is_none() => continue,
                    Err(_) => Event::Reopen,
                }
            };
            match event {
                Event::Look => self.list(),
                Event::Pick(device) if device == self.wanted => {}
                other => return other,
            }
        }
    }

    fn list(&self) {
        let names = devices::names();
        self.show(|s| s.outputs = Some(names));
    }

    fn show(&self, change: impl FnOnce(&mut Shown)) {
        change(&mut self.shown.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

/// A running output; dropping it stops it.
type Running = (Box<dyn std::any::Any>, Info);

/// On `device`, else on the default one.
fn start(lease: Lease, events: mpsc::Sender<Event>, smallest: u32, device: Option<Device>) -> Option<Running> {
    #[cfg(windows)]
    let lease = match crate::wasapi::start(lease, events.clone(), device.as_ref().and_then(|d| d.id().ok())) {
        Ok((stream, info)) => return Some((Box::new(stream), info)),
        // Before Windows 10, or a driver without small periods.
        Err(lease) => lease,
    };
    start_cpal(lease, events, smallest, device.or_else(|| cpal::default_host().default_output_device())?)
}

fn start_cpal(mut lease: Lease, events: mpsc::Sender<Event>, smallest: u32, device: Device) -> Option<Running> {
    let offered = device.default_output_config().ok()?;
    let buffer = match offered.buffer_size() {
        SupportedBufferSize::Range { min, max } => Some(smallest.clamp(*min, (*max).max(*min))),
        SupportedBufferSize::Unknown => None,
    };
    let mut config = offered.config();
    config.buffer_size = buffer.map_or(BufferSize::Default, BufferSize::Fixed);
    if let Some(mixer) = &mut lease.mixer {
        mixer.set_rate(config.sample_rate);
    }
    let channels = config.channels as usize;
    let info = Info {
        backend: "system default",
        rate: config.sample_rate,
        buffer: buffer.unwrap_or(config.sample_rate / 100),
    };
    // Every current system mixes in floats; the rest go through a copy.
    let stream = if offered.sample_format() == SampleFormat::F32 {
        let play = move |out: &mut [f32], info: &cpal::OutputCallbackInfo| lease.render(out, channels, heard(info));
        device.build_output_stream(config, play, watch(events), None)
    } else if offered.sample_format() == SampleFormat::I16 {
        let mut floats = vec![0f32; LARGEST as usize * 4 * channels];
        let long = 1_000_000_000 / i64::from(config.sample_rate.max(1));
        let play = move |out: &mut [i16], info: &cpal::OutputCallbackInfo| {
            let mut heard = heard(info);
            for part in out.chunks_mut(floats.len()) {
                let floats = &mut floats[..part.len()];
                lease.render(floats, channels, heard);
                heard += (part.len() / channels.max(1)) as i64 * long;
                for (to, from) in part.iter_mut().zip(floats.iter()) {
                    *to = (*from * 32767.0) as i16;
                }
            }
        };
        device.build_output_stream(config, play, watch(events), None)
    } else {
        return None;
    };
    let stream = stream.ok()?;
    stream.play().ok()?;
    Some((Box::new(stream), info))
}

/// When the first sample of this buffer is heard, as the system says it.
fn heard(info: &cpal::OutputCallbackInfo) -> i64 {
    let at = info.timestamp();
    (now_ns() + at.playback.saturating_duration_since(at.callback).as_nanos() as u64) as i64
}

/// What to do about a stream's complaints.
fn watch(events: mpsc::Sender<Event>) -> impl FnMut(cpal::Error) + Send + 'static {
    move |error| {
        let event = match error.kind() {
            ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated | ErrorKind::DeviceChanged => Event::Reopen,
            ErrorKind::Xrun => Event::Gap,
            _ => return,
        };
        let _ = events.send(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_callback_gives_the_mixer_back() {
        let (back, returned) = mpsc::channel();
        let (_speaker, mixer) = mixer(Arc::new(Bank::silent()), 48_000);
        let mut lease = Lease { mixer: Some(Box::new(mixer)), back };
        lease.render(&mut [0.0; 64], 2, 0);
        drop(lease);
        assert_eq!(returned.try_recv().map(|m| m.rate()), Ok(48_000));
    }

    /// Opens the real outputs one after another and plays nothing on them:
    /// `cargo test -p ig-audio -- --ignored --nocapture`.
    #[test]
    #[ignore = "needs a sound card"]
    fn every_output_of_this_machine_opens() {
        let (audio, _speaker) = open(Arc::new(Bank::silent()), Some("not there".into())).unwrap();
        let soon = |what: &mut dyn FnMut() -> bool| {
            (0..60).any(|_| {
                std::thread::sleep(Duration::from_millis(50));
                what()
            })
        };
        assert!(soon(&mut || audio.info().is_some()), "the default one stands in");
        audio.look();
        let mut names = Vec::new();
        assert!(soon(&mut || audio.take_outputs().map(|n| names = n).is_some()));
        for name in names {
            audio.pick(Some(name.clone()));
            let opened = soon(&mut || audio.info().is_some());
            println!("{name}: {opened} {:?}", audio.info());
        }
    }
}
