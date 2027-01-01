//! The sounds of pages by their names in the web game: `UiSoundBank` of `src/game/audio.ts`.

use std::collections::{HashMap, HashSet};

use crate::book::{PageCue, between, nearest};
use crate::clock::Clock;
use crate::corner::Corner;
use crate::speaker::{Play, Speaker, higher};
use crate::standing::{Held, Hold};
use crate::voice::Pool;

/// How fast a held sound runs with nothing done yet, and with all of it.
const FROM: f32 = 0.8;
const TO: f32 = 1.5;
/// Whoever holds a sound may be gone. Nothing is held for longer, in seconds.
const LONGEST: f64 = 12.0;

#[derive(Default)]
pub struct Pages {
    /// The games hall is a page, too, with sounds of its own.
    pub corner: Corner,
    #[doc(hidden)]
    pub clock: Clock,
    /// When each was last heard, for those that may not come too often.
    last: HashMap<String, f64>,
    held: Option<(String, f64)>,
    /// The pages' own clicks are switched off. A call is heard all the same.
    quiet: bool,
    /// In a match a recording is heard in the match, and not as on a page.
    playing: bool,
    unknown: HashSet<String>,
}


/// `xpFill` is `xp-fill` among the files.
fn with_dashes(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

impl Pages {
    /// What every page needs, read before the first click.
    pub fn prepare(&self, speaker: &mut Speaker, sets: &[&str]) {
        speaker.fetch(sets);
    }

    pub fn quiet(&mut self, yes: bool) {
        self.quiet = yes;
    }

    /// Whether we are in a match.
    pub fn in_match(&mut self, yes: bool) {
        self.playing = yes;
    }

    /// Whether there is a sound of that name, for some are a word of the announcer's instead.
    pub fn knows(&self, speaker: &Speaker, name: &str) -> bool {
        let (book, plain) = (speaker.book(), name.trim_end_matches(['+', '-', '!']));
        let at = |name: &str| [&book.files, &book.corner.files].iter().any(|f| f.contains_key(name));
        book.pages.contains_key(plain) || book.aliases.contains_key(plain) || at(plain)
    }

    /// A sound by its name. Besides the names of `ui-sounds.ts` and `samples.ts`:
    ///
    /// - `name+` holds one that goes round, `detail` being how far whatever it stands for has come,
    ///   0 to 1; `name-` lets go of it;
    /// - `name!` is a call, heard also with the pages' sounds switched off;
    /// - `sit/popcorn` and the like: we sit at that machine, and its moments by their own names are
    ///   heard from now on; `sit/`: no longer;
    /// - `battle/land`, `battle/count`, `battle/sweep`, `battle/equal`: the case battle's; `battle/`
    ///   gets them ready, for they are not read before.
    ///
    /// For a file of `samples.ts` the detail is how loud, 0 being in full, as `audio.ui` has it.
    pub fn play(&mut self, speaker: &mut Speaker, name: &str, detail: f32) {
        self.play_at(speaker, name, detail, self.now());
    }

    pub fn now(&self) -> f64 {
        self.clock.now()
    }

    pub(crate) fn play_at(&mut self, speaker: &mut Speaker, name: &str, detail: f32, now: f64) {
        speaker.tend();
        self.over(speaker, now);
        let detail = if detail.is_finite() { detail } else { 0.0 };
        if let Some(name) = name.strip_suffix('+') {
            return self.hold(speaker, name, detail, now);
        }
        if let Some(name) = name.strip_suffix('-') {
            if self.held.as_ref().is_some_and(|(held, _)| *held == with_dashes(name)) {
                self.held = None;
                speaker.hold(Hold::Bar, None);
            }
            return;
        }
        if let Some(game) = name.strip_prefix("sit/") {
            return self.corner.sit(speaker, (!game.is_empty()).then_some(game), now);
        }
        if let Some(cue) = name.strip_prefix("battle/") {
            return self.corner.battle(speaker, cue, detail, now);
        }
        let (name, call) = name.strip_suffix('!').map_or((name, false), |name| (name, true));
        let book = speaker.book();
        if let Some(cue) = book.pages.get(name) {
            if !self.quiet || call {
                self.cue(speaker, name, cue, detail, now);
            }
        } else if let Some((to, d)) = book.aliases.get(name).and_then(|steps| {
            let (a, b, k) = between(steps, detail, |s| s.0)?;
            Some((&a.1, a.2 + (b.2 - a.2) * k))
        }) {
            self.play_at(speaker, to, d, now);
        } else if book.files.contains_key(name) {
            if !self.quiet || call || self.playing {
                file(speaker, name, if detail > 0.0 { detail } else { 1.0 }, self.playing);
            }
        } else if !self.corner.play(speaker, name, detail, now)
            && self.unknown.insert(name.into())
            && cfg!(debug_assertions)
        {
            eprintln!("No sound is called {name}");
        }
    }

    fn cue(&mut self, speaker: &mut Speaker, name: &str, cue: &PageCue, detail: f32, now: f64) {
        if cue.gap > 0.0 {
            if self.last.get(name).is_some_and(|last| now - last < cue.gap) {
                return;
            }
            self.last.insert(name.into(), now);
        }
        let book = speaker.book();
        let recorded = || {
            let (name, steps) = (cue.file.as_ref()?, cue.steps.as_ref()?);
            let (a, b, k) = between(steps, detail, |s| s.0)?;
            let which = nearest(steps, detail, |s| s.0)?.3;
            Some((name, book.files.get(name)?, a.1 + (b.1 - a.1) * k, a.2 + (b.2 - a.2) * k, which))
        };
        if let Some((file, how, up, loud, which)) = recorded()
            && let Some(clip) = speaker.take_of(file, how, which)
        {
            let speed = higher(up) * (1.0 + speaker.any() * how.vary);
            speaker.start(clip, Play { gain: how.gain * loud, speed, pool: Pool::Page, ..Play::default() });
            // The recorded one is the same for a win and a loss; the chord over it is not.
            if name == "stamp" && detail != 0.0 {
                self.made(speaker, if detail > 0.0 { "ui.stamp.won" } else { "ui.stamp.lost" });
            }
            return;
        }
        if let Some((_, clip)) = nearest(&cue.made, detail, |s| s.0) {
            self.made(speaker, clip);
        }
    }

    fn made(&self, speaker: &mut Speaker, clip: &str) {
        if let Some(clip) = speaker.made(clip) {
            speaker.start(clip, Play { pool: Pool::Page, ..Play::default() });
        }
    }

    fn hold(&mut self, speaker: &mut Speaker, name: &str, done: f32, now: f64) {
        let name = with_dashes(name);
        let book = speaker.book();
        let Some(how) = book.files.get(&name).filter(|f| f.round) else {
            return;
        };
        if self.quiet {
            return;
        }
        let since = match &self.held {
            Some((held, since)) if *held == name => *since,
            _ => now,
        };
        // Without the recording a soft noise rises instead.
        let clip = match speaker.take_of(&name, how, 1) {
            Some(clip) => Some((clip, how.gain)),
            None => speaker.made("ui.loop").map(|clip| (clip, 1.0)),
        };
        self.held = Some((name, since));
        if let Some((clip, gain)) = clip
            && !self.over(speaker, now)
        {
            // What is heard already goes on as it began, though the recording may have come since.
            let (clip, gain) = speaker.held(Hold::Bar).map_or((clip, gain), |h| (h.clip, h.gain));
            let speed = FROM * (TO / FROM).powf(done.clamp(0.0, 1.0));
            speaker.hold(Hold::Bar, Some(Held { clip, gain, speed, side: 0.0, echo: 0.0, at: None }));
        }
    }

    /// Whether it has been held for too long. Then it ends, whatever is still said of it.
    fn over(&mut self, speaker: &mut Speaker, now: f64) -> bool {
        let over = self.held.as_ref().is_some_and(|(_, since)| now - since > LONGEST);
        if over {
            speaker.hold(Hold::Bar, None);
        }
        over
    }

    /// Once a frame, whatever page is shown.
    pub fn step(&mut self, speaker: &mut Speaker) {
        speaker.tend();
        let now = self.now();
        self.over(speaker, now);
        self.corner.step(speaker, now);
    }
}

/// A recording by its name in `samples.ts`, or what stands in for it.
fn file(speaker: &mut Speaker, name: &str, loud: f32, playing: bool) {
    let book = speaker.book();
    let Some(how) = book.files.get(name) else { return };
    let Some((clip, gain, speed)) = speaker.sample(name, how, 0) else { return };
    let (pool, echo) = match (playing, how.hud) {
        (false, _) => (Pool::Page, 0.0),
        (true, true) => (Pool::Hud, 0.0),
        (true, false) => (Pool::Body, 0.08),
    };
    speaker.start(clip, Play { gain: gain * loud, speed, pool, echo, ..Play::default() });
}

#[cfg(test)]
mod tests;
