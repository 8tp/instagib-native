//! Which song plays, and when: `src/music/player.ts`. Two decks, so that one song can go while the next
//! one comes. It has no clock of its own: every call says what time it is, in seconds.

use super::rotation::Rotation;
use super::songs::Song;
use super::{Mode, Place};

/// What the decks are to it.
pub(crate) trait Desk {
    /// Silent until it is faded in.
    fn load(&mut self, deck: usize, song: &Song, from: f32);
    fn play(&mut self, deck: usize);
    fn pause(&mut self, deck: usize);
    /// Lets go of the song.
    fn drop(&mut self, deck: usize);
    /// Two at once stay equally loud together.
    fn fade(&mut self, deck: usize, to: f32, seconds: f32);
    /// As soon as this deck's song is at `at`, the other one begins and this one goes.
    fn cross(&mut self, deck: usize, at: f64, seconds: f32);
    /// Not after all.
    fn stay(&mut self);
    /// Whether that has happened since, from this deck.
    fn crossed(&mut self, deck: usize) -> bool;
    /// Seconds into its song, and how long that is, endless until it is known.
    fn time(&self, deck: usize) -> (f32, f32);
    fn ended(&self, deck: usize) -> bool;
    fn failed(&self, deck: usize) -> bool;
    fn level(&mut self, v: f32);
    /// How it sounds there.
    fn room(&mut self, place: Place);
}

/// What is so at the moment.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Now {
    pub mode: Mode,
    /// With the whole game's in it.
    pub volume: f32,
    /// The same for the tunes, which are effects; 0: switched off.
    pub tunes: f32,
    pub shuffle: bool,
    /// None: a match is being read.
    pub place: Option<Place>,
    pub map: String,
    /// 1, or how much is left of it under something that has to be heard.
    pub quiet: f32,
    /// Nobody sits there: the window is put away.
    pub hidden: bool,
    /// Something else is playing that the songs wait for.
    pub hold: bool,
}

/// What a page shows of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    pub name: String,
    /// It is heard. Otherwise it is the one that would come.
    pub on: bool,
    /// Seconds since it began.
    pub since: f32,
}

/// The hum is the point there.
const SILENT_MAPS: [&str; 1] = ["backrooms"];
/// One song into the next: it begins on a bar line of the one that goes.
pub(crate) const CROSS: f32 = 3.5;
const SKIP: f32 = 1.0;
/// From the menu into a match, and back.
const MOVE: f32 = 1.4;
/// Out of silence, on the beat.
const START: f32 = 0.02;
const PAUSE: f32 = 0.25;
/// A third song while two are still changing over: the first goes at once.
const HOP: f32 = 0.06;
/// The next one is read this long before it is needed.
const AHEAD: f32 = 20.0;
/// "Previous" later than this starts the same one again.
const AGAIN: f32 = 4.0;

/// How loud. In a match: as much as leaves the steps and rails of others to be heard.
fn place_level(place: Place) -> f32 {
    match place {
        Place::Menu => 1.0,
        Place::After => 0.7,
        Place::Match | Place::End => 0.3,
    }
}

/// Where in a song of this length the next one comes in.
pub(crate) fn turn_of(long: f32, bpm: f64) -> f64 {
    let bar = 240.0 / bpm;
    ((f64::from(long - CROSS) / bar + 1e-6).floor() * bar).max(0.0)
}

/// What the music was chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Menu,
    Match,
}

/// A deck that goes: when it is silent, and whether its song is done with.
type Due = Option<(f64, bool)>;

pub(crate) struct Player<D> {
    pub desk: D,
    now: Now,
    time: f64,
    i: usize,
    song: Option<usize>,
    scene: Option<Scene>,
    runs: bool,
    /// On the other deck, and whether it is told when to begin.
    waits: Option<usize>,
    told: bool,
    paused: bool,
    began: f64,
    /// Where the menu's song was left, before its end.
    menu_at: f32,
    bad: Vec<usize>,
    due: [Due; 2],
    hop: Option<(f64, usize, f32, f32)>,
    rotation: Rotation,
    /// Of each song, whether a match may have it.
    for_match: Vec<bool>,
}

impl<D: Desk> Player<D> {
    pub fn new(desk: D, rotation: Rotation, songs: &[Song], now: Now) -> Player<D> {
        let mut player = Player {
            desk,
            now,
            time: 0.0,
            i: 0,
            song: None,
            scene: None,
            runs: false,
            waits: None,
            told: false,
            paused: false,
            began: 0.0,
            menu_at: 0.0,
            bad: Vec::new(),
            due: [None; 2],
            hop: None,
            rotation,
            for_match: songs.iter().map(|s| !s.menu()).collect(),
        };
        player.settle();
        player
    }

