//! Adds the playing sounds together. The game thread starts them through a lock-free queue; the
//! audio callback owns everything else and never allocates, locks or waits.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender};

use aim_rt::spsc::Consumer;
use ig_pack::RoomShape;

use crate::bank::Bank;
use crate::clip::Clip;
use crate::filter::Filter;
use crate::music::Pair;
use crate::press::{Limit, Press};
use crate::room::{Echo, Room};
use crate::skull::Skull;
use crate::speaker::Play;
use crate::standing::{HOLDS, Hold, Standing};
use crate::voice::{BLOCK, Hearing, LEAVES, Listener, PAGES, Pool, Voice};

/// Room for all pools and for those that are on their way out.
const VOICES: usize = 72;
/// So many clips can be put beside those of the bank.
pub(crate) const SHELF: usize = 1024;

#[derive(Clone, Copy)]
pub(crate) struct Start {
    pub clip: u16,
    pub tag: u32,
    pub how: Play,
}

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Start(Start),
    /// These clips, from the first up to the second.
    Stop(u16, u16),
    /// The one with this number, to this share of itself, within about so many seconds. At 0 it ends.
    Fade(u32, f32, f32),
    /// It goes silent after so many seconds, within so many more.
    End(u32, f32, f32),
    Duck(f32),
}

/// What comes from the game thread in boxes, and goes back there to be freed.
pub(crate) struct Inbox {
    pub rooms: Receiver<Box<Echo>>,
    pub back: SyncSender<Box<Echo>>,
    /// Clips that were read since, and their places on the shelf.
    pub clips: Receiver<(u16, Arc<Clip>)>,
}

/// The map itself, going round.
#[derive(Clone, Copy)]
struct Bed {
    clip: u16,
    at: f64,
    level: f32,
    /// By the sample. Below 0 it is leaving.
    grows: f32,
}

/// The tone of a recording that is played back: `setReplay` of the web's mixer.
struct Replay {
    on: u32,
    /// The share of everything that is heard: first it goes, then it comes back.
    level: f32,
    goes: bool,
    /// How much comes back with each sample when it begins, and the part of the way when it ends.
    grows: f32,
    back: f32,
    /// A little more echo, and its way there.
    more: f32,
    hz: f32,
    /// Seconds until most of the change is done.
    tau: f32,
    low: Filter,
}

impl Replay {
    fn none(rate: u32) -> Replay {
        let hz = rate as f32 * 0.5;
        Replay { on: 0, level: 1.0, goes: false, grows: 0.0, back: 1.0, more: 1.0, hz, tau: 0.13, low: Filter::open() }
    }

    fn runs(&self) -> bool {
        self.on % 2 == 1
    }

    /// Another word about it: it begins or ends, within so many seconds.
    fn turn(&mut self, on: u32, fade: f32, rate: f32) {
        self.on = on;
        if self.runs() {
            (self.goes, self.grows, self.tau) = (true, 1.0 / (fade.max(0.01) * rate), 0.15);
        } else {
            self.goes = false;
            self.tau = fade.max(0.05) / 3.0;
            self.back = 1.0 - (-1.0 / (self.tau * rate)).exp();
        }
    }

    #[inline]
    fn step(&mut self, rate: f32) -> f32 {
        if self.goes {
            self.level -= 1.0 / (CUT * rate);
            if self.level <= 0.0 {
                (self.level, self.goes) = (0.0, false);
            }
        } else if self.runs() {
            self.level = (self.level + self.grows).min(1.0);
        } else {
            self.level += (1.0 - self.level) * self.back;
        }
        self.level
    }
}

