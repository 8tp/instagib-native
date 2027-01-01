//! The games hall: what a moment at the machine we sit at sounds like. `src/game/hub/corner-ears.ts`.

mod hall;

use std::collections::HashMap;

pub(crate) use hall::Carries;
use hall::{BAND, Hall};
pub use hall::{Block, HallPlace};

use crate::book::{Hit, Moment, rung};
use crate::speaker::{Play, Speaker, Tag, higher};
use crate::standing::{Held, Hold};
use crate::voice::Pool;

/// No more balls than these strike pins at once.
const PINS: usize = 6;
/// Seconds. The same thing twice within them is one thing.
const TWICE: f64 = 0.025;
/// A sound in the middle goes through the browser's panner as well, and comes out softer.
const MIDDLE: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// Of the mood: a show of its own is on, the jackpot is being counted.
const SHOW: u8 = 1;
const POT: u8 = 2;

struct Heard {
    tag: Tag,
    file: String,
    gain: f32,
    ends: f64,
    /// At our machine, and not somebody else's.
    own: bool,
}

/// What somebody at a machine has won, each clearly more than the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Won {
    Win,
    Good,
    Big,
    Jackpot,
}

/// Where we hear the hall from: our head, the way we look, and the hall.
pub struct Stand<'a> {
    pub at: [f32; 3],
    pub yaw: f32,
    pub hall: Option<&'a HallPlace>,
}

#[derive(Default)]
pub struct Corner {
    /// The machine we sit at, and how far it has come.
    game: Option<(String, u8)>,
    heard: Vec<Heard>,
    /// When each was last heard.
    last: HashMap<String, f64>,
    /// When the coins of a jackpot have to end, and from when on they fall away: others' do.
    coins: Option<(f64, f64, f32)>,
    /// A jackpot was won at our machine then: its band is yet to begin, and the announcer's word to come.
    band: Option<f64>,
    word: Option<f64>,
    hall: Hall,
    ear: Option<([f32; 3], f32)>,
    inside: bool,
    /// Until when the sound of sitting down may still come: its recording is perhaps being read.
    sits: f64,
}

/// Seconds after which it is too late to sound like sitting down.
const SITS: f64 = 1.0;
const BAND_FILE: &str = "corner/music/jackpot-band";
const BAND_GAIN: f32 = 0.89;