    pub fn now(&self) -> &Now {
        &self.now
    }

    /// The ids of the match songs among the last four, for the next visit.
    pub fn recent(&self) -> impl Iterator<Item = &str> {
        self.rotation.recent().iter().map(|i| self.rotation.song(*i)).filter(|s| !s.menu()).map(|s| s.id.as_str())
    }

    // ── What a player does ──────────────────────────────────────────────────

    pub fn toggle(&mut self, time: f64) {
        self.step(time);
        self.paused = self.runs;
        self.settle();
    }

    pub fn skip(&mut self, time: f64) {
        self.step(time);
        if let Some(song) = self.song {
            let next = self.next().unwrap_or(song);
            self.put(next, SKIP, 0.0);
        }
        self.paused = false;
        self.settle();
    }

    pub fn back(&mut self, time: f64) {
        self.step(time);
        if let Some(song) = self.song {
            let again = self.desk.time(self.i).0 > AGAIN;
            let may = self.may(self.scene);
            let before = if again { None } else { self.rotation.prev(may) };
            self.put(before.unwrap_or(song), SKIP, 0.0);
        }
        self.paused = false;
        self.settle();
    }

    /// Something is different from now on.
    pub fn update(&mut self, now: Now, time: f64) {
        self.step(time);
        if now != self.now {
            if now.shuffle != self.now.shuffle {
                self.rotation.shuffle(now.shuffle);
                self.no_next();
            }
            self.now = now;
            self.settle();
        }
    }

    /// Time goes on.
    pub fn step(&mut self, time: f64) {
        self.time = time;
        if self.told && self.desk.crossed(self.i) {
            self.crossed();
        }
        for i in 0..2 {
            if let Some((_, drop)) = self.due[i].filter(|(at, _)| *at <= time) {
                self.due[i] = None;
                if drop { self.desk.drop(i) } else { self.desk.pause(i) }
            }
        }
        if let Some((_, song, fade, at)) = self.hop.take_if(|(t, ..)| *t <= time) {
            self.due[1 - self.i] = None;
            self.put(song, fade, at);
        }
        if self.waits.is_some() && self.desk.failed(1 - self.i) {
            self.bad.extend(self.waits);
            self.no_next();
        }
        let Some(song) = self.song.filter(|_| self.runs) else { return };
        if self.desk.failed(self.i) {
            self.bad.push(song);
            self.runs = false;
            match self.next() {
                Some(next) => self.put(next, START, 0.0),
                // None can be had: silence, until we are somewhere else.
                None => self.song = None,
            }
        } else if self.desk.ended(self.i) {
            // Nothing came in time.
            self.runs = false;
            let next = self.next().unwrap_or(song);
            self.put(next, START, 0.0);
        } else {
            self.soon(song);
        }
    }

    pub fn playing(&self) -> Option<Playing> {
        let scene = self.wanted()?;
        if self.bad.len() >= self.for_match.len() {
            return None;
        }
        let own = self.rotation.own(self.may(Some(scene)), self.menu_at > 0.0).filter(|_| scene == Scene::Menu);
        let id = self.song.or(own).or_else(|| self.rotation.peek(self.may(Some(scene))))?;
        let name = self.rotation.song(id).name.clone();
        Some(Playing { name, on: self.runs, since: (self.time - self.began) as f32 })
    }

    // ── What it makes of it ─────────────────────────────────────────────────

    fn settle(&mut self) {
        let scene = self.wanted();
        if scene != self.scene {
            // It may only have been the disk.
            self.bad.clear();
        }
        let Some(scene) = scene.filter(|_| !self.paused && !self.now.hidden && self.now.volume > 0.0) else {
            return self.stop(self.wanted() == self.scene);
        };
        let place = self.now.place.unwrap_or(Place::Menu);
        self.desk.room(place);
        self.desk.level(self.now.volume * self.now.quiet * place_level(place));
        if Some(scene) != self.scene || self.song.is_none() && self.hop.is_none() {
            self.begin(scene);
        } else if !self.runs && self.song.is_some() {
            self.run(PAUSE);
        }
    }

    fn wanted(&self) -> Option<Scene> {
        let Now { mode, place, map, hold, .. } = &self.now;
        match (mode, place.as_ref()?) {
            _ if *hold => None,
            (Mode::Off, _) | (_, Place::End) => None,
            (_, Place::Menu) => Some(Scene::Menu),
            (Mode::Menu, _) => None,
            (Mode::All, _) => (!SILENT_MAPS.contains(&map.as_str())).then_some(Scene::Match),
        }
    }