pub struct Mixer {
    shelf: Vec<Arc<Clip>>,
    rate: u32,
    shared: Arc<AtomicU32>,
    orders: Consumer<Command>,
    standing: Arc<Standing>,
    inbox: Inbox,
    room: Box<Echo>,
    /// How much of its second one is wanted.
    far: f32,
    /// The short echo that puts the announcer into the arena.
    hall: Room,
    voices: [Option<Voice>; VOICES],
    /// What is held until it is let go, and the clip it was last asked for with.
    holds: [(Option<u16>, Option<Voice>); HOLDS],
    count: u32,
    beds: [Option<Bed>; BEDS],
    /// The bed that is wanted.
    bed: Option<u16>,
    ears: Listener,
    head: Skull,
    /// Everything, the game, the announcer: where they are and where they are going.
    volume: [f32; 3],
    wanted: [f32; 3],
    /// The bed's share and that of our own gun and body, and for how many samples they stay down.
    duck: ([f32; 2], u32),
    /// The share of everything but the blow, for how many samples it has been down, and by how much.
    drop: (f32, Option<u32>, f32),
    /// The last word about it.
    dropped: u32,
    /// What is between us and the world: nothing, or water.
    water: (f32, Filter),
    replay: Replay,
    /// How loud it was lately, for the limiter.
    limit: Limit,
    pages: Press,
    corner: Press,
    /// The songs, and the music of the games hall.
    music: [Pair; 2],
}

/// Straight up to 0.7, then bending, never past 0.89.
#[inline]
fn bend(x: f32) -> f32 {
    let over = x.abs() - 0.7;
    if over <= 0.0 { x } else { (0.7 + 0.19 * (over / 0.19).tanh()).copysign(x) }
}

/// The announcer's part before its own volume, and its echo: `VOICE_TRIM`, `VOICE_TAIL`.
const SAID: f32 = 0.88;
const HALL: RoomShape = RoomShape { seconds: 0.9, predelay: 0.035, damp: 0.5, wet: 0.16 };
/// The games hall's part: `TRIM` of `corner-ears.ts`.
const CORNER: f32 = 0.49;
/// Under water nothing above this comes through, within about so long; and back.
const WATER: f32 = 850.0;
const INTO: f32 = 0.09;
const OUT_OF: f32 = 0.14;
const REPLAYED: f32 = 6800.0;
const MORE: f32 = 1.35;
/// What was heard before a replay goes within this, in seconds.
const CUT: f32 = 0.004;
/// A bed may still be leaving while two others come and go.
const BEDS: usize = 4;

fn presses(rate: u32) -> [Press; 2] {
    [Press::new(-14.0, 8.0, 6.0, 0.002, 0.12, rate), Press::new(-10.0, 8.0, 6.0, 0.002, 0.12, rate)]
}

/// The limiter of a match, as in `mixer.ts`.
fn limit(rate: u32) -> Limit {
    Limit::new(-6.0, 3.0, 16.0, 0.12, rate)
}

