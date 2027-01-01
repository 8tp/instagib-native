//! The cases of a battle: whole, rattling, and in pieces, each of which goes its own way.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::Pack;

use super::Kit;
use super::files::BattleHead;
use crate::make::{Kind, Pipe, Slot, buffer, group, layout, list, shader, write};
use crate::math::{Mat4, rows};
use crate::scene::COMMON;

/// Cases at a time: two of each of three battles, and what is left of those before.
const MOST: usize = 12;
const PAINTS: usize = 6;
/// As the shader has it: what it is made of comes in the web game's order, body and trim first.
const GIVEN: usize = 2;

/// Where its pieces are, as [`super::Files::pieces`] lists them.
#[derive(Clone, Debug)]
pub struct Crate {
    /// Of [`super::Files::kinds`].
    pub kind: u8,
    pub pieces: Vec<Mat4>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Look {
    /// w: how rough each is.
    paints: [[f32; 4]; PAINTS],
    metal: [[f32; 4]; PAINTS],
}

pub struct Crates {
    solid: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
    pieces: usize,
    kinds: usize,
    places: wgpu::Buffer,
    which: wgpu::Buffer,
    group: wgpu::BindGroup,
    now: u32,
    row: Vec<[[f32; 4]; 3]>,
}

const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 8 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
};

impl Crates {
    pub fn new(kit: &Kit, files: &Pack<BattleHead>) -> Crates {
        let Kit { gpu, frame, samples, .. } = *kit;
        let head = &files.head.shape;
        let parts = layout(gpu, "crates", &[Slot::Storage, Slot::Storage, Slot::Storage]);
        let code = shader(gpu, "crates", &[COMMON, include_str!("shaders/crates.wgsl")]);
        let pipe = |kind, entries, samples| {
            let (groups, vertex) = (&[frame, &parts], Some(CORNER));
            Pipe { gpu, label: "crates", groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let count = head.pieces.len();
        let places = list::<[[f32; 4]; 3]>(gpu, "crates", MOST * count);
        let which = list::<[u32; 2]>(gpu, "crates' kinds", MOST);
        let looks = head.kinds.iter().map(|k| {
            let own = [k.body, k.trim];
            let paint = |i: usize| {
                let p = &head.paints[i.min(head.paints.len() - 1)];
                let [r, g, b] = if i < GIVEN { own[i] } else { p.color };
                ([r, g, b, p.rough], [p.metal, 0.0, 0.0, 0.0])
            };
            Look { paints: std::array::from_fn(|i| paint(i).0), metal: std::array::from_fn(|i| paint(i).1) }
        });
        let looks: Vec<Look> = looks.collect();
        let looks = buffer(gpu, "crates' looks", wgpu::BufferUsages::STORAGE, &looks);
        let indices: &[u16] = bytemuck::cast_slice(files.bytes(head.indices));
        Crates {
            solid: pipe(Kind::Solid, ["piece", "painted"], samples),
            shadow: pipe(Kind::Shadow, ["piece_shadow", ""], 1),
            corners: buffer(gpu, "crate", wgpu::BufferUsages::VERTEX, files.floats(head.vertices)),
            indices: buffer(gpu, "crate", wgpu::BufferUsages::INDEX, &super::small::padded(indices)),
            count: indices.len() as u32,
            pieces: count,
            kinds: head.kinds.len(),
            group: group(
                gpu,
                "crates",
                &parts,
                &[places.as_entire_binding(), which.as_entire_binding(), looks.as_entire_binding()],
            ),
            places,
            which,
            now: 0,
            row: Vec::with_capacity(MOST * count),
        }
    }

    pub fn set(&mut self, gpu: &Gpu, all: &[Crate]) {
        let whole = |c: &&Crate| c.pieces.len() == self.pieces && usize::from(c.kind) < self.kinds;
        self.row.clear();
        let mut which = Vec::new();
        for c in all.iter().filter(whole).take(MOST) {
            which.push([self.row.len() as u32, u32::from(c.kind)]);
            self.row.extend(c.pieces.iter().map(rows));
        }
        self.now = which.len() as u32;
        write(gpu, &self.places, &self.row);
        write(gpu, &self.which, &which);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, shadow: bool) {
        if self.now == 0 {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(if shadow { &self.shadow } else { &self.solid });
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.draw_indexed(0..self.count, 0, 0..self.now);
    }
}
