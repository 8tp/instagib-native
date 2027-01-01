//! Two songs at a time and how loud each is: `src/music/decks.ts`. The game thread's end is a
//! [`Board`], the mixer's a [`Pair`]. The songs have one pair, the music of the games hall another.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::*};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use super::stream::{Flow, Opens, Stream};
use crate::filter::Filter;
use crate::voice::{BLOCK, Glide};

/// A deck that has to be silent at once still takes so long, in seconds.
const AT_ONCE: f32 = 0.012;
/// Samples over which one falls silent that is not read fast enough, and that it waits for then.
const STARVES: u64 = 256;
const FED: u64 = 4800;

pub(crate) enum Order {
    Load(usize, Box<Stream>),
    Play(usize),
    /// Once it is silent.
    Pause(usize),
    Drop(usize),
    Fade {
        deck: usize,
        to: f32,
        seconds: f32,
    },
    /// When this deck has come so far in its song, in seconds, the other one begins and it goes.
    Cross {
        deck: usize,
        at: f64,
        seconds: f32,
    },
    Stay,
}

/// What an order is about: a later one of its kind takes its place.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Another song, or none: nothing that was said to the deck before counts.
    Song,
    Runs,
    Level,
    /// From one deck to the other.
    Change,
}

impl Order {
    fn about(&self) -> (Option<usize>, Kind) {
        match self {
            Order::Load(deck, _) | Order::Drop(deck) => (Some(*deck), Kind::Song),
            Order::Play(deck) | Order::Pause(deck) => (Some(*deck), Kind::Runs),
            Order::Fade { deck, .. } => (Some(*deck), Kind::Level),
            Order::Cross { deck, .. } => (Some(*deck), Kind::Change),
            Order::Stay => (None, Kind::Change),
        }
    }
}

/// What both of them go through, each with the seconds it takes to get most of the way there.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Knob {
    Level,
    /// A second level, for when something else has to be heard.
    Share,
    /// Nothing above it comes through.
    Hz,
    /// Less around 300 Hz, in decibels: where the steps of others are.
    Steps,
}

type Knobs = [[AtomicU32; 2]; 4];

/// Where the steps are, and how wide.
const STEPS: f32 = 300.0;
const WIDE: f32 = 0.35;
pub(super) const OPEN: f32 = 20_000.0;

#[derive(Clone, Default)]
struct Plays {
    name: String,
    round: Option<f32>,
    runs: bool,
    to: f32,
}

/// The game thread's end.
pub(crate) struct Board {
    opens: Option<Opens>,
    root: PathBuf,
    line: SyncSender<Order>,
    back: Receiver<Box<Stream>>,
    /// What there was no room for, as when no device is open.
    late: VecDeque<Order>,
    knobs: Arc<Knobs>,
    flows: [Option<Arc<Flow>>; 2],
    /// What is on each deck, for when it has to be read anew.
    plays: [Plays; 2],
    made_for: u32,
    /// How often one song was changed over into the next, and how often we know of.
    turns: Arc<AtomicU32>,
    known: u32,
    rate: Arc<AtomicU32>,
}

/// The mixer's end.
pub(crate) struct Pair {
    decks: [Deck; 2],
    line: Receiver<Order>,
    back: SyncSender<Box<Stream>>,
    knobs: Arc<Knobs>,
    now: [Glide; 4],
    heard: [f32; 2],
    low: Filter,
    q: f32,
    dip: Filter,
    cross: Option<(usize, f64, f32)>,
    turns: Arc<AtomicU32>,
}

/// The two ends. `q`: of the filter that makes it dull, in decibels.
pub(crate) fn pair(rate: Arc<AtomicU32>, q: f32) -> (Board, Pair) {
    let (line, orders) = sync_channel(64);
    let (back, used) = sync_channel(64);
    let knobs: Arc<Knobs> = Arc::new([0.0, 1.0, OPEN, 0.0].map(|v: f32| [v, 0.0].map(|v| AtomicU32::new(v.to_bits()))));
    let turns = Arc::new(AtomicU32::new(0));
    let board = Board {
        opens: None,
        root: PathBuf::new(),
        line,
        back: used,
        late: VecDeque::new(),
        knobs: knobs.clone(),
        flows: [None, None],
        plays: Default::default(),
        made_for: 0,
        turns: turns.clone(),
        known: 0,
        rate,
    };
    let pair = Pair {
        decks: [Deck::default(), Deck::default()],
        line: orders,
        back,
        knobs,
        now: [0.0, 1.0, OPEN, 0.0].map(Glide::at),
        heard: [0.0; 2],
        low: Filter::open(),
        q,
        dip: Filter::open(),
        cross: None,
        turns,
    };
    (board, pair)
}

