//! What a match sounds like beside what [`Speaker::play`] knows: water, doors, others' cases and cars,
//! our death and the camera after it. The web game's `audio` object and the half of
//! `src/game/sfx/engine.ts` that remembers something.

use crate::bank::Sound;
use crate::book::{File, Lot, nearest};
use crate::speaker::{Far, Play, Speaker, Tag};
use crate::standing::{Held, Hold};
use crate::voice::{PAGES, Pool};

/// Our death beside our own shot, and the camera's sounds, always under it: `DEATH`, `ZOOM`, `BURST`
/// and `PARTING` of the web's engine.
const DEATH: f32 = 0.44;
const ZOOM: f32 = 0.55;
const BURST: f32 = 0.3;
const PARTING: f32 = 0.3;
/// A death is still felt so long, whatever the camera does. Afterwards it ends with it.
const FELT: f64 = 1.2;
const ENDS: f32 = 0.1;
/// Of the case battles in the Drive-in only so many are heard. One is known by where it is, and over
/// when nothing was heard of it for so long.
const BATTLES: usize = 3;
const SAME: f32 = 3.0;
const OVER: f64 = 7.0;
/// Over the last metres before it is not heard at all, a case or a car goes softly to nothing.
const LAST: f32 = 10.0;

/// What water does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Splash {
    /// Somebody goes in: an ordinary one, and one from high up.
    In,
    InBig,
    Out,
    /// A stroke, and a step up to the waist.
    Swim,
    Wade,
    /// A rail goes through the surface.
    Shot,
    /// A boost goes off below it.
    Plume,
}

/// The doors that lead somewhere else, and the lamps of the rooms behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum House {
    /// Somebody goes through, and somebody is about to.
    Through,
    Stir,
    /// The lamps go out, and strike again.
    Out,
    Strike,
}

struct Battle {
    at: [f32; 3],
    way: f32,
    heard: f64,
}

#[derive(Default)]
pub struct Scene {
    /// What the camera after our death is accompanied by.
    camera: Vec<Tag>,
    fallen: Option<(Tag, f64)>,
    battles: Vec<Battle>,
    under: bool,
}

fn carried([near, falls, ends, echo]: [f32; 4]) -> (Far, f32) {
    (Far { near, falls, ends }, echo)
}

fn pool(cat: &str) -> Pool {
    match cat {
        "impact" => Pool::Impact,
        "rail" => Pool::Rail,
        _ => Pool::Others,
    }
}

impl Scene {
    /// Another match, or none: nothing of the one before goes on.
    pub fn enter(&mut self, speaker: &mut Speaker) {
        self.back(speaker, f64::INFINITY);
        self.under(speaker, false);
        speaker.hold(Hold::Pump, None);
        speaker.replay(None, 0.0);
        self.battles.clear();
    }

    /// A recording by its name in `samples.ts`, somewhere in the world: `audio.world`.
    pub fn world(&self, speaker: &mut Speaker, name: &str, at: [f32; 3], loud: f32) {
        let book = speaker.book();
        if let Some(file) = book.files.get(name) {
            self.there(speaker, (name, file, 0), at, loud, pool(&file.cat));
        }
    }

    fn there(
        &self,
        speaker: &mut Speaker,
        (name, file, which): (&str, &File, u8),
        at: [f32; 3],
        loud: f32,
        pool: Pool,
    ) {
        let (far, echo) = carried(file.space);
        if speaker.way(at) > far.ends {
            return;
        }
        if let Some((clip, gain, speed)) = speaker.sample(name, file, which) {
            speaker.start(clip, Play { gain: gain * loud, speed, echo, at: Some((at, far)), pool, ..Play::default() });
        }
    }

    /// The same without a place: our own body, or the interface. `audio.ui`.
    pub fn own(&self, speaker: &mut Speaker, name: &str, loud: f32) {
        let book = speaker.book();
        let Some(file) = book.files.get(name) else { return };
        let (pool, echo) = if file.hud { (Pool::Hud, 0.0) } else { (Pool::Body, 0.08) };
        if let Some((clip, gain, speed)) = speaker.sample(name, file, 0) {
            speaker.start(clip, Play { gain: gain * loud, speed, echo, pool, ..Play::default() });
        }
    }

    // ── Water ────────────────────────────────────────────────────────────────

    pub fn water(&self, speaker: &mut Speaker, what: Splash, at: [f32; 3], loud: f32) {
        let name = match what {
            Splash::In => "in",
            Splash::InBig => "in-big",
            Splash::Out => "out",
            Splash::Swim => "swim",
            Splash::Wade => "wade",
            Splash::Shot => "shot",
            Splash::Plume => "plume",
        };
        let book = speaker.book();
        if let Some((file, level)) = book.water.splashes.get(name) {
            self.world(speaker, file, at, loud * level);
        }
    }