impl Mixer {
    pub(crate) fn new(
        bank: &Bank,
        rate: u32,
        shared: Arc<AtomicU32>,
        orders: Consumer<Command>,
        standing: Arc<Standing>,
        inbox: Inbox,
        room: Box<Echo>,
        music: [Pair; 2],
    ) -> Mixer {
        let mut shelf = bank.clips.clone();
        shelf.resize(bank.clips.len() + SHELF, Arc::new(Clip::silent()));
        let [pages, corner] = presses(rate);
        let top = rate as f32 * 0.5;
        Mixer {
            shelf,
            rate,
            shared,
            orders,
            standing,
            inbox,
            room,
            far: 0.0,
            hall: Room::new(HALL, rate),
            voices: [const { None }; VOICES],
            holds: [const { (None, None) }; HOLDS],
            count: 0,
            beds: [None; BEDS],
            bed: None,
            ears: Listener::default(),
            head: bank.book.skull.clone(),
            volume: [0.0, 1.0, 1.0],
            wanted: [0.0, 1.0, 1.0],
            duck: ([1.0; 2], 0),
            drop: (1.0, None, 1.0),
            dropped: 0,
            water: (top, Filter::open()),
            replay: Replay::none(rate),
            limit: limit(rate),
            pages,
            corner,
            music,
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// For an output with another rate. Slow; not from the audio callback.
    pub fn set_rate(&mut self, rate: u32) {
        if rate != self.rate {
            *self.room = self.room.at(rate);
            self.hall = Room::new(HALL, rate);
            [self.pages, self.corner] = presses(rate);
            self.limit = limit(rate);
            self.voices = [const { None }; VOICES];
            self.holds = [const { (None, None) }; HOLDS];
            let top = rate as f32 * 0.5;
            self.water = (top, Filter::open());
            self.replay = Replay { on: self.replay.on, ..Replay::none(rate) };
            self.music.iter_mut().for_each(Pair::forget);
            self.rate = rate;
            self.shared.store(rate, Relaxed);
        }
    }

    /// After a while without a device: what should have been heard meanwhile never is. Not from the
    /// audio callback either, which has nobody to clear up after.
    pub fn forget(&mut self) {
        self.shelve();
        while self.orders.pop().is_some() {}
        self.voices = [const { None }; VOICES];
        self.duck = ([1.0; 2], 0);
    }

    /// Whoever sent a clip keeps one of its own for as long as we have it, so nothing is freed here.
    fn shelve(&mut self) {
        while let Ok((place, clip)) = self.inbox.clips.try_recv() {
            if let Some(slot) = self.shelf.get_mut(usize::from(place)) {
                *slot = clip;
            }
        }
    }

    fn start(&mut self, start: Start) {
        let Start { clip, tag, how } = start;
        let rate = self.rate as f32;
        let same = |v: &Voice| v.how.pool == how.pool && v.falls == 0.0 && v.level.to > 0.0;
        if self.voices.iter().flatten().filter(|v| same(v)).count() >= how.pool.voices()
            && let Some(oldest) = self.voices.iter_mut().flatten().filter(|v| same(v)).min_by_key(|v| v.born)
        {
            oldest.leaves(rate);
        }
        let Some(source) = self.shelf.get(usize::from(clip)).cloned() else { return };
        let hearing = Hearing { ears: self.ears, head: &self.head, rate };
        let mut voice = Voice::new(source, (clip, tag), how, &hearing);
        if how.pool.slows() {
            voice.speed.now *= self.standing.replay_speed();
            voice.speed.to = voice.speed.now;
        }
        self.put(voice);
    }

    fn put(&mut self, mut voice: Voice) {
        let Some(slot) = self.voices.iter_mut().find(|v| v.is_none()) else { return };
        self.count += 1;
        voice.born = self.count;
        *slot = Some(voice);
    }

    /// Begins what is to be held, and lets go what is not any more.
    fn hold(&mut self) {
        let rate = self.rate as f32;
        for (i, kind) in Hold::ALL.into_iter().enumerate() {
            let asked = self.standing.held(kind);
            let wanted = asked.map(|a| a.clip);
            if wanted != self.holds[i].0 {
                if let (_, Some(mut old)) = std::mem::replace(&mut self.holds[i], (wanted, None)) {
                    old.level.go(0.0, kind.leaves() * rate);
                    self.put(old);
                }
                if let Some(held) = asked
                    && let Some(source) = self.shelf.get(usize::from(held.clip)).cloned()
                {
                    let hearing = Hearing { ears: self.ears, head: &self.head, rate };
                    let mut voice = Voice::new(source, (held.clip, 0), held.how(kind), &hearing);
                    voice.level.now = 0.0;
                    voice.rounds(kind.ends());
                    self.holds[i].1 = Some(voice);
                }
            }
            if let (Some(held), Some(voice)) = (asked, &mut self.holds[i].1) {
                let how = held.how(kind);
                voice.level.go(how.gain, kind.comes() * rate);
                voice.speed.go(held.speed, 0.04 * rate);
                // Its level is what it is held at; the rest is where it is.
                voice.how = Play { gain: 1.0, ..how };
            }
        }
    }

    fn orders(&mut self) {
        while let Ok(room) = self.inbox.rooms.try_recv() {
            let old = std::mem::replace(&mut self.room, room);
            if let Err(kept) = self.inbox.back.try_send(old) {
                // Nobody collects any more. Freeing memory here could stall the sound.
                std::mem::forget(kept);
            }
        }
        self.shelve();
        // First, for what starts now is heard from where we are now.
        (self.ears, self.wanted) = (self.standing.ears(), self.standing.volume());
        let rate = self.rate as f32;
        let dropped = self.standing.dropped();
        if dropped != self.dropped {
            self.dropped = dropped;
            (self.drop.1, self.drop.2) = ((dropped % 2 == 1).then_some(0), self.standing.drop_by());
        }
        let replay = self.standing.replay();
        if replay != self.replay.on {
            self.replay.turn(replay, self.standing.replay_fade(), rate);
        }
        self.far = self.standing.far();
        let clip = self.standing.bed();
        if clip != self.bed {
            self.bed = clip;
            let second = 1.0 / rate;
            for bed in self.beds.iter_mut().flatten() {
                bed.grows = -second / 1.5;
            }
            if let Some(clip) = clip {
                let grows = second / self.standing.bed_comes().max(0.01);
                // If there is no place left, the softest makes room.
                let level = |b: &Option<Bed>| b.map_or(-1.0, |b| b.level);
                if let Some(place) = self.beds.iter_mut().min_by(|a, b| level(a).total_cmp(&level(b))) {
                    *place = Some(Bed { clip, at: 0.0, level: 0.0, grows });
                }
            }
        }
        while let Some(command) = self.orders.pop() {
            match command {
                Command::Start(start) => self.start(start),
                Command::Stop(from, to) => {
                    for v in self.voices.iter_mut().flatten().filter(|v| (from..to).contains(&v.slot)) {
                        v.leaves(rate);
                    }
                }
                Command::Fade(tag, to, seconds) => {
                    for v in self.voices.iter_mut().flatten().filter(|v| v.tag == tag) {
                        v.level.go(to, seconds * rate);
                    }
                }
                Command::End(tag, after, within) => {
                    for v in self.voices.iter_mut().flatten().filter(|v| v.tag == tag) {
                        v.end(after * rate, (within * rate).max(LEAVES * rate));
                    }
                }
                Command::Duck(seconds) => self.duck.1 = (seconds * rate) as u32,
            }
        }
        self.hold();
        self.music.iter_mut().for_each(|pair| pair.orders(rate));
    }

    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        self.standing.beat();
        self.orders();
        for block in out.chunks_mut(BLOCK * channels.max(1)) {
            self.block(block, channels.max(1));
        }
    }

    fn block(&mut self, out: &mut [f32], channels: usize) {
        let n = out.len() / channels;
        let rate = self.rate as f32;
        let silence = [[0.0f32; 2]; BLOCK];
        let [mut mix, mut clear, mut said, mut blow] = [silence; 4];
        let [mut pages, mut corner, mut film, mut told] = [silence; 4];
        let (mut echo, mut dry) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);

        let hearing = Hearing { ears: self.ears, head: &self.head, rate };
        let held = self.holds.iter_mut().map(|(_, v)| v);
        for slot in self.voices.iter_mut().chain(held) {
            let Some(voice) = slot else { continue };
            // Our own gun and body make a little room for the announcer, other people never do.
            let (lands, share) = match voice.how.pool {
                Pool::Own | Pool::Body => (&mut mix, self.duck.0[1]),
                Pool::Rail | Pool::Impact | Pool::Others => (&mut mix, 1.0),
                Pool::Air => (&mut mix, self.duck.0[0]),
                Pool::Hud | Pool::Intro => (&mut clear, 1.0),
                Pool::Voice => (&mut said, SAID),
                Pool::Told => (&mut told, 1.0),
                Pool::Blow => (&mut blow, 1.0),
                Pool::Page => (&mut pages, 1.0),
                Pool::Corner => (&mut corner, 1.0),
                Pool::Film => (&mut film, 1.0),
            };
            // Only what is in the room has an echo of it.
            let wet = if matches!(voice.how.pool, Pool::Voice) { &mut dry } else { &mut echo };
            if !voice.add(&mut lands[..n], &mut wet[..n], share, &hearing) {
                *slot = None;
            }
        }
        for (k, v) in dry.iter_mut().enumerate() {
            *v += (said[k][0] + said[k][1]) * 0.5;
        }
        self.beds(&mut mix[..n]);
        self.air(n);
        let mut music = silence;
        self.music.iter_mut().for_each(|pair| pair.add(&mut music[..n], rate));

        let near = |seconds: f32| 1.0 - (-1.0 / (seconds * rate)).exp();
        let (down, slide) = (near(0.03), near(0.01));
        let back = [near(0.35), near(0.12)];
        let (falls, rises, whole) = (near(0.006), near(0.13), near(0.06));
        let (turns, moves) = (near(0.17), near(if self.replay.runs() { 0.2 } else { self.replay.tau }));
        let more = if self.replay.runs() { MORE } else { 1.0 };
        for (k, to) in out.chunks_exact_mut(channels).enumerate() {
            for (v, w) in self.volume.iter_mut().zip(self.wanted) {
                *v += (w - *v) * slide;
            }
            let ducked = self.duck.1 > 0;
            self.duck.1 = self.duck.1.saturating_sub(1);
            for (i, low) in [0.25, 0.62].into_iter().enumerate() {
                let v = &mut self.duck.0[i];
                *v += if ducked { (low - *v) * down } else { (1.0 - *v) * back[i] };
            }
            let (to_share, quick) = match &mut self.drop.1 {
                Some(t) => {
                    *t += 1;
                    match *t as f32 / rate {
                        ..0.45 => (1.0 - 0.93 * self.drop.2, falls),
                        0.45..2.4 => (1.0 - 0.4 * self.drop.2, rises),
                        _ => (1.0, whole),
                    }
                }
                None => (1.0, whole),
            };
            self.drop.0 += (to_share - self.drop.0) * quick;

            let wet = self.room.turn(echo[k], self.far, turns);
            let r = &mut self.replay;
            r.more += (more - r.more) * moves;
            let world = self.water.1.pass(std::array::from_fn(|e| mix[k][e] + wet[e] * r.more));
            let tail = self.hall.turn(dry[k]);
            let [all, game, voice] = self.volume;
            let share = r.step(rate);
            let heard = r.low.pass(std::array::from_fn(|e| (world[e] * self.drop.0 + clear[k][e]) * game * share));
            let both: [f32; 2] = std::array::from_fn(|e| heard[e] + blow[k][e] * game + (said[k][e] + tail[e]) * voice);
            let peak = both[0].abs().max(both[1].abs());
            let limit = self.limit.gain(peak);
            let ui = self.pages.pass(pages[k].map(|v| v * all * game * PAGES));
            let hall = self.corner.pass(corner[k].map(|v| v * all * game * CORNER));
            let [left, right] = std::array::from_fn(|e| {
                let plain = film[k][e] * all * game + told[k][e] * all * voice + music[k][e];
                let sum = bend(both[e] * limit) * all + ui[e] + hall[e] + plain;
                sum.clamp(-1.0, 1.0)
            });
            match to {
                [one] => *one = (left + right) * 0.5,
                [l, r, rest @ ..] => {
                    (*l, *r) = (left, right);
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
    }

    fn beds(&mut self, mix: &mut [[f32; 2]]) {
        let rate = self.rate as f32;
        for slot in &mut self.beds {
            let Some(bed) = slot else { continue };
            let clip = &self.shelf[usize::from(bed.clip)];
            let (long, step) = (clip.frames as f64, f64::from(clip.rate / rate));
            for to in mix.iter_mut() {
                // Each ear is at another place of it, so that it is all around.
                for (e, to) in to.iter_mut().enumerate() {
                    let at = bed.at + if e == 1 { long * 0.41 } else { 0.0 };
                    let at = if at >= long { at - long } else { at };
                    *to += clip.read_at(at, 0) * clip.gain * bed.level * self.duck.0[0];
                }
                bed.at += step;
                if bed.at >= long {
                    bed.at -= long;
                }
                bed.level = (bed.level + bed.grows).min(1.0);
            }
            if bed.level <= 0.0 {
                *slot = None;
            }
        }
    }

    /// Water closes over us or opens, and a replay begins or ends: the next `n` samples of it.
    fn air(&mut self, n: usize) {
        let (rate, top) = (self.rate as f32, self.rate as f32 * 0.5);
        let under = self.standing.under();
        let hz = &mut self.water.0;
        if *hz != if under { WATER } else { top } {
            // The whole way in so long, as many octaves in each part of it.
            let share = n as f32 / (rate * if under { INTO } else { OUT_OF });
            let step = (top / WATER).powf(if under { -share } else { share });
            *hz = (*hz * step).clamp(WATER, top);
            self.water.1.low(*hz, 1.0, rate);
        }
        let replay = &mut self.replay;
        let (to, tau) = (if replay.runs() { REPLAYED } else { top }, replay.tau);
        if replay.hz != to {
            replay.hz += (to - replay.hz) * (1.0 - (-(n as f32) / (tau * rate)).exp());
            if (replay.hz - to).abs() < 20.0 {
                replay.hz = to;
            }
            replay.low.low(replay.hz, 0.5, rate);
        }
    }
}

#[cfg(test)]
mod tests;
