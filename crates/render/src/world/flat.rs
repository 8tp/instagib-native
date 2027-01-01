//! `src/game/world/flat.ts`: a map in flat colours. The same faces as ever with the same baked light, so
//! nobody hides or shows who would not on the painted map. It is laid out when the map is loaded, and lies
//! ready beside the painted one: another look only writes numbers.

use std::ops::Range;

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Face, Map, Pack, Rgb};

use crate::make::{Kind, Pipe, buffer, shader, uniform};
use crate::scene::COMMON;
use crate::world::look::{FlatLook, to_scene};
use crate::world::water::WATER;

pub const MATT: &str = include_str!("../shaders/matt.wgsl");
const FLAT: &str = include_str!("../shaders/flat.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
struct Corner {
    at: [f32; 3],
    /// On the light map.
    uv: [f32; 2],
    /// And which colour.
    normal: [i8; 4],
}

impl Corner {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: size_of::<Corner>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Snorm8x4],
    };
}

/// `Flat` in flat.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    colors: [[f32; 4]; 5],
    light: [f32; 4],
}

/// The programs of one kind of map.
#[derive(Clone)]
pub struct FlatPipes {
    wall: wgpu::RenderPipeline,
    /// Of a building over water: what never gets wet.
    dry: Option<wgpu::RenderPipeline>,
    /// Marks on the floor. No map with water has any.
    marks: Option<wgpu::RenderPipeline>,
    shadow: wgpu::RenderPipeline,
}

impl FlatPipes {
    /// `layouts`: of the frame, and of a wall.
    pub fn new(gpu: &Gpu, layouts: [&wgpu::BindGroupLayout; 2], samples: u32, rich: bool) -> FlatPipes {
        let code = shader(gpu, "flat", &[COMMON, MATT, FLAT, include_str!("../shaders/flat_dry.wgsl")]);
        let constants = &[("SHADOWS", f64::from(u8::from(rich)))];
        let pipe = |label, entries, kind, samples| {
            let (groups, vertex) = (&layouts, Some(Corner::LAYOUT));
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants }.build()
        };
        FlatPipes {
            wall: pipe("flat", ["vertex", "plain"], Kind::Solid, samples),
            dry: None,
            marks: Some(pipe("flat marks", ["vertex", "plain"], Kind::Decal, samples)),
            shadow: pipe("flat shadow", ["shadow", ""], Kind::Shadow, 1),
        }
    }

    /// `layouts`: also of the water. `switches`: those of water.wgsl.
    pub fn over_water(
        &self,
        gpu: &Gpu,
        layouts: [&wgpu::BindGroupLayout; 3],
        samples: u32,
        switches: &[(&str, f64); 3],
    ) -> FlatPipes {
        let on = |name: &str| switches.iter().find(|s| s.0 == name).map_or(0.0, |s| s.1);
        let wet = [include_str!("../shaders/wet.wgsl"), include_str!("../shaders/flat_wet.wgsl")];
        let code = shader(gpu, "wet flat", &[COMMON, MATT, WATER, wet[0], FLAT, wet[1]]);
        let constants = &[switches[0], switches[1], switches[2], ("SHADOWS", on("RICH"))];
        let pipe = |label, entry| {
            let (groups, entries) = (&layouts, ["vertex", entry]);
            let (vertex, kind) = (Some(Corner::LAYOUT), Kind::Solid);
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants }.build()
        };
        FlatPipes {
            wall: pipe("wet flat", "wet"),
            dry: (on("ROOMS") > 0.0).then(|| pipe("flat over water", "above")),
            marks: None,
            shadow: self.shadow.clone(),
        }
    }
}

/// Everything of one map.
pub struct Flat {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Where each of [`Shape`]'s parts ends.
    ends: [u32; 5],
    numbers: wgpu::Buffer,
    exposure: f32,
    gain: f32,
}

