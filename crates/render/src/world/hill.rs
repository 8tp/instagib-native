//! `src/game/hill/marker.ts`: the hill in the world. Its edge on the floor, and a thin column of light
//! over it to find it by: white while nobody has it, the holder's colour while somebody does, half and
//! half while two fight over it. The one that comes next is gold, its edge and a column half as high
//! in dashes, and on top of that the seconds until it counts.
//!
//! It never helps or hides anybody: the edge is paint on the floor with a hand's breadth of it
//! standing up, the column and the seconds begin over everyone's head, nothing of it glows or is seen
//! through a wall. What every hill of a map looks like is laid out when the map is loaded.

use std::ops::Range;

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{HillSpec, Map, Pack, Rgb};
use ig_sim::Aabb;
use serde::Deserialize;
use wgpu::BindingResource::{Sampler, TextureView};

use crate::make::{Blend, Kind, Manner, Picture, Pipe, Slot, buffer, group, layout, picture, shader, uniform};
use crate::scene::COMMON;
use crate::world::hill_shape::{Corner, above, column, dashed, edge, free};

/// `HillLook` of the web: how things stand with the hill.
#[derive(Clone, Copy, Debug)]
pub struct HillNow<'a> {
    /// The names of the hill in play and, from a while before, of the one that comes next.
    pub now: &'a str,
    pub next: Option<&'a str>,
    /// Until that.
    pub seconds: u32,
    /// The colour of either half, as light: the same unless it is fought over.
    pub colors: [Rgb; 2],
}

/// The seconds from 1 to 10 side by side, on a dark panel.
static DIGITS: &[u8] = include_bytes!("../../../../assets/looks/seconds.pack");

#[derive(Deserialize)]
struct Digits {
    digits: ig_pack::Texture,
}

/// #ffd95c
const NEXT: [f32; 3] = [1.0, 0.6939, 0.1070];
const COLUMN: f32 = 0.62;
const DASHES: f32 = 0.85;

/// `Hill` in hill.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Look {
    /// The middle, x and z, and half the size.
    place: [f32; 4],
    /// The two halves. w: how much there is of the edge, and of the column.
    a: [f32; 4],
    b: [f32; 4],
    /// Where the seconds are at most, how low they may go, how large they may be, and which one.
    seconds: [f32; 4],
    /// 1 where they hang from a ceiling; how light it is behind the column, 0 to 1.
    more: [f32; 4],
}

/// One hill, in play and as the next.
struct Shape {
    id: String,
    now: Range<u32>,
    next: Range<u32>,
    look: Look,
}

pub struct HillKit {
    parts: wgpu::BindGroupLayout,
    paint: wgpu::RenderPipeline,
    seconds: wgpu::RenderPipeline,
    digits: wgpu::TextureView,
    smooth: wgpu::Sampler,
}

