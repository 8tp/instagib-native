//! Hats, masks, things on the back and what a taunt holds, drawn. Each shape is fetched when
//! somebody first wears it: one for every robot, and for a mask one for every edge of a hat.

use std::collections::HashMap;

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Pack, Part};
use serde::Deserialize;

use crate::figure::{Dress, Figure, Wreck, flying};
use crate::gear::{Gear, Item, PARTS, wardrobe};
use crate::looks::{self, Reader};
use crate::make::{Ground, Kind, Manner, Pipe, Setting, Slot, group, layout, list, write};
use crate::math::{Mat4, rows};
use crate::outline::{SHEET, WAYS};
use crate::program::Mesh;
use crate::scene::COMMON;
use crate::squeezed::{Variants, variant};
use crate::stock::{Porter, Shelf};
use crate::things::{Thing, Things};

const WEAR: &str = include_str!("shaders/wear.wgsl");
const SKIN: &str = include_str!("shaders/made/wear.wgsl");
/// What one robot has on, a cape in two pieces, and what a taunt holds.
const MOST: usize = 6;
/// Of a cape.
const MOST_CORNERS: usize = 240;

const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 14 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Float32],
};
const CLOTH: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 8 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
};

#[derive(Debug, Deserialize)]
struct Detail {
    meshes: Vec<Variants>,
    /// Which mesh, and which of its shapes.
    which: Vec<[usize; 2]>,
    /// Where those of each robot begin.
    starts: Vec<usize>,
}

#[derive(Debug, Deserialize)]
struct ClothHead {
    kinds: Part,
    indices: Part,
}

#[derive(Debug, Deserialize)]
struct WearHead {
    details: [Detail; 2],
    capes: Option<[ClothHead; 2]>,
}

#[derive(Debug, Deserialize)]
struct PropsHead {
    meshes: Vec<Variants>,
}

struct Shape {
    mesh: Option<Mesh>,
    /// From here on its little lights.
    solid: u32,
    /// A cape, finely cut and less so.
    capes: Option<[Mesh; 2]>,
}

/// An item on one robot, close or not, under one edge.
type Key = (u16, u8, bool, usize);

pub struct WearKit {
    layout: wgpu::BindGroupLayout,
    solid: wgpu::RenderPipeline,
    /// The hat of somebody who was shot, in a match.
    wreck: wgpu::RenderPipeline,
    cape: wgpu::RenderPipeline,
    cape_line: wgpu::RenderPipeline,
    solid_shadow: wgpu::RenderPipeline,
    cape_shadow: wgpu::RenderPipeline,
    known: HashMap<Key, usize>,
    shapes: Shelf<Shape>,
    props: Shelf<Vec<Mesh>>,
    things: Shelf<Things>,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Numbers {
    accent: [f32; 4],
    tint: [f32; 4],
    eye: [f32; 4],
    first: [u32; 4],
}

/// What is drawn at one go.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum What {
    Shape { which: usize, lights: bool },
    Cape { which: usize, rough: bool },
    Prop(usize),
    Thing(usize),
}

/// Everything worn in one picture.
pub struct WearBatch {
    numbers: wgpu::Buffer,
    places: wgpu::Buffer,
    corners: wgpu::Buffer,
    group: wgpu::BindGroup,
    /// The second: without a line around it.
    now: Vec<(What, bool, Numbers)>,
    told: Vec<Numbers>,
    told_places: Vec<[[f32; 4]; 3]>,
    told_corners: Vec<[[f32; 4]; 2]>,
}

