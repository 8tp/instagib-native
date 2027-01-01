//! The heads, as the exporters write them.

use serde::Deserialize;

use crate::{Looks, Part, Rules};

pub type Rgb = [f32; 3];

#[derive(Clone, Debug, Deserialize)]
pub struct Texture {
    pub size: [u32; 2],
    pub srgb: bool,
    pub mips: bool,
    pub repeat: bool,
    pub data: Part,
}

/// 13 floats a vertex: position, normal, uv, light map uv, colour.
#[derive(Clone, Debug, Deserialize)]
pub struct Mesh {
    pub name: String,
    pub paint: bool,
    pub unlit: bool,
    pub shadow: bool,
    pub lit: bool,
    pub vertices: Part,
    pub indices: Part,
    /// Metres to the repeat of its pictures, where they lie along the axes of the world.
    #[serde(default)]
    pub tile: Option<f32>,
    pub albedo: Option<usize>,
    pub normal: Option<usize>,
    /// Occlusion, roughness, metal.
    pub orm: Option<usize>,
    pub normal_scale: f32,
    pub ao: f32,
    pub metalness: f32,
    pub roughness: f32,
    pub color: Rgb,
    pub emissive: Rgb,
    /// The settings may tint it and let it shine by itself.
    #[serde(default)]
    pub styled: bool,
}

/// What each of [`Bake::faces`] is, in the same order, and what else a map in flat colours is made of.
#[derive(Clone, Debug, Deserialize)]
pub struct Faces {
    /// A byte each: its role, 0 to 4, and the bits of [`Face`].
    pub kinds: Part,
    /// A float each: how high its upper edge is that says one can climb it, 0 for none.
    pub lips: Part,
    /// Three floats each: its colour as it is painted, on average and in light.
    pub colors: Part,
    /// One over the average light, which is as bright as the picked colours are.
    pub gain: f32,
    /// On the ground, in the colour of the edges.
    pub marks: Option<Marks>,
    /// Signs that shine.
    pub fixtures: Option<Mesh>,
    /// What lies on the painted floors, the topmost first.
    pub paint: Vec<Inlay>,
    /// What is where no wall is, painted: lightness, green to red, blue to yellow.
    pub sky: [f64; 3],
}

/// The bits over the role.
pub struct Face;

impl Face {
    pub const WALLS: u8 = 0;
    pub const FLOOR: u8 = 1;
    pub const CEILING: u8 = 2;
    /// The edge of what one can climb, and marks.
    pub const DETAILS: u8 = 3;
    /// The sides of what one can climb.
    pub const SIDES: u8 = 4;
    pub const ROLE: u8 = 7;
    /// It casts a shadow.
    pub const CASTS: u8 = 8;
    /// The water of the map may reach it, or it is in a building over it and never gets wet.
    pub const WET: u8 = 16;
    pub const DRY: u8 = 32;
    /// Else something else stands there.
    pub const DRAWN: u8 = 64;
    /// Glazed tile as far as the map has any.
    pub const TILED: u8 = 128;
}

