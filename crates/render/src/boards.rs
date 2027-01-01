//! Signs, pointers and the like: flat pictures and plain shapes that stand in the world and take no light,
//! as three.js' `MeshBasicMaterial`. Whoever has them says where each corner is; the pictures lie side by
//! side on a sheet of theirs.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use wgpu::BindingResource::{Sampler, TextureView};

use crate::make::{Blend, Kind, Manner, Pipe, Slot, buffer, group, layout, shader, write};
use crate::math::V3;
use crate::scene::COMMON;

/// Three of them are a triangle, seen from both sides.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub at: V3,
    /// Linear light, and how much is there.
    pub color: [f32; 4],
    /// On the sheet, 0 to 1. Below 0: only the colour.
    pub uv: [f32; 2],
}

impl Corner {
    pub const PLAIN: [f32; 2] = [-1.0; 2];
}

const MOST: usize = 4096;

pub struct Boards {
    solid: wgpu::RenderPipeline,
    veil: wgpu::RenderPipeline,
    parts: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    sheet: Option<wgpu::BindGroup>,
    corners: wgpu::Buffer,
    now: Vec<Corner>,
    /// So many of them are solid; the others let something through, and come after.
    solids: u32,
}

const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 9 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x2],
};

impl Boards {
    pub(crate) fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> Boards {
        let parts = layout(gpu, "boards", &[Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "boards", &[COMMON, include_str!("shaders/boards.wgsl")]);
        let pipe = |label, blend, writes_depth| {
            let compare = wgpu::CompareFunction::GreaterEqual;
            let kind = Kind::Own(Manner { blend, cull: None, writes_depth, compare, lies_on: false });
            let (groups, entries) = (&[frame, &parts], ["corner", "flat_light"]);
            Pipe { gpu, label, groups, shader: &code, entries, vertex: Some(CORNER), kind, samples, constants: &[] }
                .build()
        };
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("boards"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        Boards {
            solid: pipe("boards", Blend::Covers, true),
            veil: pipe("veils", Blend::OverAlpha, false),
            parts,
            smooth,
            sheet: None,
            corners: buffer(gpu, "boards", wgpu::BufferUsages::VERTEX, &[Corner::zeroed(); MOST]),
            now: Vec::with_capacity(MOST),
            solids: 0,
        }
    }

    /// The pictures, until there are others. Read as sRGB.
    pub fn sheet(&mut self, gpu: &Gpu, view: &wgpu::TextureView) {
        self.sheet = Some(group(gpu, "boards", &self.parts, &[TextureView(view), Sampler(&self.smooth)]));
    }

    /// All there is, in every frame or whenever it changes. Without a sheet nothing is drawn.
    pub fn set(&mut self, gpu: &Gpu, solid: &[Corner], veil: &[Corner]) {
        self.now.clear();
        self.now.extend(solid.iter().take(MOST));
        self.solids = self.now.len() as u32;
        self.now.extend(veil.iter().take(MOST - self.now.len()));
        if !self.now.is_empty() {
            write(gpu, &self.corners, &self.now);
        }
    }

    fn part(&self, pass: &mut wgpu::RenderPass, pipe: &wgpu::RenderPipeline, which: std::ops::Range<u32>) {
        let Some(sheet) = self.sheet.as_ref().filter(|_| !which.is_empty()) else { return };
        pass.set_bind_group(1, sheet, &[]);
        pass.set_pipeline(pipe);
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(which, 0..1);
    }

    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass) {
        self.part(pass, &self.solid, 0..self.solids);
    }

    /// After everything solid.
    pub(crate) fn draw_veils(&self, pass: &mut wgpu::RenderPass) {
        self.part(pass, &self.veil, self.solids..self.now.len() as u32);
    }
}
