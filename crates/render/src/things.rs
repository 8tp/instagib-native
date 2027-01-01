//! What a page shows that nobody wears: the cars of the Drive-in, and a case, which opens. Both are
//! made of what hats are made of and drawn with them (`wear.rs`).

use aim_gpu::Gpu;
use ig_pack::Rgb;
use serde::Deserialize;

use crate::gear::PARTS;
use crate::looks::{self, Reader};
use crate::math::{Mat4, STILL, V3, about, mul, set};
use crate::program::Mesh;
use crate::squeezed::Variants;
use crate::wear::mesh;

#[derive(Clone, Copy, Debug)]
pub enum Thing<'a> {
    /// By its id, in somebody's colour.
    Car(&'a str, Rgb),
    /// By its kind, and how far it is open, 0 to 1.
    Case(&'a str, f32),
}

/// How far the lid goes up, and the tongue of the latch.
const LID: f32 = 1.95;
const LATCH: f32 = 2.5;
/// What is as large as a car looks paler than a robot in the same colour (`hub/car-paint.ts`).
const DEEPER: f32 = 1.45;

#[derive(Debug, Deserialize)]
struct Paints {
    id: String,
    body: Rgb,
    trim: Rgb,
}

#[derive(Debug, Deserialize)]
struct Head {
    cars: Vec<String>,
    /// Of each car, then of the case.
    meshes: Vec<Variants>,
    cases: Vec<Paints>,
    hinge: V3,
    latch: V3,
}

pub struct Things {
    head: Head,
    pub meshes: Vec<Mesh>,
}

/// One of them, ready to be drawn: its mesh, its two colours, and where its parts are.
pub struct Shown {
    pub which: usize,
    pub own: Rgb,
    pub trim: Rgb,
    pub places: [Mat4; PARTS],
}

impl Things {
    pub fn read(gpu: &Gpu, read: Reader) -> Result<Things, String> {
        let pack = looks::pack::<Head>(read, "looks/things.pack")?;
        let meshes = pack.head.meshes.iter().map(|m| mesh(gpu, &pack, m, 0)).collect();
        Ok(Things { head: pack.head, meshes })
    }

    pub fn show(&self, what: &Thing, at: &Mat4) -> Option<Shown> {
        match *what {
            Thing::Car(id, color) => {
                let which = self.head.cars.iter().position(|c| c == id)?;
                Some(Shown { which, own: color.map(|v| v.powf(DEEPER)), trim: [1.0; 3], places: [*at; PARTS] })
            }
            Thing::Case(id, open) => {
                let paints = self.head.cases.iter().find(|c| c.id == id)?;
                let open = open.clamp(0.0, 1.0);
                let turned = |by: f32| about([1.0, 0.0, 0.0], -by);
                let lid = mul(at, &set(self.head.hinge, turned(LID * open), 1.0));
                // The latch springs up before the lid moves much.
                let tongue = mul(&lid, &set(self.head.latch, turned(LATCH * (open * 3.0).min(1.0)), 1.0));
                let light = mul(at, &set([0.0; 3], STILL, if open > 0.0 { 1.0 } else { 0.0 }));
                let places = [*at, lid, tongue, light];
                Some(Shown { which: self.head.cars.len(), own: paints.body, trim: paints.trim, places })
            }
        }
    }
}
