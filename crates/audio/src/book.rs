//! The web game's own tables of what sounds when and how loud. `tools/export/sounds.page.ts` asks it
//! for them, and they come with the sounds.

use std::collections::HashMap;

use ig_pack::{Part, RoomShape, SoundClip};
use serde::Deserialize;

use crate::announcer::Script;
use crate::corner::Carries;
use crate::ground::Place;
use crate::music::Songs;
use crate::skull::Skull;

/// The head of `sounds.pack` and `recorded.pack`.
#[derive(Clone, Debug, Deserialize)]
pub struct Head {
    pub rooms: HashMap<String, RoomShape>,
    pub clips: Vec<SoundClip>,
    /// The tables below, as JSON. Packs without them have no more than their clips.
    #[serde(default)]
    pub book: Option<Part>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Book {
    /// The maps, and under no name what a map without sounds of its own has.
    pub(crate) maps: HashMap<String, Place>,
    /// How a head hears what is somewhere.
    pub(crate) skull: Skull,
    /// The ways of the camera to whoever got us there are sounds for, in seconds.
    pub(crate) zooms: Vec<f32>,
    /// Sounds of pages by their names in `ui-sounds.ts`, and other names for them.
    pub(crate) pages: HashMap<String, PageCue>,
    pub(crate) aliases: HashMap<String, Vec<(f32, String, f32)>>,
    /// Recordings by their names in `samples.ts`.
    pub(crate) files: HashMap<String, File>,
    pub(crate) water: Water,
    /// Doors that lead somewhere else, and lamps.
    pub(crate) doors: HashMap<String, Door>,
    pub(crate) corner: Corner,
    pub(crate) music: Songs,
    pub(crate) announcer: Script,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Water {
    /// How loud the drain is beside the pumps.
    pub drain: f32,
    /// By what happens: which recording, and how loud.
    pub splashes: HashMap<String, (String, f32)>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Door {
    pub cat: String,
    /// Near, falls, ends, echo.
    pub space: [f32; 4],
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct PageCue {
    /// Seconds before the same may be heard again.
    pub gap: f64,
    /// From which detail on which clip of ours stands for it.
    pub made: Vec<(f32, String)>,
    /// Its recording, and for each detail: half tones up, how loud, and which take (0: any).
    pub file: Option<String>,
    pub steps: Option<Vec<(f32, f32, f32, u8)>>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct File {
    /// How many takes there are.
    pub n: u8,
    pub gain: f32,
    /// How much faster or slower it is at most, each time.
    #[serde(default)]
    pub vary: f32,
    /// Part of the interface, and not of our own body.
    #[serde(default)]
    pub hud: bool,
    /// What is read together.
    pub set: String,
    /// Who may drown it out.
    #[serde(default)]
    pub cat: String,
    /// How it carries: near, falls, ends, echo.
    #[serde(default)]
    pub space: [f32; 4],
    #[serde(default, rename = "loop")]
    pub round: bool,
    /// Its folder.
    pub from: String,
    /// The web game has a sound of its own for when the recording is not there.
    #[cfg(test)]
    #[serde(default)]
    pub made: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Corner {
    pub files: HashMap<String, File>,
    pub games: HashMap<String, Machine>,
    pub battle: HashMap<String, Vec<(f32, Moment)>>,
    pub lot: HashMap<String, Lot>,
    pub hall: Carries,
    /// Its music by the names of the files, and after how many seconds each goes round.
    pub tunes: HashMap<String, f32>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Machine {
    /// What it needs, the most urgent first.
    pub sets: Vec<String>,
    /// By the name of a moment: the moods it holds for as bits of a byte, and from which detail on
    /// it is what.
    pub says: HashMap<String, Vec<(u8, Vec<(f32, Moment)>)>>,
}

/// What a moment at a machine is made of.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Moment {
    pub hits: Vec<Hit>,
    pub reels: Option<String>,
    /// Its music from now on, or "none": the hall's again.
    pub film: Option<String>,
    /// The music steps back to this share, for so many seconds.
    pub room: Option<(f32, f32)>,
    /// It stops, like a hand on the record.
    pub hush: bool,
    pub pot: bool,
    pub paid: bool,
    /// Bits of the mood that are set by it, and that are cleared.
    pub now: u8,
    pub not: u8,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Hit {
    pub file: String,
    pub after: f32,
    /// Half tones up.
    pub st: f32,
    pub db: f32,
    pub pan: f32,
    pub take: u8,
}

/// Somebody else's case or car, heard from where we stand.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Lot {
    pub file: String,
    pub battle: bool,
    /// By detail: which take (0: any), and how loud.
    pub by: Vec<(f32, u8, f32)>,
}

/// The entry that holds for `detail`: the last that begins at or before it.
pub(crate) fn rung<T>(steps: &[T], detail: f32, from: impl Fn(&T) -> f32) -> Option<&T> {
    steps.iter().rev().find(|s| from(s) <= detail + 1e-3).or(steps.first())
}

/// The entry nearest to `detail`.
pub(crate) fn nearest<T>(steps: &[T], detail: f32, from: impl Fn(&T) -> f32) -> Option<&T> {
    steps.iter().min_by(|a, b| (from(a) - detail).abs().total_cmp(&(from(b) - detail).abs()))
}

/// The two entries around `detail`, and how far it is from the first to the second.
pub(crate) fn between<T>(steps: &[T], detail: f32, from: impl Fn(&T) -> f32) -> Option<(&T, &T, f32)> {
    let high = steps.iter().position(|s| from(s) >= detail).unwrap_or(steps.len().checked_sub(1)?);
    let low = if from(&steps[high]) <= detail { high } else { high.saturating_sub(1) };
    let (a, b) = (&steps[low], &steps[high]);
    let way = from(b) - from(a);
    Some((a, b, if way > 0.0 { ((detail - from(a)) / way).clamp(0.0, 1.0) } else { 0.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_detail_finds_its_entry() {
        let steps = [(0.0f32, 'a'), (1.0, 'b'), (4.0, 'c')];
        let at = |d| rung(&steps, d, |s| s.0).unwrap().1;
        assert_eq!([-3.0, 0.0, 0.9, 1.0, 3.9, 4.0, 90.0].map(at), ['a', 'a', 'a', 'b', 'b', 'c', 'c']);
        let near = |d| nearest(&steps, d, |s| s.0).unwrap().1;
        assert_eq!([-3.0, 0.4, 0.6, 2.4, 2.6].map(near), ['a', 'a', 'b', 'b', 'c']);
        let mid = |d| between(&steps, d, |s| s.0).map(|(a, b, k)| (a.1, b.1, k)).unwrap();
        assert_eq!(mid(-1.0), ('a', 'a', 0.0));
        assert_eq!(mid(0.5), ('a', 'b', 0.5));
        assert_eq!(mid(4.0), ('c', 'c', 0.0));
        assert_eq!(mid(9.0), ('c', 'c', 0.0));
        assert!(between::<(f32, char)>(&[], 1.0, |s| s.0).is_none());
    }
}
