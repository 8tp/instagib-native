//! The announcer: one voice, one line at a time. [`queue`](self::queue) decides, [`voice`](self::voice)
//! speaks.

mod queue;
#[cfg(test)]
mod tests;
mod voice;
mod words;

use std::sync::Arc;

pub use queue::{Banner, Say, Shown};
use queue::{Mouth, Queue};
use voice::{Lines, Out};
pub(crate) use words::Script;
pub use words::Word;

use crate::book::Book;
use crate::clock::Clock;
use crate::speaker::Speaker;

/// What a voice says for somebody who wants to hear it: short, long, then how it wins and loses.
const TASTE: [Word; 6] = [Word::DoubleKill, Word::Godlike, Word::Victory, Word::Headshot, Word::Overload, Word::Defeat];

pub struct Announcer {
    book: Arc<Book>,
    queue: Queue,
    lines: Lines,
    /// The player's own, and the one that speaks at the moment.
    chosen: String,
    speaks: String,
    /// It is read once it can be heard.
    on: bool,
    read: bool,
    tasted: usize,
    #[doc(hidden)]
    pub clock: Clock,
}

impl Announcer {
    pub fn new(speaker: &mut Speaker) -> Announcer {
        let book = speaker.book();
        let queue = Queue::new(&book.announcer);
        let first = book.announcer.first.clone();
        let mut announcer = Announcer {
            book,
            queue,
            lines: Lines::default(),
            chosen: first.clone(),
            speaks: String::new(),
            on: true,
            read: false,
            tasted: 0,
            clock: Clock::default(),
        };
        announcer.turn(speaker, &first);
        announcer
    }

    /// The voices there are, by what they are written down as and what they are called. None without
    /// the recordings: then there is only the free one, and nothing to choose.
    pub fn voices(&self, speaker: &Speaker) -> Vec<(String, String)> {
        let here = |id: &str| speaker.folder(&format!("voice/{id}")).is_some();
        let packs = self.book.announcer.packs.iter().filter(|p| here(&p.id));
        packs.map(|p| (p.id.clone(), p.name.clone())).collect()
    }

    fn turn(&mut self, speaker: &mut Speaker, id: &str) {
        if self.speaks != id {
            self.speaks = id.into();
            self.lines.choose(speaker, self.book.announcer.pack(id));
            self.read = false;
        }
        if self.on && !self.read {
            self.read = true;
            self.lines.prepare(speaker, &self.book.announcer.core);
        }
    }

    /// The player's voice. What is being said is finished by the old one.
    pub fn choose(&mut self, speaker: &mut Speaker, id: &str) {
        if self.chosen != id {
            self.chosen = id.into();
            self.turn(speaker, id);
        }
    }

    /// Only while it can be heard: otherwise nothing waits, and nothing is read.
    pub fn enable(&mut self, speaker: &mut Speaker, on: bool) {
        if on == self.on {
            return;
        }
        self.on = on;
        let now = self.clock.now();
        self.queue.enable(on, &mut Out { lines: &mut self.lines, speaker, awake: true }, now);
        let speaks = self.speaks.clone();
        self.turn(speaker, &speaks);
    }

    /// On a page it is heard as it is; in a match it has an echo of the arena.
    pub fn page(&mut self, page: bool) {
        self.lines.page = page;
    }

    /// Asks for a line. It decides itself when, and whether at all. False: it is switched off.
    pub fn say(&mut self, speaker: &mut Speaker, word: Word, how: Say) -> bool {
        let chosen = self.chosen.clone();
        self.turn(speaker, &chosen);
        self.queue.say(word, how, self.clock.now())
    }

    /// For the page where one is chosen: what this voice sounds like. Each time the next line.
    pub fn taste(&mut self, speaker: &mut Speaker, id: &str) {
        self.hush(speaker);
        self.turn(speaker, id);
        let word = TASTE[self.tasted % TASTE.len()];
        self.tasted += 1;
        self.queue.say(word, Say { patient: true, ..Say::default() }, self.clock.now());
    }

    /// Stops talking, softly, and forgets what was waiting.
    pub fn hush(&mut self, speaker: &mut Speaker) {
        let now = self.clock.now();
        self.queue.hush(&mut Out { lines: &mut self.lines, speaker, awake: true }, now);
    }

    /// Once a frame, when everything that happened in it has been asked for. Gives the length of a
    /// line that has just begun: the music and an intro step back for it, as the match already does.
    pub fn step(&mut self, speaker: &mut Speaker) -> Option<f32> {
        let now = self.clock.now();
        let awake = speaker.awake(now);
        self.lines.began = None;
        self.queue.step(&mut Out { lines: &mut self.lines, speaker, awake }, now);
        if let Some(seconds) = self.lines.began {
            speaker.duck(seconds);
        }
        self.lines.began
    }

    /// The next banner that is to come up now, until there is none.
    pub fn banner(&mut self) -> Option<Shown> {
        (!self.queue.shown.is_empty()).then(|| self.queue.shown.remove(0))
    }

    /// Seconds left of what is being said.
    pub fn left(&self) -> f32 {
        self.queue.left(self.clock.now()) as f32
    }

    /// How long its longest take is. 0: this voice hasn't got it, or nobody knows.
    pub fn length(&mut self, speaker: &mut Speaker, word: Word) -> f32 {
        Out { lines: &mut self.lines, speaker, awake: true }.length(word) as f32
    }
}
