//! Our music: `src/music/songs.ts`, as the exporter wrote it down.

use serde::Deserialize;

/// Every file starts on the first beat of a bar and keeps its tempo to the end. Two takes of the same
/// piece share `piece`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Song {
    pub id: String,
    pub name: String,
    #[serde(rename = "for")]
    pub place: String,
    pub piece: String,
    pub bpm: f64,
}

impl Song {
    /// The menu's own. There all of them come round, in a match only the others.
    pub(crate) fn menu(&self) -> bool {
        self.place == "menu"
    }
}

/// A few seconds when a match is over.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Tune {
    pub id: String,
    #[serde(rename = "for")]
    pub place: String,
    /// From here to the end it is a short one by itself.
    #[serde(default)]
    pub turn: Option<f32>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub(crate) struct Songs {
    pub songs: Vec<Song>,
    pub tunes: Vec<Tune>,
}