impl Board {
    /// The folder the songs are in.
    pub fn at(&mut self, root: PathBuf) {
        self.root = root;
    }

    fn send(&mut self, order: Order) {
        // Without a device nobody takes them: of what waits only the last word for each deck counts.
        let (deck, kind) = order.about();
        self.late.retain(|old| {
            let (theirs, what) = old.about();
            let same = deck == theirs;
            !(kind == Kind::Song && same || kind == what && (same || kind == Kind::Change))
        });
        self.late.push_back(order);
        self.tend();
    }

    /// Every now and then: gives on what had to wait, and frees what was heard.
    pub fn tend(&mut self) {
        let rate = self.rate.load(Relaxed);
        if std::mem::replace(&mut self.made_for, rate) != rate {
            self.again();
        }
        while self.back.try_recv().is_ok() {}
        while let Some(next) = self.late.pop_front() {
            if let Err(TrySendError::Full(next) | TrySendError::Disconnected(next)) = self.line.try_send(next) {
                self.late.push_front(next);
                break;
            }
        }
    }

    /// The output has another rate now: both songs go on where they are.
    fn again(&mut self) {
        for deck in 0..2 {
            let Some(at) = self.flows[deck].as_ref().map(|f| f.at()) else { continue };
            let Plays { name, round, runs, to } = self.plays[deck].clone();
            self.load(deck, &name, at, round);
            self.fade(deck, to, 0.25);
            if runs {
                self.play(deck);
            }
        }
    }

    /// A file of ours, silent until it is faded in. `round`: it goes round, so many seconds of it.
    pub fn load(&mut self, deck: usize, name: &str, from: f32, round: Option<f32>) {
        let file = self.root.join(format!("{name}.mp3"));
        let opens = self.opens.get_or_insert_with(Opens::new);
        self.made_for = self.rate.load(Relaxed);
        let stream = opens.open(deck, file, from, round, self.made_for);
        self.flows[deck] = Some(stream.flow.clone());
        self.plays[deck] = Plays { name: name.into(), round, runs: false, to: 0.0 };
        self.send(Order::Load(deck, stream));
    }

    pub fn play(&mut self, deck: usize) {
        self.plays[deck].runs = true;
        self.send(Order::Play(deck));
    }

    pub fn pause(&mut self, deck: usize) {
        self.plays[deck].runs = false;
        self.send(Order::Pause(deck));
    }

    pub fn drop(&mut self, deck: usize) {
        if self.flows[deck].take().is_some() {
            if let Some(opens) = &self.opens {
                opens.close(deck);
            }
            self.send(Order::Drop(deck));
        }
    }

    pub fn fade(&mut self, deck: usize, to: f32, seconds: f32) {
        self.plays[deck].to = to;
        self.send(Order::Fade { deck, to, seconds });
    }

    /// The other deck's song begins on the sample on which this one is there.
    pub fn cross(&mut self, deck: usize, at: f64, seconds: f32) {
        self.send(Order::Cross { deck, at, seconds });
    }

    pub fn stay(&mut self) {
        self.send(Order::Stay);
    }

    /// Whether this deck's song was changed over into the other since.
    pub fn crossed(&mut self, deck: usize) -> bool {
        let turns = self.turns.load(Acquire);
        let yes = std::mem::replace(&mut self.known, turns) != turns;
        if yes {
            self.plays[deck].to = 0.0;
            (self.plays[1 - deck].runs, self.plays[1 - deck].to) = (true, 1.0);
        }
        yes
    }

    pub fn flow(&self, deck: usize) -> Option<&Flow> {
        self.flows[deck].as_deref()
    }

    /// Down in one time, and back up in another.
    pub fn glide(&self, knob: Knob, to: f32, down: f32, up: f32) {
        let was = f32::from_bits(self.knobs[knob as usize][0].load(Relaxed));
        if to != was {
            self.turn(knob, to, if to < was { down } else { up });
        }
    }

