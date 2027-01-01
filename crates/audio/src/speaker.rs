//! The game thread's end of the sound path.

use std::collections::HashMap;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};

use aim_rt::spsc::{self, Producer};

use crate::bank::{Bank, SOUNDS, Sound, Table};
use crate::book::{Book, File};
use crate::clip::Clip;
use crate::clock::Clock;
use crate::ground::{Inside, Place};
use crate::library::{Found, Library};
use crate::mixer::{Command, Inbox, Mixer, SHELF, Start};
use crate::music::{Board, pair};
use crate::room::Echo;
use crate::standing::{Held, Hold, Standing};
use crate::voice::Pool;

const QUEUE: usize = 256;
/// A device that has not asked for anything for so many seconds is gone.
const ASLEEP: f64 = 0.25;

/// How a sound fades with the way to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Far {
    /// In full up to here, in metres.
    pub near: f32,
    pub falls: f32,
    /// Not heard at all from here on.
    pub ends: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play {
    pub gain: f32,
    /// How much of it the room gives back.
    pub echo: f32,
    /// -1 left to 1 right, for what has no place.
    pub side: f32,
    /// Where it is, and how it carries.
    pub at: Option<([f32; 3], Far)>,
    pub pool: Pool,
    /// Seconds until it begins.
    pub after: f32,
    /// 2 is twice as fast and an octave higher.
    pub speed: f32,
    /// Seconds of it that are left out at the beginning.
    pub from: f32,
}

impl Default for Play {
    fn default() -> Play {
        Play { gain: 1.0, echo: 0.0, side: 0.0, at: None, pool: Pool::Hud, after: 0.0, speed: 1.0, from: 0.0 }
    }
}

/// A sound that was started, to change it later. What is over already does not mind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tag(pub(crate) u32);

/// How much faster something is that is so many half tones higher.
pub(crate) fn higher(half_tones: f32) -> f32 {
    (half_tones / 12.0).exp2()
}

/// The clips beside the bank's own, and what the mixer has been told of them.
struct Shelf {
    /// The first place of ours.
    from: u16,
    /// We keep each for as long as the mixer may have it, so that it never frees one.
    here: Vec<Arc<Clip>>,
    free: Vec<u16>,
    line: SyncSender<(u16, Arc<Clip>)>,
    /// Those there was no room for in the line, as when no device is open.
    late: VecDeque<(u16, Arc<Clip>)>,
    /// No longer wanted, but perhaps still being heard.
    gone: Vec<Arc<Clip>>,
}

impl Shelf {
    fn put(&mut self, clip: Clip) -> Option<u16> {
        let clip = Arc::new(clip);
        let place = match self.free.pop() {
            Some(place) => {
                let old = std::mem::replace(&mut self.here[usize::from(place - self.from)], clip.clone());
                self.gone.push(old);
                place
            }
            None if self.here.len() < SHELF => {
                self.here.push(clip.clone());
                self.from + self.here.len() as u16 - 1
            }
            None => return None,
        };
        self.late.push_back((place, clip));
        self.send();
        Some(place)
    }

    /// Frees a place, and what is there as soon as nobody hears it.
    fn clear(&mut self, place: u16) {
        let none = Arc::new(Clip::silent());
        let old = std::mem::replace(&mut self.here[usize::from(place - self.from)], none.clone());
        self.gone.push(old);
        self.free.push(place);
        self.late.push_back((place, none));
        self.send();
    }

    fn send(&mut self) {
        while let Some(next) = self.late.pop_front() {
            if let Err(TrySendError::Full(next) | TrySendError::Disconnected(next)) = self.line.try_send(next) {
                self.late.push_front(next);
                break;
            }
        }
        // Nobody but we has these any more.
        self.gone.retain(|clip| Arc::strong_count(clip) > 1);
    }

    /// Whether the mixer can have heard of it.
    fn told(&self, place: u16) -> bool {
        !self.late.iter().any(|(p, _)| *p == place)
    }
}