    /// Which songs can be had. On the menu all of them come round; it starts with its own.
    fn may(&self, scene: Option<Scene>) -> impl Fn(usize) -> bool + use<D> {
        let mut may: Vec<bool> = self.for_match.iter().map(|yes| *yes || scene == Some(Scene::Menu)).collect();
        for i in &self.bad {
            may[*i] = false;
        }
        move |i| may[i]
    }

    fn next(&mut self) -> Option<usize> {
        let may = self.may(self.scene);
        self.rotation.next(may)
    }

    fn begin(&mut self, scene: Scene) {
        if self.song.is_some() {
            self.leave();
        }
        self.scene = Some(scene);
        if scene == Scene::Menu
            && let Some(own) = self.rotation.own(self.may(self.scene), self.menu_at > 0.0)
        {
            let at = if self.rotation.recent().contains(&own) { self.menu_at } else { 0.0 };
            self.rotation.go(own);
            return self.put(own, MOVE, at);
        }
        if let Some(next) = self.next() {
            self.put(next, MOVE, 0.0);
        }
    }

    /// This song now, on the deck that is free.
    fn put(&mut self, song: usize, fade: f32, at: f32) {
        self.stay();
        let free = 1 - self.i;
        if self.due[free].is_some() {
            self.desk.fade(free, 0.0, HOP * 0.8);
            self.hop = Some((self.time + f64::from(HOP), song, fade, at));
            return;
        }
        // There is something to fade out of.
        let after = self.runs || self.due[self.i].is_some();
        if self.song.is_some() {
            self.go_away(self.i, if self.runs { fade } else { 0.0 }, true);
        }
        self.i = free;
        if self.waits.take() != Some(song) {
            self.desk.load(free, self.rotation.song(song), at);
        }
        self.song = Some(song);
        self.began = self.time;
        let soft = after || at > 0.0 || self.scene == Some(Scene::Match);
        self.run(if soft { fade } else { START });
    }

    fn run(&mut self, fade: f32) {
        self.due[self.i] = None;
        self.runs = true;
        self.desk.fade(self.i, 1.0, fade);
        self.desk.play(self.i);
    }

    /// `stays`: only for a while, it goes on from here.
    fn stop(&mut self, stays: bool) {
        self.stay();
        if !stays {
            self.leave();
        } else if self.runs {
            self.go_away(self.i, PAUSE, false);
        }
        self.runs = false;
    }

    fn leave(&mut self) {
        if let Some(song) = self.song {
            if self.scene == Some(Scene::Menu) {
                let (at, long) = self.desk.time(self.i);
                let goes_on = self.rotation.song(song).menu() && long - at > AHEAD;
                self.menu_at = if goes_on { at } else { 0.0 };
            }
            self.go_away(self.i, if self.runs { MOVE } else { 0.0 }, true);
        }
        self.stay();
        self.no_next();
        self.runs = false;
        (self.song, self.scene) = (None, None);
    }

    /// No change of songs after all.
    fn stay(&mut self) {
        if std::mem::take(&mut self.told) {
            self.desk.stay();
            // It may just have begun.
            self.desk.pause(1 - self.i);
        }
        self.hop = None;
    }

    fn go_away(&mut self, i: usize, seconds: f32, drop: bool) {
        self.desk.fade(i, 0.0, seconds);
        self.due[i] = Some((self.time + f64::from(seconds), drop));
    }

    /// The next song is read in time, and begins on its bar line.
    fn soon(&mut self, song: usize) {
        let (at, long) = self.desk.time(self.i);
        if !long.is_finite() {
            return;
        }
        let turn = turn_of(long, self.rotation.song(song).bpm);
        let wait = turn - f64::from(at);
        let other = 1 - self.i;
        if wait > f64::from(AHEAD) {
            return;
        }
        if self.waits.is_none() && self.due[other].is_none() {
            let next = self.rotation.peek(self.may(self.scene)).unwrap_or(song);
            self.desk.load(other, self.rotation.song(next), 0.0);
            self.waits = Some(next);
        }
        if self.waits.is_some() && !self.told && wait < 2.0 {
            self.told = true;
            self.desk.cross(self.i, turn, CROSS);
        }
    }

    /// The other deck's song has begun.
    fn crossed(&mut self) {
        self.told = false;
        let Some(next) = self.waits.take() else { return };
        if self.rotation.peek(self.may(self.scene)) == Some(next) {
            self.next();
        } else {
            self.rotation.go(next);
        }
        self.due[self.i] = Some((self.time + f64::from(CROSS), true));
        self.i = 1 - self.i;
        (self.song, self.began) = (Some(next), self.time);
    }

    fn no_next(&mut self) {
        if self.waits.is_some() {
            self.stay();
            self.waits = None;
            self.desk.drop(1 - self.i);
        }
    }
}
