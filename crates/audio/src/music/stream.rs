//! Songs come from their files bit by bit, for a whole one as samples is a lot of memory. One thread
//! reads and decodes them, into a ring for each deck that the mixer empties.

use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use aim_rt::spsc::{self, Consumer, Producer};
use nanomp3::{Channels, Reader};

use super::resample::Resampler;

/// So many samples are ready ahead, more than a second: a map being read may keep the disk busy.
const RING: usize = 1 << 16;
/// The reader looks after the rings this often.
const LOOKS: Duration = Duration::from_millis(120);
/// It fills them in parts of so many samples.
const PART: usize = 4096;

/// What both ends and the player know of a song that is being played.
pub(crate) struct Flow {
    /// Samples that were put into the ring.
    pub made: AtomicU64,
    /// Seconds of the whole song, 0 until it is known.
    long: AtomicU32,
    /// Everything there is has been made, and everything was heard.
    pub over: AtomicBool,
    pub end: AtomicBool,
    fail: AtomicBool,
    /// Seconds into the song that are being heard, and where in it this began.
    at: AtomicU32,
    pub from: f32,
}

impl Flow {
    pub fn at(&self) -> f32 {
        f32::from_bits(self.at.load(Relaxed))
    }

    pub fn set_at(&self, seconds: f32) {
        self.at.store(seconds.to_bits(), Relaxed);
    }

    pub fn ended(&self) -> bool {
        self.end.load(Relaxed)
    }

    pub fn failed(&self) -> bool {
        self.fail.load(Relaxed)
    }

    /// Endless until it is known.
    pub fn long(&self) -> f32 {
        match f32::from_bits(self.long.load(Relaxed)) {
            0.0 => f32::INFINITY,
            long => long,
        }
    }
}

impl Flow {
    fn new(from: f32) -> Arc<Flow> {
        Arc::new(Flow {
            made: AtomicU64::new(0),
            long: AtomicU32::new(0),
            over: AtomicBool::new(false),
            end: AtomicBool::new(false),
            fail: AtomicBool::new(false),
            at: AtomicU32::new(from.to_bits()),
            from,
        })
    }
}

/// The mixer's end of it.
pub(crate) struct Stream {
    pub ring: Consumer<[f32; 2]>,
    pub flow: Arc<Flow>,
    pub taken: u64,
    /// Of the output it was made for.
    pub rate: u32,
}

impl Stream {
    /// How many samples are there, and whether that is all.
    pub fn left(&self) -> (u64, bool) {
        let over = self.flow.over.load(Acquire);
        (self.flow.made.load(Acquire) - self.taken, over)
    }
}

struct Open {
    /// Whose it is: another one for the same deck takes its place.
    deck: usize,
    /// None: nothing is to be read for this deck any more.
    what: Option<Source>,
}

pub(crate) struct Source {
    file: PathBuf,
    /// It goes round, so many seconds of it, without a seam.
    round: Option<f32>,
    ring: Producer<[f32; 2]>,
    flow: Arc<Flow>,
    rate: u32,
}

/// A file that is being read.
struct Reading {
    deck: usize,
    reader: Reader<BufReader<File>, f32>,
    stereo: bool,
    /// Where it goes back to and where from, in samples of the file, and where we are.
    round: Option<(u64, u64)>,
    at: u64,
    turn: Resampler,
    source: Source,
    /// Made already, but the ring was full.
    late: Vec<[f32; 2]>,
    sent: usize,
    /// That is the last of it.
    done: bool,
}

/// What an MP3 has before its beginning, where it does not say so.
const PAD: f32 = 1105.0 / 48_000.0;

impl Reading {
    fn open(deck: usize, source: Source) -> Result<Reading, (Source, String)> {
        let open = || {
            let file = File::open(&source.file).map_err(|e| e.to_string())?;
            let mut reader = Reader::<_, f32>::new(BufReader::new(file)).map_err(|e| format!("{e:?}"))?;
            let rate = reader.sample_rate();
            let channels = reader.channels().ok_or("nothing in it")?;
            let total = reader.total_samples().ok_or("no length")?;
            let long = total as f32 / rate as f32;
            let round = source.round.map(|round| {
                let from = if long > round + 0.005 { (PAD * rate as f32) as u64 } else { 0 };
                (from, (from + (round * rate as f32).round() as u64).min(total))
            });
            let at = round.map_or((source.flow.from * rate as f32) as u64, |(from, _)| from);
            if at > 0 {
                reader.seek(at).map_err(|e| format!("{e:?}"))?;
            }
            Ok::<_, String>((reader, channels == Channels::Stereo, round, at, rate, long))
        };
        match open() {
            Ok((reader, stereo, round, at, rate, long)) => {
                source.flow.long.store(long.to_bits(), Relaxed);
                let turn = Resampler::new(rate, source.rate);
                Ok(Reading { deck, reader, stereo, round, at, turn, source, late: Vec::new(), sent: 0, done: false })
            }
            Err(e) => Err((source, e)),
        }
    }