impl Flat {
    pub fn new(gpu: &Gpu, map: &Pack<Map>) -> Option<Flat> {
        let gain = map.head.faces.as_ref()?.gain;
        let shape = Shape::of(map)?;
        Some(Flat {
            vertices: buffer(gpu, "flat", wgpu::BufferUsages::VERTEX, &shape.corners),
            indices: buffer(gpu, "flat", wgpu::BufferUsages::INDEX, &shape.indices),
            ends: shape.ends,
            numbers: uniform(gpu, "flat", &Numbers::zeroed()),
            exposure: map.head.light.exposure,
            gain,
        })
    }

    pub fn numbers(&self) -> wgpu::BindingResource<'_> {
        self.numbers.as_entire_binding()
    }

    pub fn paint(&self, gpu: &Gpu, look: &FlatLook) {
        let light = |c: Rgb| {
            let [r, g, b] = to_scene(c, self.exposure);
            [r, g, b, 0.0]
        };
        let numbers = Numbers { colors: look.colors.map(light), light: [self.gain, look.light, 0.0, 0.0] };
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
    }

    /// `group`: that of a wall, with [`Flat::numbers`] and the light map.
    pub fn draw(&self, pipes: &FlatPipes, pass: &mut wgpu::RenderPass, group: &wgpu::BindGroup) {
        let [cast, dry_cast, dry, all, marks] = self.ends;
        pass.set_bind_group(1, group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut part = |pipe: &wgpu::RenderPipeline, which: Range<u32>| {
            if !which.is_empty() {
                pass.set_pipeline(pipe);
                pass.draw_indexed(which, 0, 0..1);
            }
        };
        if dry > cast {
            // Most of the water is behind it.
            part(pipes.dry.as_ref().unwrap_or(&pipes.wall), cast..dry);
            part(&pipes.wall, 0..cast);
            part(&pipes.wall, dry..all);
        } else {
            debug_assert_eq!(dry_cast, cast);
            part(&pipes.wall, 0..all);
        }
        if let Some(pipe) = &pipes.marks {
            part(pipe, all..marks);
        }
    }

    pub fn draw_shadow(&self, pipes: &FlatPipes, pass: &mut wgpu::RenderPass, group: &wgpu::BindGroup) {
        pass.set_pipeline(&pipes.shadow);
        pass.set_bind_group(1, group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.ends[1], 0, 0..1);
    }
}

/// One quad for each face, or two where a face ends in an edge of something one can climb. First those
/// that cast a shadow, of them last those that never get wet; then those that cast none, of them those
/// first; then the marks.
struct Shape {
    corners: Vec<Corner>,
    indices: Vec<u32>,
    ends: [u32; 5],
}

impl Shape {
    fn of(map: &Pack<Map>) -> Option<Shape> {
        let faces = map.head.faces.as_ref()?;
        let (kinds, lips) = (map.bytes(faces.kinds), map.floats(faces.lips));
        let size = map.head.textures[map.head.lightmap.texture].size;
        let mut shape = Shape { corners: Vec::new(), indices: Vec::new(), ends: [0; 5] };
        let parts = [(true, false), (true, true), (false, true), (false, false)];
        for (end, (casts, dry)) in parts.into_iter().enumerate() {
            for ((f, kind), lip) in map.head.bake.faces.iter().zip(kinds).zip(lips) {
                let has = |bit: u8| kind & bit != 0;
                if !has(Face::DRAWN) || has(Face::CASTS) != casts || has(Face::DRY) != dry {
                    continue;
                }
                let top = f[9] - f64::from(*lip);
                if *lip > 0.0 {
                    shape.quad(f, [top, f[9]], Face::DETAILS, size);
                }
                shape.quad(f, [f[8], top], kind & Face::ROLE, size);
            }
            shape.ends[end] = shape.indices.len() as u32;
        }
        if let Some(marks) = &faces.marks {
            let first = shape.corners.len() as u32;
            shape.corners.extend(map.floats(marks.vertices).as_chunks::<8>().0.iter().map(|v| Corner {
                at: [v[0], v[1], v[2]],
                uv: [v[6], v[7]],
                normal: turned([v[3], v[4], v[5]], Face::DETAILS),
            }));
            let indices: &[u32] = bytemuck::cast_slice(map.bytes(marks.indices));
            shape.indices.extend(indices.iter().map(|i| first + i));
        }
        shape.ends[4] = shape.indices.len() as u32;
        Some(shape)
    }