pub struct Speaker {
    bank: Arc<Bank>,
    /// How this map sounds, and the takes that stand for each sound on each of its floors.
    place: Place,
    tables: Vec<Table>,
    inside: Inside,
    clock: Clock,
    /// The map itself is silent.
    calm: bool,
    /// The take of each that was heard last.
    last: [u16; SOUNDS],
    dice: u32,
    ear: [f32; 3],
    commands: Producer<Command>,
    tags: u32,
    standing: Arc<Standing>,
    /// Hold a few boxes and never wait, on either side.
    rooms: SyncSender<Box<Echo>>,
    used: Receiver<Box<Echo>>,
    rate: Arc<AtomicU32>,
    shelf: Shelf,
    library: Library,
    /// The take of each recording that was heard last.
    takes: HashMap<String, u8>,
    /// How often the device had asked when we last looked, and when that was news.
    heard: (u32, f64),
    /// Where the songs play, until the music takes it; and the music of the games hall.
    pub(crate) songs: Option<Board>,
    pub(crate) hall: Board,
}

/// The two ends of the sound path.
pub fn mixer(bank: Arc<Bank>, rate: u32) -> (Speaker, Mixer) {
    let (commands, orders) = spsc::channel(QUEUE);
    let (rooms, fresh) = sync_channel(4);
    let (back, used) = sync_channel(8);
    let (line, clips) = sync_channel(SHELF);
    let shared = Arc::new(AtomicU32::new(rate));
    let place = Place::default();
    let room = Box::new(Echo::new(bank.room(""), None, rate));
    let standing = Arc::new(Standing::new());
    let inbox = Inbox { rooms: fresh, back, clips };
    let [(songs, here), (hall, there)] = [1.0, 0.0].map(|q| pair(shared.clone(), q));
    let mixer = Mixer::new(&bank, rate, shared.clone(), orders, standing.clone(), inbox, room, [here, there]);
    let from = bank.clips.len() as u16;
    let shelf = Shelf { from, here: Vec::new(), free: Vec::new(), line, late: VecDeque::new(), gone: Vec::new() };
    let speaker = Speaker {
        tables: vec![bank.table("")],
        bank,
        place,
        inside: Inside::default(),
        clock: Clock::default(),
        calm: true,
        last: [u16::MAX; SOUNDS],
        dice: 0x9E37_79B9,
        ear: [0.0; 3],
        commands,
        tags: 0,
        standing,
        rooms,
        used,
        rate: shared,
        shelf,
        library: Library::default(),
        takes: HashMap::new(),
        heard: (0, f64::NEG_INFINITY),
        songs: Some(songs),
        hall,
    };
    (speaker, mixer)
}

impl Speaker {
    fn send(&mut self, command: Command) {
        // Two hundred wait already, as when no device is open: one more is no loss.
        let _ = self.commands.push(command);
    }