    /// `tau`: seconds for most of the way.
    pub fn turn(&self, knob: Knob, to: f32, tau: f32) {
        let [v, t] = &self.knobs[knob as usize];
        t.store(tau.to_bits(), Relaxed);
        v.store(to.to_bits(), Relaxed);
    }
}

/// Where a fade is, 0 to 1. The sine of it is what one hears: two that change over are then as loud
/// together as each is alone.
#[derive(Clone, Copy, Default)]
struct Fade {
    now: f32,
    to: f32,
    /// With each sample.
    step: f32,
}

impl Fade {
    fn go(&mut self, to: f32, samples: f32) {
        (self.to, self.step) = (to, (to - self.now) / samples.max(1.0));
    }

    #[inline]
    fn step(&mut self) -> f32 {
        if self.now != self.to {
            self.now += self.step;
            if (self.to - self.now) * self.step <= 0.0 {
                self.now = self.to;
            }
        }
        match self.now {
            0.0 => 0.0,
            1.0 => 1.0,
            w => (w * std::f32::consts::FRAC_PI_2).sin(),
        }
    }
}

#[derive(Default)]
struct Deck {
    stream: Option<Box<Stream>>,
    /// What comes onto it once it is silent, whether it runs then, and its fade.
    next: Option<(Box<Stream>, bool, Option<(f32, f32)>)>,
    runs: bool,
    /// It pauses, or is emptied, as soon as it is silent.
    pauses: bool,
    drops: bool,
    fade: Fade,
    /// Samples until it begins.
    wait: u32,
    /// Its first samples have arrived.
    fed: bool,
    /// 1 while it is read fast enough.
    flows: f32,
}

impl Deck {
    fn silent(&self) -> bool {
        !self.runs || !self.fed || self.fade.now == 0.0 && self.fade.to == 0.0 || self.flows == 0.0
    }

    /// Silent within a moment, whatever it does now.
    fn hush(&mut self, rate: f32) {
        if self.fade.now > 0.0 || self.fade.to > 0.0 {
            self.fade.go(0.0, AT_ONCE * rate);
        }
    }

    fn give(back: &SyncSender<Box<Stream>>, old: Option<Box<Stream>>) {
        if let Some(Err(kept)) = old.map(|old| back.try_send(old)) {
            // Nobody collects any more. Freeing memory here could stall the sound.
            std::mem::forget(kept);
        }
    }

    fn load(&mut self, stream: Box<Stream>, rate: f32, back: &SyncSender<Box<Stream>>) {
        Deck::give(back, self.next.take().map(|(old, ..)| old));
        self.hush(rate);
        self.next = Some((stream, false, None));
        (self.pauses, self.drops) = (false, false);
        self.settle(back);
    }

    fn run(&mut self) {
        match &mut self.next {
            Some((_, runs, _)) => *runs = true,
            None => (self.runs, self.pauses) = (true, false),
        }
    }

    fn go(&mut self, to: f32, samples: f32) {
        match &mut self.next {
            Some((.., fade)) => *fade = Some((to, samples)),
            None => self.fade.go(to, samples),
        }
    }

    /// What has to wait until nothing is heard of it.
    fn settle(&mut self, back: &SyncSender<Box<Stream>>) {
        if !self.silent() {
            return;
        }
        if let Some((next, runs, fade)) = self.next.take() {
            Deck::give(back, self.stream.replace(next));
            *self = Deck { stream: self.stream.take(), runs, flows: 1.0, ..Deck::default() };
            if let Some((to, samples)) = fade {
                self.fade.go(to, samples);
            }
        } else if self.drops {
            Deck::give(back, self.stream.take());
            *self = Deck::default();
        } else if std::mem::take(&mut self.pauses) {
            self.runs = false;
        }
    }

