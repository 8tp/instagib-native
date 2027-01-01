//! An intro as the exporter recorded it (`tools/export/intros.ts`): what stands there, and how
//! everything moves, in channels of one number each.

use ig_pack::{Pack, Part, Rgb};
use serde::Deserialize;

use crate::math::V3;

/// Recorded this often a second.
const RATE: f32 = 60.0;

#[derive(Debug, Deserialize)]
pub struct Level {
    pub size: u32,
    pub data: Part,
}

/// What their armour mirrors.
#[derive(Debug, Deserialize)]
pub struct Room {
    pub levels: Vec<Level>,
    pub sh: [V3; 9],
}

#[derive(Debug, Deserialize)]
pub struct Light {
    /// Where the lamps stand, as seen from the middle.
    pub key: V3,
    pub rim: V3,
    /// Of what is far away, in shares of the picture's height.
    pub blur: f32,
    /// The floor mirrors what stands on it.
    pub mirror: bool,
    /// Drawn with ink.
    pub ink: bool,
    /// Its colour, where it begins and where it is whole.
    pub fog: Option<[f32; 5]>,
    pub back: Rgb,
    /// What the main lamp throws shadows in: left, right, top, bottom, near and far.
    pub shadow: [f32; 6],
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Grade {
    pub exposure: f32,
    pub contrast: f32,
    pub sat: f32,
    pub corners: f32,
    pub bloom: f32,
    pub shadows: Rgb,
    pub lights: Rgb,
}

/// The first channel of each.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Where {
    pub pos: usize,
    pub look: usize,
    pub fov: usize,
    pub roll: usize,
    pub shake: usize,
    pub flash: usize,
    pub fade: usize,
    pub rate: usize,
    pub wind: usize,
    pub sky: usize,
    pub ground: usize,
    pub key: usize,
    pub rim: usize,
    pub around: usize,
    pub eyes: usize,
    pub coils: usize,
    pub own: usize,
    pub body: usize,
    pub size: usize,
    pub feet: usize,
    pub loose: usize,
    pub hat: usize,
    pub leans: usize,
    pub gun: usize,
    pub coat: usize,
    pub go: usize,
    pub hot: usize,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Mesh,
    /// Many of one mesh, each on its own way.
    Slabs,
    /// Small pieces that fly and fall.
    Bits,
    Dots,
    Smoke,
    Sky,
    Shaft,
    Ring,
    Column,
}

/// What a thing is made of. Each kind has some of these.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Made {
    pub lit: bool,
    pub rough: f32,
    pub metal: f32,
    pub glow: Rgb,
    pub adds: bool,
    pub clear: bool,
    pub opacity: f32,
    pub fog: bool,
    pub both: bool,
    pub picture: i32,
    pub photo: i32,
    /// How much it mirrors, how much of that only in puddles, how soft; and from where to where it ends.
    pub wet: Option<V3>,
    pub end: Option<[f32; 2]>,
    /// Of the sky.
    pub top: Rgb,
    pub mid: Rgb,
    pub low_sky: Rgb,
    pub bend: f32,
    pub sun: V3,
    pub size: f32,
    pub light: Rgb,
    pub halo: Rgb,
    /// Of light one can see.
    pub long: f32,
    /// Of smoke.
    pub thick: f32,
    pub soft: f32,
    pub tones: f32,
    pub low: f32,
    pub la: V3,
    pub lb: V3,
    pub which: usize,
}

/// How pieces fly.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default)]
pub struct How {
    pub gravity: f32,
    pub drag: f32,
    pub bounce: f32,
    /// As long as they fly in so many seconds; 0 for those that tumble.
    pub streak: f32,
    pub floor: f32,
    pub flutter: f32,
    pub fade: bool,
    pub which: usize,
}

impl Default for How {
    /// As `Bits` in `intros/set.ts` takes what is left out.
    fn default() -> How {
        How { gravity: 9.0, drag: 0.4, bounce: 0.3, streak: 0.0, floor: 0.0, flutter: 0.0, fade: false, which: 0 }
    }
}

#[derive(Debug, Deserialize)]
pub struct Slabs {
    pub frames: usize,
    pub ranges: Part,
    pub data: Part,
}

#[derive(Debug, Deserialize)]
pub struct Thing {
    pub kind: What,
    /// Far away: drawn on its own, and soft.
    pub back: bool,
    pub order: i32,
    pub geometry: i32,
    pub from: u32,
    /// -1: all of it.
    pub count: i32,
    pub cast: bool,
    pub receive: bool,
    /// Not in the mirror.
    pub hide: bool,
    /// Channels: three rows, whether it is seen, its colour, and what its kind has besides. -1 for none.
    pub at: usize,
    pub seen: usize,
    pub color: i32,
    pub extra: i32,
    /// How many.
    pub n: usize,
    /// Of a dot.
    pub shape: String,
    pub made: Made,
    pub how: Option<How>,
    pub slabs: Option<Slabs>,
    pub tints: Option<Part>,
}

#[derive(Debug, Deserialize)]
pub struct Shape {
    pub corners: Part,
    pub indices: Part,
}

#[derive(Debug, Deserialize)]
pub struct Painted {
    pub w: u32,
    pub h: u32,
    /// The two colours of one that is painted for its wearer: for each sixth of the wheel, and for
    /// somebody grey. Its pixels then say how much there is of the second.
    pub hues: Option<[[Rgb; 2]; 7]>,
    pub pixels: Part,
}

/// Of the robot alone.
#[derive(Debug, Deserialize)]
pub struct Photo {
    pub w: u32,
    pub h: u32,
    /// When, from where, at what, and how: up and down in degrees, and on its side.
    pub takes: Vec<[f32; 9]>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Coat {
    pub color: Rgb,
    pub rough: f32,
}

/// Whose colour is in it.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Whose {
    Own,
    Beam,
}