    pub(crate) fn roll(&mut self) -> u32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        self.dice
    }

    /// True so many times in a hundred.
    pub fn chance(&mut self, percent: u32) -> bool {
        self.roll() % 100 < percent
    }

    /// -1 to 1, another one each time.
    pub(crate) fn any(&mut self) -> f32 {
        (self.roll() % 2001) as f32 / 1000.0 - 1.0
    }

    /// One of its takes, never the one before.
    fn take(&mut self, sound: Sound, ground: usize) -> Option<u16> {
        let i = sound.index();
        let (takes, last) = (self.tables.get(ground)?[i].clone(), self.last[i]);
        let many = takes.len() as u32;
        if many == 0 {
            return None;
        }
        let mut take = takes.start + (self.roll() % many) as u16;
        if take == last && many > 1 {
            take = takes.start + (take - takes.start + 1) % many as u16;
        }
        self.last[i] = take;
        Some(take)
    }

    /// Too far away to be heard at all.
    fn beyond(&self, how: &Play) -> bool {
        how.at.is_some_and(|(at, far)| {
            let way = self.way(at);
            way.is_nan() || way > far.ends
        })
    }

    /// Metres from where we hear.
    pub(crate) fn way(&self, at: [f32; 3]) -> f32 {
        (0..3).map(|i| (at[i] - self.ear[i]).powi(2)).sum::<f32>().sqrt()
    }

    /// Heard from the next buffer on. What is too far away is never sent. What depends on the floor
    /// sounds like the one where it is, or the one we are on.
    pub fn play(&mut self, sound: Sound, mut how: Play) -> Option<Tag> {
        if let (Sound::Step, Some((at, far))) = (sound, &mut how.at) {
            let reach = self.place.reach(*at);
            (far.near, far.ends) = (far.near * reach, far.ends * reach);
        }
        if self.beyond(&how) {
            return None;
        }
        let ground = self.place.ground(how.at.map_or(self.ear, |(at, _)| at));
        let clip = self.take(sound, ground)?;
        let speed = if matches!(sound, Sound::Hum) { 1.0 } else { self.near_enough() };
        Some(self.start(clip, Play { speed: how.speed * speed, ..how }))
    }

    /// Any take of a sound of the pack by its name there.
    pub fn named(&mut self, name: &str, how: Play) -> Option<Tag> {
        let clip = self.made(name)?;
        let speed = how.speed * self.near_enough();
        Some(self.start(clip, Play { speed, ..how }))
    }

    /// A fifth of a half tone up or down, so that the same take is never quite the same.
    fn near_enough(&mut self) -> f32 {
        higher(((self.roll() % 41) as f32 - 20.0) / 100.0)
    }

    pub(crate) fn start(&mut self, clip: u16, how: Play) -> Tag {
        self.tags = self.tags.wrapping_add(1).max(1);
        if !self.beyond(&how) {
            self.send(Command::Start(Start { clip, tag: self.tags, how }));
        }
        Tag(self.tags)
    }

    /// Ends it within a moment, without a click.
    pub fn stop(&mut self, sound: Sound) {
        let takes = self.tables[0][sound.index()].clone();
        self.send(Command::Stop(takes.start, takes.end));
    }

    /// To this share of itself, most of the way in so many seconds. At 0 it ends.
    pub(crate) fn fade(&mut self, Tag(tag): Tag, to: f32, seconds: f32) {
        self.send(Command::Fade(tag, to, seconds));
    }

    /// After so many seconds it goes silent, within so many more.
    pub(crate) fn end(&mut self, Tag(tag): Tag, after: f32, within: f32) {
        self.send(Command::End(tag, after, within));
    }

    /// Whether anybody listens: a device that is open asks for more all the time.
    pub(crate) fn awake(&mut self, now: f64) -> bool {
        let beats = self.standing.beats();
        if beats != self.heard.0 {
            self.heard = (beats, now);
        }
        now - self.heard.1 < ASLEEP
    }

    /// Sounds from now on as it says, or no longer. What it is held with may change at any time.
    pub(crate) fn hold(&mut self, kind: Hold, what: Option<Held>) {
        self.standing.hold(kind, what);
    }

    pub(crate) fn held(&self, kind: Hold) -> Option<Held> {
        self.standing.held(kind)
    }

    /// Where we hear from, and which way we look.
    pub fn listen(&mut self, at: [f32; 3], yaw: f32) {
        self.ear = at;
        self.standing.listen(at, yaw);
        self.tend();
        let now = self.clock.now();
        if let Some(rooms) = &self.place.rooms
            && let Some(room) = self.inside.step(rooms, at, now).and_then(|nth| rooms.room(nth))
        {
            self.standing.set_far(room.far);
            if !self.calm {
                self.standing.set_bed(self.bank.bed(&room.bed), 0.8);
            }
        }
    }

    /// The room, the floor and what is heard when nothing happens. Without a name there is none, and
    /// nothing is heard. Takes some milliseconds, like everything about a new map.
    pub fn map(&mut self, id: &str) {
        while self.used.try_recv().is_ok() {}
        self.place = self.bank.place(id);
        self.tables = self.place.grounds.iter().map(|ground| self.bank.table(ground)).collect();
        if self.tables.is_empty() {
            self.tables.push(self.bank.table(""));
        }
        let far = self.place.rooms.as_ref().map(|r| r.far);
        let room = Echo::new(self.bank.room(id), far, self.rate.load(Relaxed));
        // Without a device nobody takes them; the old room will do.
        let _ = self.rooms.try_send(Box::new(room));
        self.inside = Inside::default();
        self.standing.set_far(0.0);
        self.calm(id.is_empty());
        if let Some(set) = self.place.set.clone() {
            self.fetch(&[&set]);
        }
    }

    /// Whether the map itself is silent, as under a podium. Otherwise it is heard when nothing happens.
    pub fn calm(&mut self, yes: bool) {
        self.calm = yes;
        // Where there are rooms, the one we are in says what is heard, as soon as we hear where we are.
        self.inside = Inside::default();
        self.standing.set_bed(if yes { None } else { self.bank.bed(&self.place.bed) }, 2.5);
    }

    /// Reads these sets of the match's recordings, for they will be needed soon.
    pub(crate) fn fetch(&mut self, sets: &[&str]) {
        let book = self.book();
        self.prepare(book.files.iter().filter(|(_, f)| sets.contains(&f.set.as_str())));
    }

    #[cfg(test)]
    pub(crate) fn bed(&self, map: &str) -> Option<u16> {
        self.bank.bed(map)
    }

    /// Everything, the game's sounds and the announcer, each 0 to 1.
    pub fn volume(&mut self, all: f32, game: f32, voice: f32) {
        self.standing.set_volume([all, game, voice]);
    }

    /// Everything falls away by so much under the blow that felled us, 1 being nearly all; 0: we are back.
    pub(crate) fn drop_all(&mut self, by: f32) {
        self.standing.drop_all(by);
    }

    /// Whether our head is under water.
    pub(crate) fn dive(&mut self, yes: bool) {
        self.standing.dive(yes);
    }

    /// What is heard from now on is played back, this fast; None: no longer. Either within so many seconds.
    pub fn replay(&mut self, speed: Option<f32>, fade: f32) {
        // A little lower for it, but not so much as a tape would be.
        let slow = speed.filter(|s| *s > 0.0 && *s < 1.0).map_or(1.0, |s| s.powf(0.4));
        self.standing.set_replay(speed.is_some(), fade, slow);
    }

    /// Whether there is a recording of it.
    pub fn has(&self, sound: Sound) -> bool {
        !self.tables[0][sound.index()].is_empty()
    }

    /// The map steps back for so many seconds, and we ourselves a little.
    pub fn duck(&mut self, seconds: f32) {
        self.send(Command::Duck(seconds));
    }

    // ── Recordings that are files of their own ───────────────────────────────

    /// The folder they are in. Without it the sounds of the pack stand in for them.
    pub fn recordings(&mut self, folder: PathBuf) {
        self.library.open(folder);
    }

    /// Whether there is such a recording, by its folder and name.
    pub(crate) fn is_there(&self, name: &str) -> bool {
        self.library.is_there(name)
    }

    /// One of its folders, if it is there.
    pub(crate) fn folder(&self, name: &str) -> Option<PathBuf> {
        self.library.folder(name)
    }

    /// Nobody needs those any more that it says yes to. What is heard of them still goes on.
    pub(crate) fn forget_recordings(&mut self, gone: impl Fn(&str) -> bool) {
        for place in self.library.drop_those(gone) {
            self.shelf.clear(place);
        }
    }

    pub(crate) fn book(&self) -> Arc<Book> {
        self.bank.book.clone()
    }

    /// Puts what was read meanwhile where the mixer finds it. Every now and then is enough.
    pub(crate) fn tend(&mut self) {
        while let Some((name, clip)) = self.library.next(false) {
            self.keep(name, clip);
        }
        self.shelf.send();
    }

    /// The same, and waits for all that is on its way. For checks.
    #[doc(hidden)]
    pub fn settle(&mut self) {
        while let Some((name, clip)) = self.library.next(true) {
            self.keep(name, clip);
        }
        self.shelf.send();
    }

    /// Nothing is left to chance from here on: always the first take, and always as much out of tune.
    /// For checks.
    #[doc(hidden)]
    pub fn plain(&mut self) {
        self.dice = 0;
    }

    fn keep(&mut self, name: String, clip: Clip) {
        if let Some(place) = self.shelf.put(clip) {
            self.library.put(name, place);
        }
    }

    /// Where a recording is. If it was not asked for before, it is sent for.
    pub(crate) fn look(&mut self, name: &str, round: bool) -> Found {
        match self.library.find(name, round) {
            Found::Here(place) if !self.shelf.told(place) => Found::Coming,
            found => found,
        }
    }

    /// Its place on the shelf, if the recording is here. Otherwise it is sent for.
    pub(crate) fn recording(&mut self, name: &str, round: bool) -> Option<u16> {
        match self.look(name, round) {
            Found::Here(place) => Some(place),
            _ => None,
        }
    }

    /// Reads all takes of some of them, for they will be needed soon.
    pub(crate) fn prepare<'a>(&mut self, files: impl Iterator<Item = (&'a String, &'a File)>) {
        for (name, file) in files {
            for n in 1..=file.n {
                self.recording(&format!("{}/{name}_{n}", file.from), file.round);
            }
        }
        self.tend();
    }

    /// A take of it that is here: this one, else any but the last, else the first.
    pub(crate) fn take_of(&mut self, name: &str, file: &File, which: u8) -> Option<u16> {
        let find = |speaker: &mut Speaker, n: u8| {
            let place = speaker.recording(&format!("{}/{name}_{n}", file.from), file.round)?;
            speaker.takes.insert(name.into(), n);
            Some(place)
        };
        if which > 0 {
            return find(self, which);
        }
        let mut n = 1 + (self.roll() % u32::from(file.n.max(1))) as u8;
        if file.n > 1 && self.takes.get(name) == Some(&n) {
            n = n % file.n + 1;
        }
        find(self, n).or_else(|| find(self, 1))
    }

    /// Any take of a sound of the pack by its name there.
    pub(crate) fn made(&mut self, name: &str) -> Option<u16> {
        let takes = self.bank.named(name)?;
        Some(takes.start + (self.roll() % takes.len().max(1) as u32) as u16)
    }

    /// A recording by its name in `samples.ts`, or what stands in for it: how loud it is, and how fast
    /// this time.
    pub(crate) fn sample(&mut self, name: &str, file: &File, which: u8) -> Option<(u16, f32, f32)> {
        if let Some(clip) = self.take_of(name, file, which) {
            return Some((clip, file.gain, 1.0 + self.any() * file.vary));
        }
        if let Some(clip) = self.made(&format!("made.{name}")) {
            return Some((clip, 1.0, 1.0));
        }
        // The same as one that has a name of its own among the pages' sounds.
        let book = self.book();
        let page = book.pages.values().find(|p| p.file.as_deref() == Some(name))?;
        Some((self.made(&page.made.first()?.1)?, 1.0, 1.0))
    }

    pub(crate) fn seconds(&self, clip: u16) -> f32 {
        let own = self.shelf.here.get(usize::from(clip.wrapping_sub(self.shelf.from)));
        self.bank.clips.get(usize::from(clip)).or(own).map_or(0.0, |c| c.seconds())
    }

    pub(crate) fn stereo(&self, clip: u16) -> bool {
        let own = self.shelf.here.get(usize::from(clip.wrapping_sub(self.shelf.from)));
        self.bank.clips.get(usize::from(clip)).or(own).is_some_and(|c| c.stereo)
    }
}