fn louder(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl Corner {
    /// Reads these sets of the hall's recordings, for they will be needed soon.
    fn prepare(&self, speaker: &mut Speaker, sets: &[impl AsRef<str>]) {
        let book = speaker.book();
        for set in sets {
            speaker.prepare(book.corner.files.iter().filter(|(_, f)| f.set == set.as_ref()));
        }
    }

    /// Down at a machine, or up again.
    pub(crate) fn sit(&mut self, speaker: &mut Speaker, game: Option<&str>, now: f64) {
        if self.game.as_ref().map(|(g, _)| g.as_str()) == game {
            return;
        }
        let was = self.game.take();
        speaker.hold(Hold::Reels, None);
        if was.as_ref().is_some_and(|(_, mood)| mood & SHOW != 0) {
            self.hall.film(speaker, None, now);
        }
        if was.as_ref().is_some_and(|(_, mood)| mood & POT != 0) {
            // Gone before its film began.
            self.hall.sooner(now + BAND);
        }
        let book = speaker.book();
        if let Some(machine) = game.and_then(|g| book.corner.games.get(g)) {
            self.game = game.map(|g| (g.to_owned(), 0));
            self.prepare(speaker, &machine.sets);
            if machine.sets.iter().any(|set| set == "pot") {
                speaker.recording(BAND_FILE, false);
            }
            self.sits = now + SITS;
            self.greet(speaker, now);
        } else if was.is_some() {
            self.hit(speaker, &Hit { file: "stand-up".into(), ..Hit::default() }, true, now);
        }
    }

    fn greet(&mut self, speaker: &mut Speaker, now: f64) {
        if now < self.sits && self.clip(speaker, "sit", 1).and(self.clip(speaker, "wake", 1)).is_some() {
            self.sits = 0.0;
            self.hit(speaker, &Hit { file: "sit".into(), ..Hit::default() }, true, now);
            self.hit(speaker, &Hit { file: "wake".into(), after: 0.35, ..Hit::default() }, true, now);
        }
    }

    /// A moment at our machine by its name there. False: we sit at none, or it knows no such moment.
    pub(crate) fn play(&mut self, speaker: &mut Speaker, name: &str, detail: f32, now: f64) -> bool {
        let Some((game, mood)) = &mut self.game else { return false };
        let book = speaker.book();
        let Some(machine) = book.corner.games.get(game.as_str()) else { return false };
        // What is not in the table is silent on purpose: nothing rises while one waits, and losing is quiet.
        let Some(says) = machine.says.get(name) else { return true };
        let Some((_, steps)) = says.iter().find(|(moods, _)| moods >> *mood & 1 == 1) else { return true };
        let Some((_, is)) = rung(steps, detail, |s| s.0) else { return true };
        *mood = (*mood | is.now) & !is.not;
        let game = game.clone();
        if name == "press" {
            self.make_way(speaker, now);
        }
        self.moment(speaker, &game, is, now);
        true
    }

    fn moment(&mut self, speaker: &mut Speaker, game: &str, is: &Moment, now: f64) {
        for hit in &is.hits {
            self.hit(speaker, hit, true, now);
        }
        match is.reels.as_deref() {
            Some("run") => {
                let name = format!("{game}-run");
                let held = self.clip(speaker, &name, 1).map(|(clip, gain)| Held {
                    clip,
                    gain: gain * MIDDLE,
                    speed: 1.0,
                    side: 0.0,
                    echo: 0.0,
                    at: None,
                });
                speaker.hold(Hold::Reels, held);
            }
            Some(_) => speaker.hold(Hold::Reels, None),
            None => {}
        }
        match is.film.as_deref() {
            Some("none") => self.hall.film(speaker, None, now),
            Some(name) => self.hall.film(speaker, Some(name), now),
            None => {}
        }
        if let Some((share, seconds)) = is.room {
            self.hall.make_room(speaker, share, seconds, now);
        }
        if is.hush {
            // The bell says when.
            self.hall.hush(speaker, now + 30.0, now);
        }
        if is.pot {
            self.jackpot(speaker, true, 0.0, now);
        }
        if is.paid {
            self.coins = None;
            speaker.hold(Hold::Coins, None);
        }
    }

    /// The case battle, wherever one stands. `detail` of a count: how high the sum is, below 0 theirs.
    /// Without a name it only gets ready.
    pub(crate) fn battle(&mut self, speaker: &mut Speaker, cue: &str, detail: f32, now: f64) {
        if cue.is_empty() {
            return self.prepare(speaker, &["battle"]);
        }
        let book = speaker.book();
        let Some((_, is)) = book.corner.battle.get(cue).and_then(|steps| rung(steps, detail, |s| s.0)) else { return };
        for hit in &is.hits {
            self.hit(speaker, hit, true, now);
        }
    }

    /// A recording of the hall, and how loud it is beside the others.
    fn clip(&self, speaker: &mut Speaker, name: &str, take: u8) -> Option<(u16, f32)> {
        let book = speaker.book();
        let file = book.corner.files.get(name)?;
        if let Some(clip) = speaker.take_of(name, file, take) {
            return Some((clip, file.gain));
        }
        // Three of them are the pages' own, and those have something that stands in.
        let page = book.pages.values().find(|p| p.file.as_deref() == Some(name))?;
        Some((speaker.made(&page.made.first()?.1)?, 1.0))
    }

    fn hit(&mut self, speaker: &mut Speaker, hit: &Hit, own: bool, now: f64) {
        let Hit { file, after, st, db, pan, take } = hit;
        let at = now + f64::from(*after);
        if *take == 0 && self.last.get(file).is_some_and(|last| (at - last).abs() < TWICE) {
            return;
        }
        let Some((clip, gain)) = self.clip(speaker, file, *take) else { return };
        self.last.insert(file.clone(), at);
        self.heard.retain(|h| h.ends > now);
        let mut gain = gain * louder(*db) * if speaker.stereo(clip) { 1.0 } else { MIDDLE };
        if file == "drop-pin" {
            // Many balls: each a little quieter.
            let pins = self.heard.iter().filter(|h| h.file == *file).count();
            if pins >= PINS {
                return;
            }
            gain *= (1.0 + 0.1 * speaker.any()) / (1.0 + pins as f32 * 0.5).sqrt();
        }
        let speed = higher(*st);
        let how =
            Play { gain, side: pan.clamp(-1.0, 1.0), pool: Pool::Corner, after: *after, speed, ..Play::default() };
        let tag = speaker.start(clip, how);
        let ends = at + f64::from(speaker.seconds(clip) / speed);
        self.heard.push(Heard { tag, file: file.clone(), gain: 1.0, ends, own });
    }

    /// The next bet: a win is over at once, a big one goes on underneath.
    fn make_way(&mut self, speaker: &mut Speaker, now: f64) {
        let mut wins: Vec<&mut Heard> = self.heard.iter_mut().filter(|h| h.own && h.ends > now).collect();
        wins.retain(|h| h.file.starts_with("win-") || h.file.starts_with("big-"));
        let big = wins.iter().any(|h| h.file.starts_with("big-"));
        for h in wins {
            h.gain *= if big { 0.35 } else { 0.0 };
            speaker.fade(h.tag, h.gain, 0.03);
        }
    }

    /// Ours: bell, band and coins while the number counts. Somebody else's: bell and coins, as far as
    /// the lot goes; from out there the walls take the edge off.
    fn jackpot(&mut self, speaker: &mut Speaker, ours: bool, pan: f32, now: f64) {
        self.hall.hush(speaker, now + if ours { BAND } else { 7.5 }, now);
        self.prepare(speaker, &["pot"]);
        let (db, share) = match (ours, self.inside) {
            (true, _) => (0.0, 0.56),
            (_, true) => (-3.0, 0.4),
            _ => (-8.0, 0.2),
        };
        self.hit(speaker, &Hit { file: "bell".into(), pan, db, ..Hit::default() }, ours, now);
        if let Some((clip, gain)) = self.clip(speaker, "fountain", 1) {
            let gain = gain * MIDDLE * share;
            speaker.hold(Hold::Coins, Some(Held { clip, gain, speed: 1.0, side: pan, echo: 0.0, at: None }));
            self.coins = Some(if ours { (now + 8.0, now + 8.0, gain) } else { (now + 6.5, now + 5.0, gain) });
        }
        if ours {
            (self.band, self.word) = (Some(now), Some(now + 1.25));
        }
    }

    /// Somebody else won, at a machine that is there. `game`: which one.
    pub fn won(&mut self, speaker: &mut Speaker, what: Won, game: &str, seat: [f32; 3], now: f64) {
        let Some((at, yaw)) = self.ear else { return };
        let (x, z) = (seat[0] - at[0], seat[2] - at[2]);
        let far = x.hypot(z);
        let pan = if far < 0.5 { 0.0 } else { (x * yaw.cos() - z * yaw.sin()) / far * 0.7 };
        let book = speaker.book();
        let carries = |what: &str| book.corner.hall.win.get(what).map_or(0.0, |m| 0.5 * (1.0 - far / m).max(0.0));
        let (file, take, gain) = match what {
            Won::Jackpot => return self.jackpot(speaker, false, pan, now),
            Won::Big => ("bell".into(), 0, if self.inside { 0.5 } else { 0.0 }),
            Won::Good => (format!("win-{game}"), 2, carries("good")),
            Won::Win => (format!("win-{game}"), 1, carries("win")),
        };
        if gain > 0.0 {
            self.hit(speaker, &Hit { file, take, pan, db: 20.0 * gain.log10(), ..Hit::default() }, false, now);
        }
    }

    /// Every frame in the Drive-in: where we stand there. None: we left it. `taken`: the games somebody
    /// sits at, for their wins are heard in the hall.
    pub fn stand<'a>(
        &mut self,
        speaker: &mut Speaker,
        stand: Option<Stand>,
        taken: impl IntoIterator<Item = &'a str>,
        now: f64,
    ) {
        let (was, book) = (self.ear, speaker.book());
        self.ear = stand.as_ref().map(|s| (s.at, s.yaw));
        let hall = stand.as_ref().and_then(|s| Some((s.at, s.hall?)));
        let heard = hall.map(|(at, hall)| book.corner.hall.heard(at, hall, self.game.is_some()));
        self.inside = hall.is_some_and(|(at, hall)| book.corner.hall.inside(at, hall));
        self.hall.step(speaker, heard, now);
        if stand.is_none() {
            if was.is_some() {
                self.sit(speaker, None, now);
                self.coins = None;
                speaker.hold(Hold::Coins, None);
            }
        } else if self.inside {
            self.prepare(speaker, &["pot"]);
            for game in taken {
                self.prepare(speaker, &[format!("win-{game}")]);
            }
        }
    }

    /// The music's volume with everything in it, 0 where there is to be none but on the menu.
    pub fn music(&mut self, volume: f32) {
        self.hall.volume(volume);
    }

    /// How much is left of the songs of the lot where we stand: never both.
    pub fn songs(&self, now: f64) -> f32 {
        self.hall.songs(now)
    }

    /// Whether the announcer has to say `jackpot` now, over the band, so at 0.4 of his volume.
    pub fn word(&mut self, now: f64) -> bool {
        self.word.take_if(|at| *at <= now).is_some()
    }

    /// Once a frame.
    pub(crate) fn step(&mut self, speaker: &mut Speaker, now: f64) {
        self.greet(speaker, now);
        if let Some((ends, falls, gain)) = self.coins {
            if now >= ends {
                self.coins = None;
                speaker.hold(Hold::Coins, None);
            } else if let Some(held) = speaker.held(Hold::Coins).filter(|_| now > falls) {
                let gain = gain * (-((now - falls) / 0.5) as f32).exp();
                speaker.hold(Hold::Coins, Some(Held { gain, ..held }));
            }
        }
        if let Some(since) = self.band {
            // It goes on from where it would be.
            let late = (now - since) as f32;
            if let Some(clip) = speaker.recording(BAND_FILE, false) {
                let from = if late < 0.03 { 0.0 } else { late };
                speaker.start(clip, Play { gain: BAND_GAIN, from, pool: Pool::Corner, ..Play::default() });
                self.band = None;
            } else if late > 1.0 {
                self.band = None;
            }
        }
    }

    /// Whether the jackpot is being counted at our machine.
    pub fn counting(&self) -> bool {
        self.game.as_ref().is_some_and(|(_, mood)| mood & POT != 0)
    }
}