    /// Adds its next samples to `out`.
    fn add(&mut self, out: &mut [[f32; 2]], back: &SyncSender<Box<Stream>>) {
        self.settle(back);
        let Some(stream) = self.stream.as_mut().filter(|_| self.runs) else { return };
        let (left, over) = stream.left();
        if !self.fed || self.flows == 0.0 {
            if left < FED && !over {
                return;
            }
            self.fed = true;
        }
        let starves = left < STARVES + out.len() as u64 && !over;
        let skip = (self.wait as usize).min(out.len());
        self.wait -= skip as u32;
        let step = if starves { -1.0 } else { 1.0 } / STARVES as f32;
        for to in &mut out[skip..] {
            let gain = self.fade.step();
            self.flows = (self.flows + step).clamp(0.0, 1.0);
            if self.flows == 0.0 {
                break;
            }
            let Some(v) = stream.ring.pop() else {
                stream.flow.end.store(over, Relaxed);
                break;
            };
            stream.taken += 1;
            to[0] += v[0] * gain * self.flows;
            to[1] += v[1] * gain * self.flows;
        }
        stream.flow.set_at(stream.flow.from + stream.taken as f32 / stream.rate as f32);
    }
}

impl Pair {
    /// What was said since the last buffer.
    pub fn orders(&mut self, rate: f32) {
        while let Ok(order) = self.line.try_recv() {
            match order {
                Order::Load(i, stream) => self.decks[i].load(stream, rate, &self.back),
                Order::Play(i) => self.decks[i].run(),
                Order::Pause(i) => {
                    self.decks[i].hush(rate);
                    self.decks[i].pauses = true;
                }
                Order::Drop(i) => {
                    self.decks[i].hush(rate);
                    self.decks[i].drops = true;
                }
                Order::Fade { deck, to, seconds } => self.decks[deck].go(to, seconds.max(0.01) * rate),
                Order::Cross { deck, at, seconds } => self.cross = Some((deck, at, seconds)),
                Order::Stay => self.cross = None,
            }
        }
        for (now, [to, tau]) in self.now.iter_mut().zip(&*self.knobs) {
            now.go(f32::from_bits(to.load(Relaxed)), f32::from_bits(tau.load(Relaxed)) * rate);
        }
    }

    /// If a song changes over within the next `n` samples, the other one begins on that very sample.
    fn change(&mut self, n: usize, rate: f32) {
        let Some((i, at, seconds)) = self.cross else { return };
        let Some(stream) = &self.decks[i].stream else { return };
        let (goal, now) = (((at - f64::from(stream.flow.from)) * f64::from(rate)).round() as i64, stream.taken as i64);
        if goal - now >= n as i64 {
            return;
        }
        self.cross = None;
        let other = &mut self.decks[1 - i];
        // One that is heard already goes on without a gap.
        other.wait = if other.silent() { (goal - now).max(0) as u32 } else { 0 };
        other.run();
        other.go(1.0, seconds * rate);
        self.decks[i].fade.go(0.0, seconds * rate);
        self.turns.fetch_add(1, Release);
    }

    /// Adds the next samples of both to `out`, a block at most.
    pub fn add(&mut self, out: &mut [[f32; 2]], rate: f32) {
        self.change(out.len(), rate);
        let mut both = [[0.0f32; 2]; BLOCK];
        for deck in &mut self.decks {
            deck.add(&mut both[..out.len()], &self.back);
        }
        let n = out.len() as i32;
        for knob in [Knob::Hz, Knob::Steps] {
            // Once for the whole block is enough for these.
            let knob = &mut self.now[knob as usize];
            knob.now += (knob.to - knob.now) * (1.0 - (1.0 - knob.share).powi(n));
        }
        let [_, _, hz, steps] = self.now.map(|k| k.now);
        if (hz - self.heard[0]).abs() > 0.5 {
            self.heard[0] = hz;
            self.low.low(hz, self.q, rate);
        }
        if (steps - self.heard[1]).abs() > 0.01 {
            self.heard[1] = steps;
            self.dip.peak(STEPS, WIDE, steps, rate);
        }
        for (to, v) in out.iter_mut().zip(both) {
            let level = self.now[0].step() * self.now[1].step();
            let v = self.dip.pass(self.low.pass(v));
            to[0] += v[0] * level;
            to[1] += v[1] * level;
        }
    }

    /// For an output with another rate: what is on its way is at the old one, and the board sends
    /// for it again. Not from the audio callback.
    pub fn forget(&mut self) {
        self.decks = [Deck::default(), Deck::default()];
        self.heard = [0.0; 2];
        (self.low, self.dip) = (Filter::open(), Filter::open());
    }
}

#[cfg(test)]
mod tests;
