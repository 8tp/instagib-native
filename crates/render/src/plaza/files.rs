//! What `tools/export/plaza.ts` took out of the web game.

use std::collections::HashMap;

use ig_pack::{Pack, Part, Rgb};
use serde::Deserialize;

use crate::looks::{self, Reader};
use crate::robot::clip::Clip;

/// A list of corners, and which of them one sees and which the sun does.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) struct Lit {
    pub vertices: Part,
    pub seen: [u32; 2],
    pub casts: [u32; 2],
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) struct Painted {
    pub size: [u32; 2],
    pub pixels: Part,
}

#[derive(Debug, Deserialize)]
pub(super) struct WordsHead {
    pub vertices: Part,
    pub open: [u32; 2],
    pub shut: [u32; 2],
    pub bright: f32,
    pub picture: Painted,
}

#[derive(Debug, Deserialize)]
pub(super) struct MarksHead {
    pub vertices: Part,
    pub picture: Painted,
}

#[derive(Debug, Deserialize)]
pub(super) struct PuddlesHead {
    pub vertices: Part,
    /// Rows of lamps, from one end to the other: how far each hangs through, and how many lamps it has.
    pub rows: Vec<[[f32; 4]; 2]>,
    pub top: Rgb,
    pub mid: Rgb,
    pub low: Rgb,
    pub neon: Rgb,
}

#[derive(Debug, Deserialize)]
pub(super) struct ScreenHead {
    pub at: [f32; 3],
    pub size: [f32; 2],
    pub lens: [f32; 3],
}

#[derive(Debug, Deserialize)]
pub(super) struct BeamHead {
    pub vertices: Part,
    pub color: Rgb,
    pub bright: f32,
}

#[derive(Debug, Deserialize)]
pub(super) struct SceneryHead {
    pub slopes: Part,
    pub shapes: Lit,
    pub hall: Lit,
    pub glows: Part,
    pub neon: Part,
    pub wires: Part,
    pub wire: Rgb,
    pub words: WordsHead,
    pub marks: MarksHead,
    pub net: Part,
    pub puddles: PuddlesHead,
    pub screen: ScreenHead,
    pub beam: BeamHead,
    pub corner: Painted,
    /// What shines on other graphics is held down to this on low ones.
    pub dim: f32,
}

#[derive(Debug, Deserialize)]
pub(super) struct CarHead {
    pub id: String,
    pub near: Part,
    pub far: Part,
}

#[derive(Debug, Deserialize)]
pub(super) struct CarsHead {
    pub cars: Vec<CarHead>,
}

#[derive(Debug, Deserialize)]
pub(super) struct SmallHead {
    pub name: String,
    pub vertices: Part,
    pub indices: Part,
}

#[derive(Debug, Deserialize)]
pub(super) struct SmallsHead {
    pub shapes: Vec<SmallHead>,
    /// Where the middle of each gun is.
    pub guns: HashMap<String, [f32; 3]>,
}

/// A corner of the list, and the order they come in.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(super) struct Listed {
    pub vertices: Part,
}

/// A piece of a case. Those of the lid are placed from its hinge.
#[derive(Clone, Debug, Deserialize)]
pub struct Piece {
    pub name: String,
    pub lid: bool,
    pub at: [f32; 3],
}

#[derive(Debug, Deserialize)]
pub(super) struct Coated {
    pub color: Rgb,
    pub rough: f32,
    pub metal: f32,
}

/// What a case is for, and the colours of it and of the cards that turn out of it.
#[derive(Clone, Debug, Deserialize)]
pub struct Kind {
    pub id: String,
    pub body: Rgb,
    pub trim: Rgb,
    pub board: Rgb,
    pub frame: Rgb,
}

#[derive(Debug, Deserialize)]
pub(super) struct CrateHead {
    pub vertices: Part,
    pub indices: Part,
    pub pieces: Vec<Piece>,
    pub size: [f32; 3],
    /// Body, trim, ink, metal, deep, bolt.
    pub paints: Vec<Coated>,
    pub kinds: Vec<Kind>,
}

#[derive(Debug, Deserialize)]
pub(super) struct BattleHead {
    #[serde(rename = "crate")]
    pub shape: CrateHead,
    pub card: Listed,
}

#[derive(Debug, Deserialize)]
struct FolkHead {
    clips: Part,
}

/// All of it, read but not on the graphics card yet.
pub struct Files {
    pub(super) scenery: Pack<SceneryHead>,
    pub(super) cars: Pack<CarsHead>,
    pub(super) small: Pack<SmallsHead>,
    pub(super) battle: Pack<BattleHead>,
    /// How our own robots move.
    pub(super) clips: Vec<Clip>,
}

impl Files {
    /// Takes a moment: for a thread of its own.
    pub fn read(read: Reader) -> Result<Files, String> {
        let folk: Pack<FolkHead> = looks::pack(read, "plaza/folk.pack")?;
        let clips = serde_json::from_slice(folk.bytes(folk.head.clips)).map_err(|e| format!("clips: {e}"))?;
        Ok(Files {
            clips,
            scenery: looks::pack(read, "plaza/scenery.pack")?,
            cars: looks::pack(read, "plaza/cars.pack")?,
            small: looks::pack(read, "plaza/small.pack")?,
            battle: looks::pack(read, "plaza/battle.pack")?,
        })
    }

    /// The cases there are to battle with.
    pub fn kinds(&self) -> &[Kind] {
        &self.battle.head.shape.kinds
    }

    /// What each of them comes apart into.
    pub fn pieces(&self) -> &[Piece] {
        &self.battle.head.shape.pieces
    }

    /// How wide, high and deep one is without its lid: that hangs at the upper edge of its back.
    pub fn case(&self) -> [f32; 3] {
        self.battle.head.shape.size
    }

    pub fn car(&self, id: &str) -> Option<u8> {
        self.cars.head.cars.iter().position(|c| c.id == id).map(|i| i as u8)
    }

    /// Which of the small things has this name.
    pub fn small(&self, name: &str) -> Option<u8> {
        self.small.head.shapes.iter().position(|s| s.name == name).map(|i| i as u8)
    }

    /// The middle of a gun, by its finish.
    pub fn middle(&self, finish: &str) -> [f32; 3] {
        self.small.head.guns.get(finish).copied().unwrap_or_default()
    }
}