    /// Every frame, whether our head is under water: the world is dull then, but not the interface.
    pub fn under(&mut self, speaker: &mut Speaker, yes: bool) {
        // Its recording may not have been there the first time.
        if yes == self.under && (!yes || speaker.held(Hold::Under).is_some()) {
            return;
        }
        self.under = yes;
        speaker.dive(yes);
        self.hold(speaker, Hold::Under, "water-under", yes.then_some((1.0, None)));
    }

    /// The pumps in the middle of the well, every frame: how hard the water pours in, and how hard it
    /// drains, 0 to 1.
    pub fn pump(&mut self, speaker: &mut Speaker, well: [f32; 3], rises: f32, drains: f32) {
        let loud = rises.max(drains * speaker.book().water.drain).min(1.0);
        self.hold(speaker, Hold::Pump, "water-pump", (loud > 0.0).then_some((loud, Some(well))));
    }

    /// The warning before the water rises. Its word is [`Word::WaterRising`](crate::Word).
    pub fn alarm(&self, speaker: &mut Speaker) {
        self.own(speaker, "water-alarm", 1.0);
    }

    fn hold(&self, speaker: &mut Speaker, kind: Hold, name: &str, how: Option<(f32, Option<[f32; 3]>)>) {
        let book = speaker.book();
        let held = how.zip(book.files.get(name)).and_then(|((loud, place), file)| {
            let clip = speaker.take_of(name, file, 1)?;
            let (far, echo) = carried(file.space);
            // The room gives back as much of it wherever we are. The mixer takes some off for the way.
            let way = place.map_or(1.0, |at| (far.near / speaker.way(at).max(far.near)).sqrt().max(0.3));
            let echo = if place.is_some() { echo / way } else { 0.0 };
            let at = place.map(|at| (at, far));
            Some(Held { clip, gain: file.gain * loud, speed: 1.0, side: 0.0, echo, at })
        });
        speaker.hold(kind, held);
    }

    // ── Doors and lamps ──────────────────────────────────────────────────────

    pub fn house(&self, speaker: &mut Speaker, what: House, at: [f32; 3], loud: f32) {
        let name = match what {
            House::Through => "through",
            House::Stir => "stir",
            House::Out => "out",
            House::Strike => "strike",
        };
        let book = speaker.book();
        let Some(door) = book.doors.get(name) else { return };
        let (far, echo) = carried(door.space);
        let how = Play { gain: loud, echo, at: Some((at, far)), pool: pool(&door.cat), ..Play::default() };
        speaker.named(&format!("room.{name}"), how);
    }

    // ── The Drive-in ─────────────────────────────────────────────────────────

    /// Somebody's case or car there, by its name in `case-at.ts`: `audio.playAt`. `detail` is the tier
    /// of what was in the case, how nearly still the reel is, or which car.
    pub fn lot(&mut self, speaker: &mut Speaker, cue: &str, at: [f32; 3], detail: f32, now: f64) {
        let book = speaker.book();
        let Some(Lot { file: name, battle, by }) = book.corner.lot.get(cue) else { return };
        let Some(file) = book.files.get(name) else { return };
        let way = speaker.way(at);
        let ends = file.space[2];
        if way.is_nan() || way > ends || *battle && !self.near(at, way, now) {
            return;
        }
        let Some((_, which, level)) = nearest(by, detail, |s| s.0) else { return };
        let loud = level * ((ends - way) / LAST).min(1.0);
        self.there(speaker, (name, file, *which), at, loud, Pool::Others);
    }

    /// Whether this battle is among the nearest few.
    fn near(&mut self, at: [f32; 3], way: f32, now: f64) -> bool {
        self.battles.retain(|b| now - b.heard < OVER);
        let same = |b: &Battle| (b.at[0] - at[0]).hypot(b.at[2] - at[2]) < SAME;
        if let Some(known) = self.battles.iter_mut().find(|b| same(b)) {
            (known.way, known.heard) = (way, now);
            return true;
        }
        if self.battles.len() >= BATTLES {
            let far = (0..self.battles.len()).max_by(|a, b| self.battles[*a].way.total_cmp(&self.battles[*b].way));
            match far {
                Some(i) if self.battles[i].way > way => _ = self.battles.swap_remove(i),
                _ => return false,
            }
        }
        self.battles.push(Battle { at, way, heard: now });
        true
    }

