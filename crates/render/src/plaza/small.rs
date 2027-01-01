//! Small things that come and go by the dozen: lamps, coins, pins, slats. Each has its light painted on and
//! is tinted where it stands, as three.js' `MeshBasicMaterial`.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::Pack;

use super::files::SmallsHead;
use super::{Kit, TINTED};
use crate::make::{Blend, Kind, Manner, Pipe, Slot, buffer, group, layout, list, shader, write};
use crate::math::{Mat4, rows};
use crate::scene::COMMON;

/// Of both manners together.
const MOST: usize = 1024;

/// One of them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    /// As [`super::Files::small`] says.
    pub shape: u8,
    pub at: Mat4,
    pub color: [f32; 3],
    /// It only adds light.
    pub light: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Told {
    at: [[f32; 4]; 3],
    color: [f32; 4],
}

struct Mesh {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

pub struct Smalls {
    meshes: Vec<Mesh>,
    solid: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    told: wgpu::Buffer,
    group: wgpu::BindGroup,
    now: Vec<(bool, u8, u32)>,
    runs: Vec<(bool, u8, std::ops::Range<u32>)>,
    row: Vec<Told>,
}

impl Smalls {
    pub fn new(kit: &Kit, files: &Pack<SmallsHead>) -> Smalls {
        let Kit { gpu, frame, samples, .. } = *kit;
        let parts = layout(gpu, "small", &[Slot::Storage]);
        let code = shader(gpu, "small", &[COMMON, include_str!("shaders/small.wgsl")]);
        let pipe = |label, blend, writes_depth, cull| {
            let compare = wgpu::CompareFunction::GreaterEqual;
            let kind = Kind::Own(Manner { blend, cull, writes_depth, compare, lies_on: false });
            let (groups, entries) = (&[frame, &parts], ["small", "flat_light"]);
            Pipe { gpu, label, groups, shader: &code, entries, vertex: Some(TINTED), kind, samples, constants: &[] }
                .build()
        };
        let told = list::<Told>(gpu, "small", MOST);
        let meshes = files.head.shapes.iter().map(|s| {
            let indices: &[u16] = bytemuck::cast_slice(files.bytes(s.indices));
            Mesh {
                corners: buffer(gpu, &s.name, wgpu::BufferUsages::VERTEX, files.floats(s.vertices)),
                indices: buffer(gpu, &s.name, wgpu::BufferUsages::INDEX, &padded(indices)),
                count: indices.len() as u32,
            }
        });
        Smalls {
            meshes: meshes.collect(),
            solid: pipe("small", Blend::Covers, true, Some(wgpu::Face::Back)),
            light: pipe("small light", Blend::Adds, false, None),
            group: group(gpu, "small", &parts, &[told.as_entire_binding()]),
            told,
            now: Vec::with_capacity(MOST),
            runs: Vec::new(),
            row: Vec::with_capacity(MOST),
        }
    }

    pub fn set(&mut self, gpu: &Gpu, all: &[Small]) {
        self.now.clear();
        let fits = |s: &(u32, &Small)| usize::from(s.1.shape) < self.meshes.len();
        self.now.extend((0..).zip(all).filter(fits).take(MOST).map(|(i, s)| (s.light, s.shape, i)));
        self.now.sort_unstable();
        self.row.clear();
        self.runs.clear();
        for run in self.now.chunk_by(|a, b| (a.0, a.1) == (b.0, b.1)) {
            let from = self.row.len() as u32;
            self.row.extend(run.iter().map(|n| {
                let s = &all[n.2 as usize];
                Told { at: rows(&s.at), color: [s.color[0], s.color[1], s.color[2], 1.0] }
            }));
            self.runs.push((run[0].0, run[0].1, from..self.row.len() as u32));
        }
        write(gpu, &self.told, &self.row);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, light: bool) {
        if !self.runs.iter().any(|r| r.0 == light) {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(if light { &self.light } else { &self.solid });
        for (_, shape, which) in self.runs.iter().filter(|r| r.0 == light) {
            let mesh = &self.meshes[usize::from(*shape)];
            pass.set_vertex_buffer(0, mesh.corners.slice(..));
            pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint16);
            pass.draw_indexed(0..mesh.count, 0, which.clone());
        }
    }
}

/// A buffer holds whole fours of bytes.
pub(super) fn padded(indices: &[u16]) -> Vec<u16> {
    let mut all = indices.to_vec();
    all.resize(indices.len().next_multiple_of(2), 0);
    all
}
