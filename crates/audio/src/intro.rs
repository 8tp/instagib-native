//! What is heard in an intro: its effects and its music, two recordings that both begin with its first
//! picture. Without them it is silent. `src/game/sfx/intro-sound.ts`.

use crate::speaker::{Play, Speaker, Tag};
use crate::voice::Pool;

/// As loud as the winner's tune.
const LEVEL: f32 = 0.7;
/// Under the announcer, and how quickly it makes room and comes back.
const UNDER: f32 = 0.5;
const DOWN: f32 = 0.01;
const UP: f32 = 0.04;

#[derive(Default)]
pub struct Intro {
    pub(crate) playing: Vec<Tag>,
    /// The announcer speaks until then.
    under: Option<f64>,
}

/// An intro by its id. `bare`: whoever plays it wears no hat, and one of them sounds different then.
fn files(speaker: &mut Speaker, id: &str, bare: bool) -> [Option<u16>; 2] {
    let other = bare.then(|| format!("intro/{id}-bare"));
    let first = other.filter(|name| speaker.is_there(name)).unwrap_or_else(|| format!("intro/{id}"));
    [first, format!("intro/{id}-music")].map(|name| speaker.recording(&name, false))
}

impl Intro {
    /// Reads it, some seconds before it is needed.
    pub fn load(&self, speaker: &mut Speaker, id: &str, bare: bool) {
        files(speaker, id, bare);
    }

    /// With its first picture. `music`: the player wants tunes. `left`: seconds the announcer still
    /// has to say something. `page`: it is shown on a page, and not in a match.
    pub fn begin(
        &mut self,
        speaker: &mut Speaker,
        (id, bare): (&str, bool),
        music: bool,
        page: bool,
        left: f32,
        now: f64,
    ) {
        self.end(speaker, 0.05);
        let pool = if page { Pool::Film } else { Pool::Intro };
        let [effects, tune] = files(speaker, id, bare);
        for clip in effects.into_iter().chain(tune.filter(|_| music)) {
            self.playing.push(speaker.start(clip, Play { gain: LEVEL, pool, ..Play::default() }));
        }
        if left > 0.0 {
            self.duck(speaker, left, now);
        }
    }

    /// The announcer speaks for so long.
    pub fn duck(&mut self, speaker: &mut Speaker, seconds: f32, now: f64) {
        for tag in &self.playing {
            speaker.fade(*tag, UNDER, DOWN);
        }
        self.under = Some(now + f64::from(seconds));
    }

    /// Once a frame.
    pub fn step(&mut self, speaker: &mut Speaker, now: f64) {
        if self.under.take_if(|until| now >= *until).is_some() {
            for tag in &self.playing {
                speaker.fade(*tag, 1.0, UP);
            }
        }
    }

    /// What still rings goes within so many seconds.
    pub fn end(&mut self, speaker: &mut Speaker, seconds: f32) {
        self.under = None;
        for tag in self.playing.drain(..) {
            speaker.end(tag, 0.0, seconds);
        }
    }
}