fn with(c: [f32; 3], w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

fn numbers(dress: &Dress, tint: Option<[f32; 3]>, forced: bool) -> Numbers {
    let paint = &dress.paint;
    let accent = tint.filter(|_| !forced).unwrap_or(paint.color);
    Numbers {
        accent: with(accent, paint.lift * 0.8),
        tint: with(tint.unwrap_or([1.0; 3]), f32::from(u8::from(tint.is_some()))),
        eye: with(paint.core, f32::from(u8::from(forced))),
        first: [0; 4],
    }
}

impl WearKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, setting: Setting) -> WearKit {
        let parts = layout(gpu, "wear", &[Slot::Storage, Slot::Storage, Slot::Storage]);
        let code = setting.shader(gpu, "wear", &[COMMON, WEAR, SKIN]);
        let pipe = |label, entries, vertex, kind: Kind, samples| {
            // Cloth and brims are thin: both sides show.
            let kind = Kind::Own(Manner { cull: None, ..kind.manner() });
            let groups = &[frame, &parts];
            Pipe { gpu, label, groups, shader: &code, entries, vertex: Some(vertex), kind, samples, constants: &[] }
                .build()
        };
        WearKit {
            solid: pipe("wear", ["vertex", "fragment"], CORNER, Kind::Solid, samples),
            wreck: pipe("flying hat", ["vertex", "fragment"], CORNER, Ground::Match.kind(Kind::Solid), samples),
            cape: pipe("cape", ["cape", "fragment"], CLOTH, Kind::Solid, samples),
            cape_line: pipe("cape line", ["cape_line", "line_fragment"], CLOTH, SHEET, samples),
            solid_shadow: pipe("wear shadow", ["shadow", ""], CORNER, Kind::Shadow, 1),
            cape_shadow: pipe("cape shadow", ["cape_shadow", ""], CLOTH, Kind::Shadow, 1),
            layout: parts,
            known: HashMap::new(),
            shapes: Shelf::new(0),
            props: Shelf::new(1),
            things: Shelf::new(1),
        }
    }

    /// For so many robots.
    pub fn batch(&self, gpu: &Gpu, robots: usize) -> WearBatch {
        let (most, most_corners) = (MOST * robots, MOST_CORNERS * robots);
        let numbers = list::<Numbers>(gpu, "worn", most);
        let places = list::<[[f32; 4]; 3]>(gpu, "places", most * PARTS);
        let corners = list::<[[f32; 4]; 2]>(gpu, "capes", most_corners);
        let bindings = [&numbers, &places, &corners].map(wgpu::Buffer::as_entire_binding);
        WearBatch {
            group: group(gpu, "wear", &self.layout, &bindings),
            numbers,
            places,
            corners,
            now: Vec::with_capacity(most),
            told: Vec::with_capacity(most),
            told_places: Vec::with_capacity(most * PARTS),
            told_corners: Vec::with_capacity(most_corners),
        }
    }

    /// True when nothing more is on its way.
    pub fn sort(&mut self) -> bool {
        self.shapes.sort() & self.props.sort() & self.things.sort()
    }

    pub fn settled(&self) -> bool {
        self.shapes.settled() && self.props.settled() && self.things.settled()
    }

    fn shape(&mut self, gpu: &Gpu, porter: &Porter, key: Key) -> Option<usize> {
        let which = match self.known.get(&key) {
            Some(which) => *which,
            None => {
                let which = self.shapes.room();
                self.known.insert(key, which);
                which
            }
        };
        if self.shapes.get(which).is_some() {
            return Some(which);
        }
        let (gpu, read) = (gpu.clone(), looks::reader()?);
        self.shapes.want(which, porter, move || shape(&gpu, key, read));
        None
    }

    pub fn prop(&mut self, gpu: &Gpu, porter: &Porter) -> bool {
        if self.props.get(0).is_some() {
            return true;
        }
        let Some(read) = looks::reader() else { return false };
        let gpu = gpu.clone();
        self.props.want(0, porter, move || {
            let pack = looks::pack::<PropsHead>(read, "looks/props.pack")?;
            Ok(pack.head.meshes.iter().map(|m| mesh(&gpu, &pack, m, 0)).collect())
        });
        false
    }

    /// Asks for what somebody wears before it is to be seen.
    pub fn want(&mut self, gpu: &Gpu, porter: &Porter, dress: &Dress, close: bool) {
        let item = |i: usize| dress.gear[i].and_then(|g| Some((g.item, wardrobe().item(g.item)?)));
        let hat = item(0).map(|h| h.1);
        for (which, item) in (0..3).filter_map(item) {
            self.shape(gpu, porter, (which, dress.body, close, item.rim(hat, dress.body, close)));
        }
    }
}

pub fn mesh<T: serde::de::DeserializeOwned>(gpu: &Gpu, pack: &Pack<T>, from: &Variants, member: usize) -> Mesh {
    let (corners, indices) = variant(pack, from, member);
    let flat = corners.iter().flat_map(|c| {
        let ([x, y, z], [nx, ny, nz]) = (c.at, c.normal);
        let [r, g, b, a, rough, metal, glow, part] = c.row;
        [x, y, z, nx, ny, nz, r, g, b, a, rough, metal, glow, part]
    });
    Mesh::new(gpu, "worn", &flat.collect::<Vec<f32>>(), &indices)
}

