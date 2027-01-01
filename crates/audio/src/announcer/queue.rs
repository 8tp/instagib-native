//! What is said, and when: `src/game/announcer/announcer.ts`. It touches no sound itself: a [`Mouth`]
//! says the lines. The rules, in the order they matter:
//!
//! 1. Lines never overlap and are never cut hard. One that has started is finished, or fades where a
//!    word ends.
//! 2. What is asked for in the same moment (one rail, two kills, three medals) is compared before
//!    anything is said.
//! 3. While they wait, a higher multi-kill takes the place of a lower one.
//! 4. Old news is dropped. Match point, victory and defeat always get through.
//! 5. A banner comes with its voice. If the voice has to wait too long, or cannot speak, without.

use super::words::{Group, Rule, Script, Word};

/// An early ending: this long, from where a word ends.
pub(crate) const FADE: f64 = 0.06;
/// Silence between two lines.
pub(crate) const GAP: f64 = 0.05;
/// A line this young can still be swapped for a better one: nothing was heard yet.
const SWAP: f64 = 0.05;
const SWAPS: f64 = 0.02;
/// The longest a banner waits for its voice.
pub(crate) const WAITS: f64 = 0.35;
/// A lower multi-kill with less than this left is allowed to finish.
const FINISH: f64 = 0.45;
const PATIENT: f64 = 10.0;

/// A line that is being said: how long it is, and where in it a word ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Line {
    pub long: f64,
    pub edges: Vec<f64>,
}

pub(crate) enum Said {
    Now(Line),
    /// Its file is still on the way.
    Wait,
    /// There is no such line.
    Never,
}

pub(crate) trait Mouth {
    /// Not while no device is open: nothing may be started then.
    fn ready(&self) -> bool;
    fn start(&mut self, word: Word, volume: f32) -> Said;
    /// How long its longest take is, or 0 while nobody knows.
    fn length(&self, word: Word) -> f64;
    /// The line that is being said goes silent within `seconds`, after so many.
    fn fade(&mut self, after: f64, seconds: f64);
}

/// Whether something is shown with a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Banner {
    #[default]
    None,
    /// With the voice, or without it if that has to wait.
    Yes,
    /// Only with the voice: a second medal of the same kill.
    Voiced,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Say {
    pub volume: f32,
    pub banner: Banner,
    /// Worth waiting for, as when somebody asks to hear a voice that has to be read first.
    pub patient: bool,
    /// It has to be over in so many seconds. It follows what is being said if there is time for both,
    /// else that is faded at once; without time for itself it is dropped.
    pub within: Option<f32>,
}

impl Default for Say {
    fn default() -> Say {
        Say { volume: 1.0, banner: Banner::None, patient: false, within: None }
    }
}

/// A banner that is to come up now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub word: Word,
    pub voiced: bool,
}

struct Waiting {
    word: Word,
    at: f64,
    nth: u32,
    volume: f32,
    banner: Banner,
    limit: f64,
    by: Option<f64>,
}

struct Speaking {
    word: Word,
    from: f64,
    until: f64,
    edges: Vec<f64>,
    fading: bool,
}

pub(crate) struct Queue {
    rules: Vec<Rule>,
    waiting: Vec<Waiting>,
    speaking: Option<Speaking>,
    count: u32,
    on: bool,
    pub shown: Vec<Shown>,
}

impl Queue {
    pub fn new(script: &Script) -> Queue {
        let rules = Word::ALL.iter().map(|w| script.rule(*w)).collect();
        Queue { rules, waiting: Vec::new(), speaking: None, count: 0, on: true, shown: Vec::new() }
    }

    pub fn rule(&self, word: Word) -> Rule {
        self.rules[word as usize]
    }

    /// Seconds left of what is being said.
    pub fn left(&self, now: f64) -> f64 {
        self.speaking.as_ref().map_or(0.0, |s| (s.until - now).max(0.0))
    }

    /// Asks for a line; [`Queue::step`] decides. False: nothing will be said.
    pub fn say(&mut self, word: Word, how: Say, now: f64) -> bool {
        if !self.on {
            if how.banner == Banner::Yes {
                self.shown.push(Shown { word, voiced: false });
            }
            return false;
        }
        let rule = self.rule(word);
        // What this makes pointless is never said, nor shows its banner.
        let rules = &self.rules;
        self.waiting.retain(|w| !replaces(word, rule, w.word, rules[w.word as usize]));
        self.count += 1;
        let limit = if how.patient { PATIENT } else { rule.late.unwrap_or_default() };
        let by = how.within.map(|s| now + f64::from(s));
        let Say { volume, banner, .. } = how;
        self.waiting.push(Waiting { word, at: now, nth: self.count, volume, banner, limit, by });
        true
    }

    pub fn enable(&mut self, on: bool, mouth: &mut impl Mouth, now: f64) {
        self.on = on;
        if !on {
            self.hush(mouth, now);
        }
    }

    /// Stops talking, softly, and forgets what was waiting.
    pub fn hush(&mut self, mouth: &mut impl Mouth, now: f64) {
        if let Some(line) = self.speaking.as_mut().filter(|s| now < s.until) {
            mouth.fade(0.0, FADE);
            (line.until, line.fading) = (now + FADE, true);
        }
        for w in std::mem::take(&mut self.waiting) {
            self.show(w.word, w.banner, false);
        }
    }