    // ── Our death ────────────────────────────────────────────────────────────

    /// We were hit, and everything falls away under it. `much`: 1 when it killed us, 0.3 for a hit on
    /// the training range. It sounds as under water if our head is.
    pub fn death(&mut self, speaker: &mut Speaker, much: f32, now: f64) {
        speaker.stop(Sound::Hum);
        let sound = if self.under { Sound::DeathWet } else { Sound::Death };
        let tag = speaker.play(sound, Play { gain: DEATH * much, pool: Pool::Blow, ..Play::default() });
        self.fallen = tag.map(|tag| (tag, now));
        speaker.drop_all(much);
    }

    /// What whoever got us puts on our screen, with its first picture: one of `PARTING_KINDS`. The red
    /// border is our death alone.
    pub fn parting(&mut self, speaker: &mut Speaker, kind: &str) {
        if let Some(how) = self.shot(speaker, kind, PARTING, Pool::Blow) {
            self.camera.push(how);
        }
    }

    fn shot(&self, speaker: &mut Speaker, kind: &str, loud: f32, pool: Pool) -> Option<Tag> {
        let (book, name) = (speaker.book(), format!("parting-{kind}"));
        let recorded = book.files.get(&name).and_then(|file| Some((speaker.take_of(&name, file, 0)?, file)));
        let Some((clip, file)) = recorded else {
            return speaker.named(&format!("parting.{kind}"), Play { gain: loud, pool, ..Play::default() });
        };
        let speed = 1.0 + speaker.any() * file.vary;
        Some(speaker.start(clip, Play { gain: loud * file.gain, speed, pool, ..Play::default() }))
    }

    /// The camera flies to whoever got us, and is there after so many seconds.
    pub fn zoom(&mut self, speaker: &mut Speaker, seconds: f32) {
        let book = speaker.book();
        let Some(made) = nearest(&book.zooms, seconds, |s| *s) else { return };
        let speed = (made / seconds.max(0.1)).clamp(0.5, 2.0);
        let clip = speaker.made(&format!("zoom.{made}"));
        let how = Play { gain: ZOOM, pool: Pool::Blow, speed, ..Play::default() };
        self.camera.extend(clip.map(|clip| speaker.start(clip, how)));
    }

    /// Our robot bursts in front of it.
    pub fn burst(&mut self, speaker: &mut Speaker) {
        self.camera.extend(speaker.play(Sound::Burst, Play { gain: BURST, pool: Pool::Blow, ..Play::default() }));
    }

    /// We are back, or it was cut short.
    pub fn back(&mut self, speaker: &mut Speaker, now: f64) {
        speaker.drop_all(0.0);
        let old = self.fallen.take_if(|(_, since)| now - *since >= FELT).map(|(tag, _)| tag);
        for tag in self.camera.drain(..).chain(old) {
            speaker.end(tag, 0.0, ENDS);
        }
    }

    // ── What a match ends with, and the pages that show a little of it ────────

    /// The title of the play of the game. Softer if the announcer says it as well.
    pub fn title(&self, speaker: &mut Speaker, said: bool) {
        let book = speaker.book();
        let recorded = book.files.get("potg").and_then(|file| Some((speaker.take_of("potg", file, 1)?, file.gain)));
        let how = |gain: f32| Play { gain, pool: Pool::Hud, ..Play::default() };
        match recorded {
            Some((clip, gain)) => _ = speaker.start(clip, how(gain * if said { 0.4 } else { 0.8 })),
            None => _ = speaker.named("title", how(1.0)),
        }
    }

    /// On a page, a hit as it would sound: for the settings. The pages' clicks may be switched off.
    pub fn taste(&self, speaker: &mut Speaker, sound: Sound, loud: f32) {
        speaker.play(sound, Play { gain: loud / PAGES, pool: Pool::Page, ..Play::default() });
    }

    /// The same for a kill.
    pub fn taste_kill(&self, speaker: &mut Speaker, loud: f32) {
        speaker.named("gib.taste", Play { gain: loud / PAGES, pool: Pool::Page, ..Play::default() });
    }

    /// A parting shot on a page. [`Scene::quiet`] ends it.
    pub fn taste_parting(&mut self, speaker: &mut Speaker, kind: &str) {
        self.quiet(speaker);
        self.camera.extend(self.shot(speaker, kind, 0.5 / PAGES, Pool::Page));
    }

    pub fn quiet(&mut self, speaker: &mut Speaker) {
        for tag in self.camera.drain(..) {
            speaker.end(tag, 0.0, 0.03);
        }
    }
}

#[cfg(test)]
mod tests;