fn shape(gpu: &Gpu, (item, body, close, rim): Key, read: Reader) -> Result<Shape, String> {
    let name = &wardrobe().items[usize::from(item)].id;
    let pack = looks::pack::<WearHead>(read, &format!("looks/wear/{name}.pack"))?;
    let detail = &pack.head.details[usize::from(close)];
    let [which, member] = detail.which[detail.starts[usize::from(body)] + rim];
    let from = &detail.meshes[which];
    let cape = |c: &ClothHead| Mesh::new(gpu, "cape", pack.floats(c.kinds), pack.words(c.indices));
    Ok(Shape {
        mesh: (from.indices > 0).then(|| mesh(gpu, &pack, from, member)),
        solid: from.solid,
        capes: pack.head.capes.as_ref().map(|c| c.each_ref().map(cape)),
    })
}

impl WearBatch {
    pub fn clear(&mut self) {
        self.now.clear();
        self.told_places.clear();
        self.told_corners.clear();
    }

    fn add(&mut self, what: What, numbers: Numbers, places: &[Mat4]) {
        self.add_lined(what, numbers, places, false);
    }

    fn add_lined(&mut self, what: What, mut numbers: Numbers, places: &[Mat4], lined: bool) {
        let room = |len: usize, of: usize, more: usize| len + more <= of;
        if room(self.now.len(), self.now.capacity(), 1)
            && room(self.told_places.len(), self.told_places.capacity(), places.len())
        {
            numbers.first[0] = self.told_places.len() as u32;
            self.told_places.extend(places.iter().map(rows));
            self.now.push((what, !lined, numbers));
        }
    }

    /// Everything that somebody has on and holds.
    pub fn dress(&mut self, gpu: &Gpu, kit: &mut WearKit, porter: &Porter, f: &Figure) {
        let (dress, close) = (f.dress(), f.close);
        let hat = f.worn().next().map(|w| w.item());
        for w in f.worn() {
            let key = (w.gear.item, dress.body, close, w.item().rim(hat, dress.body, close));
            let Some(which) = kit.shape(gpu, porter, key) else { continue };
            let Some(shape) = kit.shapes.get(which) else { continue };
            let forced = w.item().is_cape() && dress.forced;
            let mut numbers = numbers(dress, w.gear.tint, forced);
            if shape.mesh.is_some() {
                let lights = w.gear.festive;
                self.add(What::Shape { which, lights }, numbers, &w.places[..w.parts()]);
            }
            let corners = w.corners();
            if !corners.is_empty() && self.told_corners.len() + corners.len() <= self.told_corners.capacity() {
                numbers.first[1] = self.told_corners.len() as u32;
                self.told_corners.extend_from_slice(corners);
                self.add_lined(What::Cape { which, rough: w.rough() }, numbers, &w.places[..1], f.outlined);
            }
        }
        for (prop, place) in f.held.iter().flatten() {
            if kit.prop(gpu, porter) {
                self.add(What::Prop(*prop as usize), numbers(dress, None, false), std::slice::from_ref(place));
            }
        }
    }

    /// The hat of somebody who was shot.
    pub fn hat(&mut self, gpu: &Gpu, kit: &mut WearKit, porter: &Porter, w: &Wreck) {
        let Some((gear, at)): Option<(Gear, _)> = w.dress.gear[0].zip(w.hat) else { return };
        let item: Option<&Item> = wardrobe().item(gear.item);
        let (Some(item), Some(places)) = (item, flying(gear, w.dress.body, &at)) else { return };
        if let Some(which) = kit.shape(gpu, porter, (gear.item, w.dress.body, false, 0)) {
            let numbers = numbers(&w.dress, gear.tint, false);
            self.add(What::Shape { which, lights: gear.festive }, numbers, &places[..item.parts()]);
        }
    }

    /// Something nobody wears.
    pub fn thing(&mut self, gpu: &Gpu, kit: &mut WearKit, porter: &Porter, what: &Thing, at: &Mat4) {
        if let Some(things) = kit.things.get(0) {
            if let Some(s) = things.show(what, at) {
                let (accent, tint) = (with(s.own, 0.0), with(s.trim, 1.0));
                self.add(What::Thing(s.which), Numbers { accent, tint, eye: [0.0; 4], first: [0; 4] }, &s.places);
            }
        } else if let Some(read) = looks::reader() {
            let gpu = gpu.clone();
            kit.things.want(0, porter, move || Things::read(&gpu, read));
        }
    }

    pub fn write(&mut self, gpu: &Gpu) {
        self.now.sort_unstable_by_key(|n| (n.0, n.1));
        self.told.clear();
        self.told.extend(self.now.iter().map(|n| n.2));
        write(gpu, &self.numbers, &self.told);
        write(gpu, &self.places, &self.told_places);
        write(gpu, &self.corners, &self.told_corners);
    }