    /// The part of a face between two heights, or two lines along its second axis.
    fn quad(&mut self, f: &[f64; 14], [v0, v1]: [f64; 2], role: u8, [width, height]: [u32; 2]) {
        let [_, axis, sign, plane, ua, va, u0, u1, from, to, x, y, nu, nv] = *f;
        let first = self.corners.len() as u32;
        let along = |v: f64, from: f64, to: f64| if to > from { (v - from) / (to - from) } else { 0.0 };
        for (u, v) in [(u0, v0), (u1, v0), (u1, v1), (u0, v1)] {
            let (mut at, mut normal) = ([0.0f32; 3], [0.0f32; 3]);
            at[axis as usize] = plane as f32;
            at[ua as usize] = u as f32;
            at[va as usize] = v as f32;
            normal[axis as usize] = sign as f32;
            // From the middle of its first texel to that of its last.
            let s = (x + along(u, u0, u1) * (nu - 1.0) + 0.5) / f64::from(width);
            let t = (y + along(v, from, to) * (nv - 1.0) + 0.5) / f64::from(height);
            self.corners.push(Corner { at, uv: [s as f32, t as f32], normal: turned(normal, role) });
        }
        let turn = if (if axis == 2.0 { sign } else { -sign }) < 0.0 { [0, 2, 1, 0, 3, 2] } else { [0, 1, 2, 0, 2, 3] };
        self.indices.extend(turn.map(|i| first + i));
    }
}

fn turned([x, y, z]: [f32; 3], role: u8) -> [i8; 4] {
    let byte = |v: f32| (v * 127.0).round() as i8;
    [byte(x), byte(y), byte(z), role as i8]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much surface looks each of the six ways.
    fn areas(triangles: impl Iterator<Item = [[f32; 3]; 3]>) -> [f64; 6] {
        let mut sum = [0.0; 6];
        for [a, b, c] in triangles {
            let (u, v) = (crate::math::minus(b, a), crate::math::minus(c, a));
            let n = crate::math::cross(u, v);
            for (i, n) in n.into_iter().enumerate() {
                sum[i * 2 + usize::from(n < 0.0)] += f64::from(n.abs()) / 2.0;
            }
        }
        sum
    }

    #[test]
    fn nothing_is_missing_and_nothing_is_too_much() {
        for id in ["causeway", "backrooms", "deepend", "library", "training"] {
            let map = crate::world::from_web::map(id);
            let shape = Shape::of(&map).expect("the file has faces");
            let walls = &shape.indices[..shape.ends[3] as usize];
            let flat =
                areas(walls.as_chunks::<3>().0.iter().map(|t| [0, 1, 2].map(|i| shape.corners[t[i] as usize].at)));
            let painted = map.head.bake.faces.iter().zip(map.bytes(map.head.faces.as_ref().unwrap().kinds));
            let mut all = [0.0; 6];
            for (f, _) in painted.filter(|(_, k)| *k & Face::DRAWN != 0) {
                all[f[1] as usize * 2 + usize::from(f[2] < 0.0)] += (f[7] - f[6]) * (f[9] - f[8]);
            }
            for (a, b) in flat.iter().zip(all) {
                assert!((a - b).abs() < 0.001 * b.max(1.0), "{id}: {flat:?} and not {all:?}");
            }
            for c in &shape.corners {
                assert!(c.uv.iter().all(|v| (0.0..=1.0).contains(v)), "{id}: {c:?}");
            }
            // Each triangle faces where its corners say.
            for t in shape.indices.as_chunks::<3>().0 {
                let [a, b, c] = [0, 1, 2].map(|i| shape.corners[t[i] as usize]);
                let n = crate::math::cross(crate::math::minus(b.at, a.at), crate::math::minus(c.at, a.at));
                let along: f32 = (0..3).map(|i| n[i] * f32::from(a.normal[i])).sum();
                assert!(along >= 0.0, "{id}: {a:?} {b:?} {c:?}");
            }
        }
    }
}
