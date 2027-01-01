//! A voice and its lines: recordings that lie in `voice/<id>/`, or the few free ones of the pack.
//! Nothing in here changes the speed or the pitch of a line.

use std::collections::HashMap;

use super::queue::{Line, Mouth, Said};
use super::words::{Pack, Word};
use crate::library::Found;
use crate::speaker::{Play, Speaker, Tag};
use crate::voice::Pool;

#[derive(Default)]
pub(crate) struct Lines {
    /// Without a folder it is the free voice.
    folder: Option<String>,
    takes: HashMap<String, Vec<Vec<f32>>>,
    /// The take of each word that was heard last.
    last: HashMap<Word, usize>,
    /// The line that is being said.
    now: Option<Tag>,
    /// How long the one is that has just begun.
    pub began: Option<f32>,
    /// On a page it is as it is; in a match it has an echo of the arena.
    pub page: bool,
}

/// The lines, and the speaker that says them.
pub(crate) struct Out<'a> {
    pub lines: &'a mut Lines,
    pub speaker: &'a mut Speaker,
    pub awake: bool,
}

impl Lines {
    /// What is said from now on is of this voice. What is being said stays.
    pub fn choose(&mut self, speaker: &mut Speaker, pack: Option<&Pack>) {
        let folder = pack.map(|p| format!("voice/{}", p.id)).filter(|f| speaker.folder(f).is_some());
        if folder == self.folder {
            return;
        }
        speaker.forget_recordings(|name| name.starts_with("voice/"));
        self.takes = pack.filter(|_| folder.is_some()).map(|p| p.lines.clone()).unwrap_or_default();
        self.folder = folder;
        self.last.clear();
    }

    /// Reads all of it, `core` first: the first kill can come seconds into a match.
    pub fn prepare(&self, speaker: &mut Speaker, core: &[String]) {
        let Some(folder) = &self.folder else { return };
        let all = || core.iter().map(String::as_str).chain(Word::ALL.iter().map(|w| w.name()));
        let many = |word: &str| self.takes.get(word).map_or(0, Vec::len);
        for n in 1..=self.takes.values().map(Vec::len).max().unwrap_or(0) {
            for word in all().filter(|w| many(w) >= n) {
                speaker.look(&format!("{folder}/{word}_{n}"), false);
            }
        }
        speaker.tend();
    }
}

impl Out<'_> {
    fn begin(&mut self, clip: u16, volume: f32) {
        let pool = if self.lines.page { Pool::Told } else { Pool::Voice };
        self.lines.now = Some(self.speaker.start(clip, Play { gain: volume, pool, ..Play::default() }));
    }
}

impl Mouth for Out<'_> {
    fn ready(&self) -> bool {
        self.awake
    }

    fn start(&mut self, word: Word, volume: f32) -> Said {
        let Some(folder) = self.lines.folder.clone() else {
            let Some(clip) = self.speaker.made(&format!("say.{}", word.name())) else { return Said::Never };
            let long = self.speaker.seconds(clip);
            self.begin(clip, volume);
            self.lines.began = Some(long);
            return Said::Now(Line { long: long.into(), edges: Vec::new() });
        };
        let many = self.lines.takes.get(word.name()).map_or(0, Vec::len);
        if many == 0 {
            return Said::Never;
        }
        let mut first = self.speaker.roll() as usize % many;
        if self.lines.last.get(&word) == Some(&first) {
            first = (first + 1) % many;
        }
        // That one, or any that is here.
        let mut coming = false;
        for n in (0..many).map(|i| (first + i) % many) {
            match self.speaker.look(&format!("{folder}/{}_{}", word.name(), n + 1), false) {
                Found::Here(clip) => {
                    self.lines.last.insert(word, n);
                    self.begin(clip, volume);
                    let [long, edges @ ..] = self.lines.takes[word.name()][n].as_slice() else { return Said::Never };
                    self.lines.began = Some(*long);
                    let edges = edges.iter().map(|e| f64::from(*e)).collect();
                    return Said::Now(Line { long: f64::from(*long), edges });
                }
                Found::Coming => coming = true,
                Found::Missing => {}
            }
        }
        if coming { Said::Wait } else { Said::Never }
    }

    fn length(&self, word: Word) -> f64 {
        let takes = self.lines.takes.get(word.name()).into_iter().flatten();
        takes.filter_map(|t| t.first()).fold(0.0, |long, s| f64::from(*s).max(long))
    }

    fn fade(&mut self, after: f64, seconds: f64) {
        if let Some(tag) = self.lines.now {
            self.speaker.end(tag, after as f32, seconds as f32);
        }
    }
}