    /// Makes as much as there is room for. False: there is no more to make.
    fn fill(&mut self) -> bool {
        loop {
            while let Some(next) = self.late.get(self.sent) {
                if self.source.ring.push(*next).is_err() {
                    return true;
                }
                self.sent += 1;
                self.source.flow.made.fetch_add(1, Release);
            }
            self.late.clear();
            self.sent = 0;
            if self.done {
                self.source.flow.over.store(true, Release);
                return false;
            }
            if !self.more() {
                self.turn.finish(&mut self.late);
                self.done = true;
            }
        }
    }

    /// Decodes the next part. False: the song is over.
    fn more(&mut self) -> bool {
        let mut part = [0.0f32; PART];
        let each = if self.stereo { 2 } else { 1 };
        let mut want = PART / each;
        if let Some((_, to)) = self.round {
            want = want.min((to - self.at) as usize);
        }
        let got = self.reader.read(&mut part[..want * each]).unwrap_or(0) / each;
        let frames: Vec<[f32; 2]> = part[..got * each].chunks_exact(each).map(|v| [v[0], v[each - 1]]).collect();
        self.turn.take(&frames, &mut self.late);
        self.at += got as u64;
        match self.round {
            Some((from, to)) if got == 0 || self.at >= to => {
                self.at = from;
                got > 0 && self.reader.seek(from).is_ok()
            }
            _ => got > 0,
        }
    }
}

fn read(asks: Receiver<Open>) {
    let mut all: Vec<Reading> = Vec::new();
    loop {
        let ask = if all.is_empty() {
            asks.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            asks.recv_timeout(LOOKS)
        };
        match ask {
            Ok(Open { deck, what }) => {
                all.retain(|r| r.deck != deck);
                match what.map(|source| Reading::open(deck, source)) {
                    Some(Ok(reading)) => all.push(reading),
                    Some(Err((source, e))) => {
                        eprintln!("No music {}: {e}", source.file.display());
                        source.flow.fail.store(true, Relaxed);
                    }
                    None => {}
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        all.retain_mut(Reading::fill);
    }
}

/// The reader's other end. Its thread begins with the first song, and ends when nobody has one of
/// these any more.
#[derive(Clone)]
pub(crate) struct Opens(Sender<Open>);

impl Opens {
    pub fn new() -> Opens {
        let (line, asks) = channel();
        if let Err(e) = thread::Builder::new().name("music".into()).spawn(move || read(asks)) {
            eprintln!("No music: {e}");
        }
        Opens(line)
    }

    /// Begins to read a song for this deck, from so many seconds on.
    pub fn open(&self, deck: usize, file: PathBuf, from: f32, round: Option<f32>, rate: u32) -> Box<Stream> {
        let (ring, heard) = spsc::channel(RING);
        let flow = Flow::new(from);
        let source = Source { file, round, ring, flow: flow.clone(), rate };
        if self.0.send(Open { deck, what: Some(source) }).is_err() {
            flow.fail.store(true, Relaxed);
        }
        Box::new(Stream { ring: heard, flow, taken: 0, rate })
    }

    pub fn close(&self, deck: usize) {
        let _ = self.0.send(Open { deck, what: None });
    }
}

/// One without a file: what `v` says for each sample, and the end that fills its ring.
#[cfg(test)]
pub(super) fn made_of(from: f32, rate: u32, n: u64, v: impl Fn(u64) -> f32) -> (Box<Stream>, Feed) {
    let (ring, heard) = spsc::channel(RING);
    let flow = Flow::new(from);
    let mut feed = Feed { ring, flow: flow.clone() };
    feed.give(0, n, v);
    (Box::new(Stream { ring: heard, flow, taken: 0, rate }), feed)
}

#[cfg(test)]
pub(super) struct Feed {
    ring: Producer<[f32; 2]>,
    flow: Arc<Flow>,
}

#[cfg(test)]
impl Feed {
    pub fn give(&mut self, from: u64, n: u64, v: impl Fn(u64) -> f32) {
        for i in from..from + n {
            assert!(self.ring.push([v(i); 2]).is_ok(), "more than the ring holds");
            self.flow.made.fetch_add(1, Release);
        }
    }

    pub fn over(&self) {
        self.flow.over.store(true, Release);
    }
}