#[derive(Debug, Deserialize)]
pub struct Head {
    pub sec: f32,
    /// Their gun is in their hands.
    pub gun: bool,
    pub whose: Option<Whose>,
    frames: usize,
    channels: usize,
    pub light: Light,
    pub grade: Grade,
    pub room: Room,
    base: Part,
    moving: Part,
    reel: Part,
    holds: Vec<usize>,
    tinted: Vec<[usize; 3]>,
    pub r#where: Where,
    pub coat: Option<Coat>,
    pub photos: Vec<Photo>,
    pub things: Vec<Thing>,
    pub shapes: Vec<Shape>,
    pub pictures: Vec<Painted>,
    thrown: Part,
    puffs: Part,
}

/// One piece that is thrown, and when.
#[derive(Clone, Copy, Debug)]
pub struct Thrown {
    pub t: f32,
    pub which: usize,
    pub place: usize,
    pub at: V3,
    pub vel: V3,
    pub size: V3,
    pub turn: V3,
    pub life: f32,
    pub way: [f32; 4],
    pub color: Rgb,
    /// How much of the wearer's colour comes on top.
    pub share: Rgb,
}

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub t: f32,
    pub which: usize,
    pub at: V3,
    pub vel: V3,
    pub size: [f32; 2],
    pub age: f32,
    pub life: f32,
    pub k: f32,
    pub spot: [f32; 2],
}

/// How so many slabs lie.
#[derive(Debug)]
pub struct Lie {
    frames: usize,
    ranges: Vec<f32>,
    data: Vec<u16>,
}

/// All of it that the processor needs.
#[derive(Debug)]
pub struct Script {
    pub head: Head,
    base: Vec<f32>,
    /// A channel that moves, whether it jumps, and its frames.
    moving: Vec<(usize, bool)>,
    reel: Vec<f32>,
    pub thrown: Vec<Thrown>,
    pub puffs: Vec<Puff>,
    /// For the things that have slabs.
    pub lies: Vec<Option<Lie>>,
}

fn three(n: &[f32], i: usize) -> V3 {
    [n[i], n[i + 1], n[i + 2]]
}

impl Script {
    pub fn new(pack: Pack<Head>) -> Script {
        let h = &pack.head;
        let thrown = |n: &[f32; 26]| Thrown {
            t: n[0],
            which: n[1] as usize,
            place: n[2] as usize,
            at: three(n, 3),
            vel: three(n, 6),
            size: three(n, 9),
            turn: three(n, 12),
            life: n[15],
            way: [n[16], n[17], n[18], n[19]],
            color: three(n, 20),
            share: three(n, 23),
        };
        let puff = |n: &[f32; 15]| Puff {
            t: n[0],
            which: n[1] as usize,
            at: three(n, 2),
            vel: three(n, 5),
            size: [n[8], n[9]],
            age: n[10],
            life: n[11],
            k: n[12],
            spot: [n[13], n[14]],
        };
        let lie = |s: &Slabs| Lie {
            frames: s.frames,
            ranges: pack.floats(s.ranges).to_vec(),
            data: pack.shorts(s.data).iter().map(|v| v.cast_unsigned()).collect(),
        };
        let jumps = |c: &u32| (*c as usize, h.holds.contains(&(*c as usize)));
        Script {
            base: pack.floats(h.base).to_vec(),
            moving: pack.words(h.moving).iter().map(jumps).collect(),
            reel: pack.floats(h.reel).to_vec(),
            thrown: pack.floats(h.thrown).as_chunks::<26>().0.iter().map(thrown).collect(),
            puffs: pack.floats(h.puffs).as_chunks::<15>().0.iter().map(puff).collect(),
            lies: h.things.iter().map(|t| t.slabs.as_ref().map(lie)).collect(),
            head: pack.head,
        }
    }

    pub fn channels(&self) -> usize {
        self.head.channels
    }

    /// Every channel at `t` seconds, for a wearer of this colour.
    pub fn at(&self, t: f32, own: Rgb, now: &mut [f32]) {
        now.copy_from_slice(&self.base);
        let (i, k) = between(t * RATE, self.head.frames);
        for ((c, jumps), own) in self.moving.iter().zip(self.reel.chunks_exact(self.head.frames)) {
            now[*c] = if *jumps { own[i] } else { own[i] + (own[i + 1] - own[i]) * k };
        }
        for [c, share, part] in &self.head.tinted {
            now[*c] += now[*share] * own[*part];
        }
    }
}

/// The frame before, and how far it is to the next.
fn between(at: f32, frames: usize) -> (usize, f32) {
    let at = at.clamp(0.0, frames as f32 - 1.001);
    (at as usize, at.fract())
}

impl Lie {
    /// Where one of them is and how it is turned.
    pub fn at(&self, t: f32, one: usize) -> (V3, [f32; 4]) {
        let (i, k) = between(t * RATE / 2.0, self.frames);
        let n: [f32; 6] = std::array::from_fn(|c| {
            let c = one * 6 + c;
            let [low, wide] = [self.ranges[c * 2], self.ranges[c * 2 + 1]];
            if wide == 0.0 {
                return low;
            }
            let of = |f: usize| f32::from(self.data[c * self.frames + f]);
            low + wide * (of(i) + (of(i + 1) - of(i)) * k) / 65535.0
        });
        let w = (1.0 - n[3] * n[3] - n[4] * n[4] - n[5] * n[5]).max(0.0).sqrt();
        ([n[0], n[1], n[2]], [n[3], n[4], n[5], w])
    }
}
