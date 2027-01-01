//! What is worn, by number. The names and numbers come from `assets/looks`, which the exporter
//! writes. The small list of everything is part of the program; the things themselves are read when
//! somebody wears one.

use std::collections::HashMap;
use std::sync::OnceLock;

use ig_pack::{Pack, Part, Rgb};
use serde::Deserialize;

use crate::frame::Lamps;
use crate::program::Effect;

/// Reads a file of the game's own by its name.
pub type Reader = fn(&str) -> Result<Vec<u8>, String>;

/// A gun and what its owner did to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GunLook {
    /// As [`Catalog::finish`] says; 0 is the one everybody has.
    pub finish: u16,
    /// Coils with the stains of an earned look, 0 to 4.
    pub marks: u8,
    /// The colour of the light that runs along it while its owner is on a streak.
    pub sheen: Option<Rgb>,
    /// A wider and brighter one.
    pub pro: bool,
    pub festive: bool,
    /// What its counter shows, if it has one.
    pub kills: Option<u32>,
    /// Kills in a row, now.
    pub streak: u16,
}

/// The colours of a shot, and how it is cut: 0 as everybody's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rail {
    pub core: Rgb,
    pub glow: Rgb,
    pub cut: u8,
}

#[derive(Debug, Deserialize)]
pub(crate) struct FinishHead {
    id: String,
    pub model: Option<String>,
    pub pattern: f32,
    pub colors: Vec<Rgb>,
    pub surfaces: Vec<[f32; 2]>,
    pub edge: Rgb,
    pub accent: Rgb,
    pub accent_hot: Rgb,
    pub pattern_a: Rgb,
    pub pattern_b: Rgb,
    pub stains: [Rgb; 2],
    pub stain_keep: f32,
    pub coil_white: f32,
    pub paints: [Rgb; 3],
}

#[derive(Debug, Deserialize)]
struct RailHead {
    id: String,
    core: Rgb,
    glow: Rgb,
    cut: u8,
}

#[derive(Debug, Deserialize)]
struct GunsHead {
    finishes: Vec<FinishHead>,
    rails: Vec<RailHead>,
    beams: [Effect; 2],
    studio: Lamps,
}

pub struct Catalog {
    pub(crate) finishes: Vec<FinishHead>,
    /// Those with a shape of their own.
    pub(crate) models: Vec<String>,
    rails: HashMap<String, Rail>,
    pub(crate) beams: [Effect; 2],
    pub(crate) studio: Lamps,
}

/// A list of numbers in a file. Every list of a mesh has one.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Squeezed {
    pub vertices: Part,
    pub indices: Option<Part>,
    pub count: u32,
    pub table: Part,
}

static ALL: OnceLock<Catalog> = OnceLock::new();
static READER: OnceLock<Reader> = OnceLock::new();
static GUNS: &[u8] = include_bytes!("../../../assets/looks/guns.pack");

/// How the files are read. Until it is said, everybody looks plain.
pub fn read_with(reader: Reader) {
    // Only the first one counts, and there is only one.
    _ = READER.set(reader);
}

pub fn all() -> &'static Catalog {
    // They are part of the program, and a test reads them.
    ALL.get_or_init(|| Catalog::read().expect("the lists are what the exporter writes"))
}

pub(crate) fn reader() -> Option<Reader> {
    READER.get().copied()
}

pub(crate) fn pack<T: serde::de::DeserializeOwned>(read: Reader, name: &str) -> Result<Pack<T>, String> {
    Pack::read(&read(name)?).map_err(|e| format!("{name}: {e}"))
}

impl Catalog {
    fn read() -> Result<Catalog, ig_pack::PackError> {
        let guns = Pack::<GunsHead>::read(GUNS)?.head;
        let rail = |r: RailHead| (r.id, Rail { core: r.core, glow: r.glow, cut: r.cut });
        Ok(Catalog {
            models: guns.finishes.iter().filter_map(|f| f.model.clone()).collect(),
            finishes: guns.finishes,
            rails: guns.rails.into_iter().map(rail).collect(),
            beams: guns.beams,
            studio: guns.studio,
        })
    }

    /// A finish by its id, "gun.stock".
    pub fn finish(&self, id: &str) -> Option<u16> {
        self.finishes.iter().position(|f| f.id == id).map(|i| i as u16)
    }

    pub fn rail(&self, id: &str) -> Option<Rail> {
        self.rails.get(id).copied()
    }

    /// Which of the models a finish is, if it has a shape of its own.
    pub(crate) fn model(&self, finish: u16) -> Option<usize> {
        let name = self.finishes.get(usize::from(finish))?.model.as_ref()?;
        self.models.iter().position(|m| m == name)
    }
}
