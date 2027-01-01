//! The music: songs on the menu and in a match, and a tune when it is over. `src/music/` of the web
//! game. The songs are recordings, so there is none of this without them.

mod deck;
mod player;
mod resample;
mod rotation;
mod songs;
mod stream;
#[cfg(test)]
mod tests;
mod tunes;

use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) use deck::{Board, Knob, Pair, pair};
pub use player::Playing;
use player::{Desk, Now, Player};
use rotation::{Dice, Rotation};
use serde::{Deserialize, Serialize};
use songs::Song;
pub(crate) use songs::Songs;
use tunes::{Bell, Tunes};
pub use tunes::{Result, Verdict, tune_for};

use crate::clock::Clock;
use crate::speaker::{Play, Speaker, Tag};
use crate::voice::Pool;

/// Where there is to be music.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    All,
    Menu,
    Off,
}

/// Where we are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Menu,
    Match,
    /// The replays when it is over.
    End,
    /// The results.
    After,
}

/// The player's own settings, and what they are at first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wishes {
    pub mode: Mode,
    /// 0 to 1, beside the volume of everything.
    pub volume: f32,
    pub shuffle: bool,
    /// The tunes for winning and losing.
    pub tunes: bool,
}

impl Default for Wishes {
    fn default() -> Wishes {
        Wishes { mode: Mode::All, volume: 0.5, shuffle: true, tunes: true }
    }
}

/// What the music goes down under. What is quietest counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    /// A line of the announcer.
    Word,
    /// The blow that felled us.
    Blow,
    /// A case that is being opened.
    Case,
    /// The play of the game, or an intro.
    Film,
    /// The music of the games hall.
    Hall,
}

/// Into a match: whoever leaves at once needs no tune.
const TUNES_AFTER: f64 = 30.0;
const HZ: f32 = 650.0;
const STEPS: f32 = -18.0;

impl Desk for Board {
    fn load(&mut self, deck: usize, song: &Song, from: f32) {
        Board::load(self, deck, &song.id, from, None);
    }

    fn play(&mut self, deck: usize) {
        Board::play(self, deck);
    }

    fn pause(&mut self, deck: usize) {
        Board::pause(self, deck);
    }

    fn drop(&mut self, deck: usize) {
        Board::drop(self, deck);
    }

    fn fade(&mut self, deck: usize, to: f32, seconds: f32) {
        Board::fade(self, deck, to, seconds);
    }

    fn cross(&mut self, deck: usize, at: f64, seconds: f32) {
        Board::cross(self, deck, at, seconds);
    }

    fn stay(&mut self) {
        Board::stay(self);
    }

    fn crossed(&mut self, deck: usize) -> bool {
        Board::crossed(self, deck)
    }

    fn time(&self, deck: usize) -> (f32, f32) {
        self.flow(deck).map_or((0.0, f32::INFINITY), |f| (f.at(), f.long()))
    }

    fn ended(&self, deck: usize) -> bool {
        self.flow(deck).is_some_and(|f| f.ended())
    }

    fn failed(&self, deck: usize) -> bool {
        self.flow(deck).is_some_and(|f| f.failed())
    }

    fn level(&mut self, v: f32) {
        self.glide(Knob::Level, v, 0.06, 0.35);
    }

    fn room(&mut self, place: Place) {
        self.turn(Knob::Hz, if place == Place::After { HZ } else { deck::OPEN }, 0.25);
        self.turn(Knob::Steps, if place == Place::Match { STEPS } else { 0.0 }, 0.25);
    }
}

impl Bell for Speaker {
    fn get(&mut self, id: &str) -> Option<f32> {
        let clip = self.recording(&format!("music/{id}"), false)?;
        Some(self.seconds(clip))
    }

    fn forget(&mut self, id: &str) {
        let name = format!("music/{id}");
        self.forget_recordings(|n| n == name);
    }

    fn start(&mut self, id: &str, from: f32, gain: f32) -> Option<Tag> {
        let clip = self.recording(&format!("music/{id}"), false)?;
        Some(Speaker::start(self, clip, Play { gain, from, pool: Pool::Film, ..Play::default() }))
    }

    fn level(&mut self, tag: Tag, share: f32, tau: f32) {
        self.fade(tag, share, tau);
    }
}