impl HillKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> HillKit {
        let parts = layout(gpu, "hill", &[Slot::Uniform, Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "hill", &[COMMON, include_str!("../shaders/hill.wgsl")]);
        let pipe = |label, entries, vertex, manner| {
            let (groups, kind) = (&[frame, &parts], Kind::Own(manner));
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let paint = Manner { cull: None, ..Kind::Mark.manner() };
        let pack = Pack::<Digits>::read(DIGITS).expect("the exporter wrote it");
        let t = &pack.head.digits;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let digits = Picture { size: t.size, format, mips: true, pixels: pack.bytes(t.data) };
        HillKit {
            paint: pipe("hill", ["standing", "paint"], Some(Corner::LAYOUT), paint),
            seconds: pipe(
                "hill seconds",
                ["panel", "digits"],
                None,
                Manner { blend: Blend::OverAlpha, ..Kind::Cover.manner() },
            ),
            digits: picture(gpu, "hill seconds", digits),
            smooth: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("hill"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            parts,
        }
    }
}

/// All hills of a map, and which of them are to be seen.
pub struct Hills {
    shapes: Vec<Shape>,
    vertices: wgpu::Buffer,
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    looks: [Look; 2],
    shown: [Option<usize>; 2],
    /// How light it is behind beams on this map: a light column needs a dark edge there.
    pub behind: f32,
}

impl Hills {
    pub fn new(gpu: &Gpu, kit: &HillKit, map: &Map) -> Hills {
        let boxes: Vec<Aabb> = map.boxes.iter().map(|b| Aabb::from_six(*b)).collect();
        let mut corners = Vec::new();
        let shapes = map.rules.hills.iter().map(|h| shape(h, &boxes, &mut corners)).collect();
        let numbers = uniform(gpu, "hill", &[Look::default(); 2]);
        let bindings = [numbers.as_entire_binding(), TextureView(&kit.digits), Sampler(&kit.smooth)];
        Hills {
            shapes,
            vertices: buffer(gpu, "hill", wgpu::BufferUsages::VERTEX, &corners),
            group: group(gpu, "hill", &kit.parts, &bindings),
            numbers,
            looks: [Look::default(); 2],
            shown: [None; 2],
            behind: 0.0,
        }
    }

    /// Once a picture. Nothing: there is no hill in this match, or it is over.
    pub fn set(&mut self, hill: Option<HillNow>) {
        let find = |id: &str| self.shapes.iter().position(|s| s.id == id);
        self.shown = hill.map_or([None; 2], |h| [find(h.now), h.next.and_then(find)]);
        let Some(h) = hill else { return };
        let with = |c: Rgb, w: f32| [c[0], c[1], c[2], w];
        if let Some(i) = self.shown[0] {
            let [a, b] = h.colors;
            self.looks[0] = Look { a: with(a, 1.0), b: with(b, COLUMN), ..self.shapes[i].look };
            self.looks[0].more[1] = self.behind;
        }
        if let Some(i) = self.shown[1] {
            let mut look = Look { a: with(NEXT, 1.0), b: with(NEXT, DASHES), ..self.shapes[i].look };
            look.seconds[3] = h.seconds.clamp(1, 10) as f32 - 1.0;
            self.looks[1] = look;
        }
    }

    pub fn step(&self, gpu: &Gpu) {
        if self.shown != [None; 2] {
            gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&self.looks));
        }
    }

    pub fn draw(&self, kit: &HillKit, pass: &mut wgpu::RenderPass) {
        if self.shown == [None; 2] {
            return;
        }
        pass.set_pipeline(&kit.paint);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        if let Some(i) = self.shown[0] {
            pass.draw(self.shapes[i].now.clone(), 0..1);
        }
        if let Some(i) = self.shown[1] {
            pass.draw(self.shapes[i].next.clone(), 1..2);
            pass.set_pipeline(&kit.seconds);
            pass.draw(0..6, 1..2);
        }
    }
}

fn shape(h: &HillSpec, boxes: &[Aabb], corners: &mut Vec<Corner>) -> Shape {
    let whole = free(boxes, h);
    let parts = dashed(h, &whole);
    let mut add = |edge: Vec<Corner>, column: Vec<Corner>| {
        let from = corners.len() as u32;
        corners.extend(edge);
        corners.extend(column);
        from..corners.len() as u32
    };
    let now = add(edge(boxes, h, false), column(h, &whole, false));
    let next = add(edge(boxes, h, true), column(h, &parts, true));
    let at = above(boxes, h, &parts);
    let low = at.low + if at.hangs { at.most.min(1.0) } else { 0.0 };
    let look = Look {
        place: [h.at[0], h.at[2], h.size[0] / 2.0, h.size[1] / 2.0].map(|v| v as f32),
        seconds: [at.y as f32, low as f32, at.most as f32, 0.0],
        more: [f32::from(u8::from(at.hangs)), 0.0, 0.0, 0.0],
        ..Look::default()
    };
    Shape { id: h.id.clone(), now, next, look }
}