/// 8 floats a vertex: position, normal, light map uv.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Marks {
    pub vertices: Part,
    pub indices: Part,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Inlay {
    /// x and z, from and to.
    pub area: [f64; 4],
    pub y: f64,
    pub color: [f64; 3],
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Lightmap {
    pub texture: usize,
    pub scale: f32,
}

/// How much of the moving lights the lit walls take, and how much colour they may have.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Shading {
    pub sun: f32,
    pub fill: f32,
    pub hemi: f32,
    pub ibl: f32,
    pub saturation: f32,
    pub chroma_cap: f32,
    pub shadow_lift: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Sun {
    pub dir: [f32; 3],
    pub color: Rgb,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Hemi {
    pub sky: Rgb,
    pub ground: Rgb,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Fog {
    pub color: Rgb,
    pub near: f32,
    pub far: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Light {
    pub exposure: f32,
    pub env: f32,
    pub sun: Sun,
    pub fill: Sun,
    pub hemi: Hemi,
    pub fog: Fog,
    pub shadow_box: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Sky {
    /// lab, dusk, space, night, interior.
    pub mode: u32,
    pub top: Rgb,
    pub horizon: Rgb,
    pub mid: Rgb,
    pub ground: Rgb,
    pub sun: Rgb,
    pub glow: Rgb,
    /// A clear sky has a few flat ones, in the colour of the glow.
    pub clouds: bool,
    pub nebula: [Rgb; 3],
    pub sun_size: f32,
    pub sun_glow: f32,
    pub band: f32,
    pub stars: f32,
    pub horizon_scene: Rgb,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Spot {
    pub dir: [f64; 3],
    pub outer: f64,
    pub inner: f64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct BakeLight {
    pub at: [f64; 3],
    pub color: [f64; 3],
    pub range: f64,
    pub radius: f64,
    pub spot: Option<Spot>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct BakeSky {
    pub color: [f64; 3],
    pub length: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Bake {
    pub boxes: Vec<[f64; 6]>,
    pub drawn: Vec<bool>,
    pub sun_ignored: Vec<bool>,
    pub ambient_up: [f64; 3],
    pub ambient_down: [f64; 3],
    pub ao_radius: f64,
    pub ao_strength: f64,
    pub sky: Option<BakeSky>,
    pub sun: Option<[f64; 3]>,
    pub lights: Vec<BakeLight>,
    /// Box, axis, sign, plane, u axis, v axis, u from and to, v from and to, x, y, width, height.
    pub faces: Vec<[f64; 14]>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Map {
    pub id: String,
    pub name: String,
    pub label: String,
    /// What one bumps into. The floor is first, the lid second.
    pub boxes: Vec<[f64; 6]>,
    /// Above this nothing is drawn of a box.
    pub tops: Vec<f64>,
    /// Each face of a box, +x -x +y -y +z -z: what it is made of in the top byte (stone, tile, wood,
    /// metal, soft, grass), and the colour of its dust as the screen has it.
    pub surfaces: Vec<[u32; 6]>,
    /// About how bright a pale thing looks there.
    pub lit: f32,
    pub spawn: [f64; 3],
    pub spawns: Vec<[f64; 3]>,
    pub bounds: [f64; 6],
    /// Water, doors, belts, hills. `Map::arena` makes of it, and of the boxes, what the rules take.
    #[serde(default)]
    pub rules: Rules,
    /// How the water and the doors look.
    #[serde(default)]
    pub looks: Looks,
    pub anisotropy: u16,
    pub textures: Vec<Texture>,
    pub meshes: Vec<Mesh>,
    /// A file from before there were maps in flat colours has none.
    #[serde(default)]
    pub faces: Option<Faces>,
    pub lightmap: Lightmap,
    pub shading: Shading,
    pub light: Light,
    pub sky: Sky,
    pub bake: Bake,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Level {
    pub size: u32,
    /// Six faces of half floats, +x -x +y -y +z -z.
    pub data: Part,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Env {
    /// Roughness 0 to 1 in even steps.
    pub levels: Vec<Level>,
    /// Irradiance over pi, in spherical harmonics.
    pub sh: [f32; 9],
}

/// 17 floats a vertex: position, normal, colour, (tint, roughness, metal, glow), edges, bone.
#[derive(Clone, Debug, Deserialize)]
pub struct Character {
    pub vertices: Part,
    pub stride: usize,
    pub bones: Vec<String>,
    pub hand: usize,
    /// The gun from the right hand at rest, column by column.
    pub gun: [f32; 16],
    pub pitches: Vec<f32>,
    pub frames: usize,
    pub directions: usize,
    /// Metres run in one cycle of `run`.
    pub cycle: f32,
    pub speed: f32,
    /// Twelve floats a bone, three rows of a matrix: by direction, pitch, frame, bone.
    pub run: Part,
    pub idle: Part,
    pub rise: Part,
    pub fall: Part,
    pub skins: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GunMesh {
    pub vertices: Part,
    pub count: u32,
}

/// 10 floats a vertex: position, normal, (part, edge, axis), and which of its parts moves it along.
#[derive(Clone, Debug, Deserialize)]
pub struct Gun {
    pub high: GunMesh,
    pub low: GunMesh,
    pub coils: usize,
    pub coil_z: [f32; 4],
    pub muzzle: [f32; 3],
    pub colors: Vec<Rgb>,
    pub surfaces: Vec<[f32; 2]>,
    pub edge: Rgb,
    pub accent: Rgb,
    pub accent_hot: Rgb,
}

/// How a map echoes.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct RoomShape {
    /// Until the echo is 60 dB down.
    pub seconds: f32,
    /// Until it begins.
    pub predelay: f32,
    /// 0 bright as steel, 1 dull as cloth.
    pub damp: f32,
    pub wet: f32,
}

/// Several clips of one name are takes of one sound.
#[derive(Clone, Debug, Deserialize)]
pub struct SoundClip {
    pub name: String,
    pub rate: u32,
    pub channels: u8,
    /// What the largest number stands for.
    pub peak: f32,
    pub data: Part,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Sounds {
    pub rooms: std::collections::HashMap<String, RoomShape>,
    pub clips: Vec<SoundClip>,
}
