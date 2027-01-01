//! What the player chose about what they hear, beside the three volumes. It is kept with the other
//! settings, and is as in the web game at first.

use ig_audio::{Mode, Sound};
use serde::{Deserialize, Serialize};

/// What rings when a shot of ours hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HitSound {
    #[default]
    Tick,
    Bell,
    Knock,
    Off,
}

impl HitSound {
    pub const ALL: [(HitSound, &str); 4] =
        [(HitSound::Tick, "Tick"), (HitSound::Bell, "Bell"), (HitSound::Knock, "Knock"), (HitSound::Off, "Off")];

    /// For a hit, and for one in the head.
    pub(super) fn sounds(self) -> Option<[Sound; 2]> {
        match self {
            HitSound::Tick => Some([Sound::Hit, Sound::HitHead]),
            HitSound::Bell => Some([Sound::Bell, Sound::BellHead]),
            HitSound::Knock => Some([Sound::Knock, Sound::KnockHead]),
            HitSound::Off => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// The clicks of pages.
    pub pages: bool,
    /// Whose voice the announcer has. One there is no more stands for the one that took its place.
    pub voice: String,
    pub hit: HitSound,
    /// How loud a robot of our own making bursts, 0 to 1.
    pub kill: f64,
    /// Where there are songs, how loud, and whether they come as they please.
    pub music: Mode,
    pub music_volume: f64,
    pub shuffle: bool,
    /// A tune when we won or lost.
    pub tunes: bool,
    /// What was played last, so that the next visit begins with something else. Not for a page.
    pub heard: Vec<String>,
}

impl Default for Choice {
    fn default() -> Choice {
        Choice {
            pages: true,
            voice: "arena".into(),
            hit: HitSound::Tick,
            kill: 1.0,
            music: Mode::All,
            music_volume: 0.5,
            shuffle: true,
            tunes: true,
            heard: Vec::new(),
        }
    }
}