    /// Before anybody is drawn: see [`crate::outline`].
    pub fn draw_lines(&self, kit: &WearKit, pass: &mut wgpu::RenderPass) {
        let mut at = 0;
        for run in self.now.chunk_by(|a, b| a.0 == b.0) {
            let (from, lined) = (at, run.iter().take_while(|n| !n.1).count() as u32);
            at += run.len() as u32;
            let What::Cape { which, rough } = run[0].0 else { continue };
            let Some(capes) = kit.shapes.get(which).and_then(|s| s.capes.as_ref()) else { continue };
            if lined > 0 {
                pass.set_bind_group(1, &self.group, &[]);
                pass.set_pipeline(&kit.cape_line);
                capes[usize::from(rough)].draw(pass, from * WAYS..(from + lined) * WAYS);
            }
        }
    }

    pub fn draw(&self, kit: &WearKit, pass: &mut wgpu::RenderPass, shadow: bool) {
        self.draw_as(kit, pass, if shadow { &kit.solid_shadow } else { &kit.solid }, shadow);
    }

    /// Of those who were shot: [`WearBatch::hat`] is all there is.
    pub fn draw_dead(&self, kit: &WearKit, pass: &mut wgpu::RenderPass) {
        self.draw_as(kit, pass, &kit.wreck, false);
    }

    fn draw_as(&self, kit: &WearKit, pass: &mut wgpu::RenderPass, solid: &wgpu::RenderPipeline, shadow: bool) {
        if self.now.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        let mut at = 0;
        for run in self.now.chunk_by(|a, b| a.0 == b.0) {
            let who = at..at + run.len() as u32;
            at = who.end;
            match run[0].0 {
                What::Shape { which, lights } => {
                    let Some(shape) = kit.shapes.get(which) else { continue };
                    let Some(mesh) = &shape.mesh else { continue };
                    pass.set_pipeline(solid);
                    mesh.draw_some(pass, if lights && !shadow { mesh.count } else { shape.solid }, who);
                }
                What::Cape { which, rough } => {
                    let Some(capes) = kit.shapes.get(which).and_then(|s| s.capes.as_ref()) else { continue };
                    pass.set_pipeline(if shadow { &kit.cape_shadow } else { &kit.cape });
                    capes[usize::from(rough)].draw(pass, who);
                }
                What::Prop(which) => {
                    let Some(mesh) = kit.props.get(0).and_then(|p| p.get(which)) else { continue };
                    pass.set_pipeline(solid);
                    mesh.draw(pass, who);
                }
                What::Thing(which) => {
                    let Some(mesh) = kit.things.get(0).and_then(|t| t.meshes.get(which)) else { continue };
                    pass.set_pipeline(solid);
                    mesh.draw(pass, who);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::tests::sound;

    #[test]
    fn the_shaders_of_robots_and_what_they_wear_are_ones_the_card_takes() {
        let body = [COMMON, include_str!("shaders/figures.wgsl"), include_str!("shaders/made/body_skin.wgsl")];
        let wrong: Vec<_> =
            [sound("wear", &[COMMON, WEAR, SKIN]), sound("body", &body)].into_iter().flatten().collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn everything_worn_has_a_shape_on_every_robot() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/looks/wear");
        for item in &wardrobe().items {
            let pack = Pack::<WearHead>::read(&std::fs::read(root.join(format!("{}.pack", item.id))).unwrap()).unwrap();
            assert_eq!(pack.head.capes.is_some(), item.is_cape(), "{}", item.id);
            for (d, detail) in pack.head.details.iter().enumerate() {
                for body in 0..4u8 {
                    let rims = wardrobe().items.iter().map(|hat| item.rim(Some(hat), body, d == 1)).max().unwrap();
                    let [which, member] = detail.which[detail.starts[usize::from(body)] + rims];
                    let (corners, indices) = variant(&pack, &detail.meshes[which], member);
                    assert!(indices.iter().all(|i| (*i as usize) < corners.len()), "{}", item.id);
                    // A hat is no larger than half a metre, and what is on a back no wider than one.
                    assert!(corners.iter().all(|c| c.at.iter().all(|v| v.abs() < 1.0)), "{}", item.id);
                    assert!(corners.iter().all(|c| (c.row[7] as usize) < item.parts()), "{}", item.id);
                }
            }
        }
    }
}