    fn show(&mut self, word: Word, banner: Banner, voiced: bool) {
        if banner == Banner::Yes || banner == Banner::Voiced && voiced {
            self.shown.push(Shown { word, voiced });
        }
    }

    /// Once a frame, when all that happened in it has been asked for.
    pub fn step(&mut self, mouth: &mut impl Mouth, now: f64) {
        if self.speaking.as_ref().is_some_and(|s| now >= s.until + GAP - 1e-4) {
            // If the device was gone in the middle of it, its rest would come out now: that was it.
            mouth.fade(0.0, 0.0);
            self.speaking = None;
        }
        self.drop_stale(mouth, now);
        if mouth.ready() {
            if self.speaking.is_none() {
                self.next(mouth, now);
            } else if let Some(next) = self.best(0) {
                self.interrupt(next, mouth, now);
            }
        }
        for w in &mut self.waiting {
            if w.banner == Banner::Yes && now >= w.at + WAITS {
                w.banner = Banner::None;
                self.shown.push(Shown { word: w.word, voiced: false });
            }
        }
    }

    /// The first of those waiting that can be said. What is still being read lets the others go first.
    fn next(&mut self, mouth: &mut impl Mouth, now: f64) {
        let mut skip = 0;
        while let Some(i) = self.best(skip) {
            let (word, volume) = (self.waiting[i].word, self.waiting[i].volume);
            match mouth.start(word, volume) {
                Said::Wait => skip += 1,
                Said::Never => {
                    let w = self.waiting.remove(i);
                    self.show(word, w.banner, false);
                }
                Said::Now(Line { long, edges }) => {
                    let w = self.waiting.remove(i);
                    self.speaking = Some(Speaking { word, from: now, until: now + long, edges, fading: false });
                    return self.show(word, w.banner, true);
                }
            }
        }
    }

    /// Of those waiting the one that matters most, but for so many.
    fn best(&self, skip: usize) -> Option<usize> {
        let mut order: Vec<usize> = (0..self.waiting.len()).collect();
        order.sort_by_key(|i| {
            let w = &self.waiting[*i];
            (std::cmp::Reverse(self.rule(w.word).rank), w.nth)
        });
        order.get(skip).copied()
    }

    /// Whether what is being said makes room for the next, and where.
    fn interrupt(&mut self, next: usize, mouth: &mut impl Mouth, now: f64) {
        let next = &self.waiting[next];
        let b = self.rules[next.word as usize];
        let Some(line) = self.speaking.as_mut().filter(|s| !s.fading) else { return };
        if let Some(by) = next.by {
            if line.until + GAP + mouth.length(next.word) > by {
                mouth.fade(0.0, FADE);
                // The fade is the pause.
                (line.until, line.fading) = (now + FADE - GAP, true);
            }
            return;
        }
        let a = self.rules[line.word as usize];
        if b.rank <= a.rank {
            return;
        }
        if now - line.from < SWAP {
            mouth.fade(0.0, SWAPS);
            // Nothing was heard, so there is no pause either.
            (line.until, line.fading) = (now + SWAPS - GAP, true);
            return;
        }
        let late = line.until + GAP - next.at > next.limit;
        let ladder = a.group == Group::Multi && b.group == Group::Multi;
        if !late && !((b.must || ladder) && line.until - now > FINISH) {
            return;
        }
        // The next end of a word that saves anything. Without one it may finish.
        let edge = line.edges.iter().map(|e| line.from + e).find(|t| *t >= now && t + FADE < line.until - 0.1);
        if let Some(edge) = edge {
            mouth.fade(edge - now, FADE);
            (line.until, line.fading) = (edge + FADE, true);
        }
    }

    fn drop_stale(&mut self, mouth: &impl Mouth, now: f64) {
        // The earliest that a waiting line could be heard. One that may still cut in is only judged by
        // the time that has really passed.
        let line = self.speaking.as_ref();
        let free = line.map_or(now, |s| s.until + GAP);
        let fading = line.is_some_and(|s| s.fading);
        let over = line.filter(|s| !s.fading).map(|s| self.rules[s.word as usize].rank);
        let mut gone = Vec::new();
        let rules = &self.rules;
        self.waiting.retain(|w| {
            let stays = match w.by {
                Some(by) => {
                    let first = if line.is_none() || fading { free } else { free.min(now + FADE) };
                    first + mouth.length(w.word) <= by + 1e-6
                }
                None => {
                    let rule = rules[w.word as usize];
                    let start = if rule.must || over.is_some_and(|r| rule.rank > r) { now } else { free };
                    start - w.at <= w.limit + 1e-6
                }
            };
            if !stays {
                gone.push((w.word, w.banner));
            }
            stays
        });
        for (word, banner) in gone {
            self.show(word, banner, false);
        }
    }
}

/// Whether asking for `word` makes the waiting `old` pointless.
fn replaces(word: Word, rule: Rule, old: Word, its: Rule) -> bool {
    word == old
        || match rule.group {
            // The match is over.
            Group::Result => true,
            // Where the hill is now.
            Group::Objective => its.group == Group::Objective,
            Group::Multi | Group::Streak | Group::Flair => its.group == rule.group && its.rank <= rule.rank,
            _ => false,
        }
}