pub struct Music {
    player: Player<Board>,
    tunes: Tunes,
    now: Now,
    #[doc(hidden)]
    pub clock: Clock,
    /// What it goes down under, how much is left of it, and until when.
    under: Vec<(Under, f32, f64)>,
    /// Since when we are in a match.
    since: Option<f64>,
    wishes: Wishes,
    /// Everything, and the game's sounds: the tunes are some of them.
    volume: [f32; 2],
}

impl Music {
    /// None without the recordings. `recent`: what [`Music::recent`] said when the program ended last.
    pub fn new(speaker: &mut Speaker, recent: &[String]) -> Option<Music> {
        let Songs { songs, tunes } = speaker.book().music.clone();
        let root = speaker.folder("music").filter(|_| !songs.is_empty())?;
        let mut board = speaker.songs.take()?;
        board.at(root);
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(7, |t| t.as_nanos() as u64);
        let wishes = Wishes::default();
        let now = Now {
            mode: wishes.mode,
            volume: 0.0,
            tunes: 0.0,
            shuffle: wishes.shuffle,
            place: None,
            map: String::new(),
            quiet: 1.0,
            hidden: false,
            hold: false,
        };
        let rotation = Rotation::new(songs.clone(), wishes.shuffle, recent, Dice::new(seed));
        Some(Music {
            player: Player::new(board, rotation, &songs, now.clone()),
            tunes: Tunes::new(tunes, recent, Dice::new(seed >> 7)),
            now,
            clock: Clock::default(),
            under: Vec::new(),
            since: None,
            wishes,
            volume: [0.0, 1.0],
        })
    }

    fn time(&self) -> f64 {
        self.clock.now()
    }

    /// `all`, `game`: the volume of everything, and of the game's own sounds.
    pub fn wishes(&mut self, wishes: Wishes, all: f32, game: f32) {
        (self.wishes, self.volume) = (wishes, [all, game]);
    }

    /// Where we are. None: a match is being read.
    pub fn place(&mut self, place: Option<Place>, map: &str) {
        self.now.place = place;
        if self.now.map != map {
            self.now.map = map.into();
        }
    }

    /// The window is put away: no music for an empty chair.
    pub fn hide(&mut self, hidden: bool) {
        self.now.hidden = hidden;
    }

    /// Down to this share of itself until it is told 1, or for so many seconds.
    pub fn under(&mut self, what: Under, share: f32, seconds: Option<f32>) {
        let until = seconds.map_or(f64::INFINITY, |s| self.time() + f64::from(s));
        self.under.retain(|(w, ..)| *w != what);
        if share < 1.0 {
            self.under.push((what, share, until));
        }
    }

    /// The tune for a result. False: there is none to be had, so the short sting has to do.
    pub fn tune(&mut self, speaker: &mut Speaker, verdict: Verdict) -> bool {
        let time = self.time();
        self.tunes.play(speaker, verdict, &self.now, time)
    }

    /// Once a frame, on every page and in every match.
    pub fn step(&mut self, speaker: &mut Speaker) {
        let time = self.time();
        self.under.retain(|(.., until)| *until > time);
        let [all, game] = self.volume;
        let Wishes { mode, volume, shuffle, tunes } = self.wishes;
        self.now = Now {
            mode,
            volume: all * volume,
            tunes: if tunes { all * game } else { 0.0 },
            shuffle,
            quiet: self.under.iter().fold(1.0, |q, (_, share, _)| q.min(*share)),
            hold: self.tunes.busy(time),
            ..std::mem::replace(&mut self.now, self.player.now().clone())
        };
        self.tunes.level(speaker, &self.now);
        self.now.hold = self.tunes.busy(time);
        self.player.update(self.now.clone(), time);
        self.player.desk.tend();
        let plays = self.now.place == Some(Place::Match);
        self.since = if plays { self.since.or(Some(time)) } else { None };
        if self.since.is_some_and(|since| time - since > TUNES_AFTER) {
            self.tunes.fetch(speaker, &self.now);
        }
    }

    pub fn toggle(&mut self) {
        self.player.toggle(self.time());
    }

    pub fn skip(&mut self) {
        self.player.skip(self.time());
    }

    pub fn back(&mut self) {
        self.player.back(self.time());
    }

    /// What is playing, or would. None: there is no music here.
    pub fn playing(&self) -> Option<Playing> {
        self.player.playing()
    }

    /// What was heard last, for the next visit: four songs of the matches, and a tune of each kind.
    pub fn recent(&self) -> Vec<String> {
        self.player.recent().map(str::to_owned).chain(self.tunes.last.iter().cloned()).collect()
    }
}
