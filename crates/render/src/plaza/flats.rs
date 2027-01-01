//! Flat pictures in the world: digits, boards, names, cards, stars and glows. Whoever has them says where each
//! corner is. They come from one sheet that is always the same, and from the pages the game paints.

use aim_gpu::Gpu;
use wgpu::BindingResource::{Sampler, TextureView};

use super::Kit;
use crate::boards::Corner;
use crate::make::{Blend, Kind, Manner, Pipe, Slot, buffer, group, layout, shader, write};
use crate::scene::COMMON;

/// Corners, of all manners together.
const MOST: usize = 12 * 1024;

/// Where its picture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sheet {
    /// The machines' digits and pictures.
    Corner,
    /// A page the game paints: see [`super::Plaza::paint`]. A corner without a place in it is its colour
    /// alone.
    Page(u8),
}

/// What it does to what is behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// Cut out with sharp edges, and solid.
    Cut,
    /// It lets through what its picture does.
    Veil,
    /// It only adds light: a round glow, from the middle of its place in the sheet (0 to 1) outwards.
    Glow,
    /// Its colour alone, added.
    Light,
    /// As a veil, over everything that is there.
    Over,
}

/// Three corners are a triangle, seen from both sides.
#[derive(Clone, Copy, Debug)]
pub struct Flat {
    pub sheet: Sheet,
    pub how: How,
    /// Those with a lower one come first.
    pub order: u8,
    pub corners: [Corner; 3],
}

const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 9 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x2],
};

type Run = (How, Sheet, std::ops::Range<u32>);

pub struct Flats {
    /// By [`How`].
    pipes: [wgpu::RenderPipeline; 5],
    layout: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    corner: wgpu::BindGroup,
    pages: Vec<Option<wgpu::BindGroup>>,
    corners: wgpu::Buffer,
    now: Vec<Corner>,
    order: Vec<(u8, How, Sheet, u32)>,
    runs: Vec<Run>,
}

impl Flats {
    pub fn new(kit: &Kit, corner: &wgpu::TextureView) -> Flats {
        let Kit { gpu, frame, samples, .. } = *kit;
        let parts = layout(gpu, "flats", &[Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "flats", &[COMMON, include_str!("shaders/flats.wgsl")]);
        let pipe = |label, entry, blend, writes_depth, compare| {
            let kind = Kind::Own(Manner { blend, cull: None, writes_depth, compare, lies_on: false });
            let (groups, entries) = (&[frame, &parts], ["corner", entry]);
            Pipe { gpu, label, groups, shader: &code, entries, vertex: Some(CORNER), kind, samples, constants: &[] }
                .build()
        };
        use wgpu::CompareFunction::{Always, GreaterEqual};
        let bind = |view: &wgpu::TextureView| group(gpu, "flats", &parts, &[TextureView(view), Sampler(&kit.smooth)]);
        Flats {
            pipes: [
                pipe("flats cut", "cut", Blend::OverAlpha, true, GreaterEqual),
                pipe("flats", "veil", Blend::OverAlpha, false, GreaterEqual),
                pipe("flats' glow", "glow", Blend::Adds, false, GreaterEqual),
                pipe("flats of light", "light", Blend::Adds, false, GreaterEqual),
                pipe("flats over all", "veil", Blend::OverAlpha, false, Always),
            ],
            corner: bind(corner),
            pages: Vec::new(),
            smooth: kit.smooth.clone(),
            layout: parts,
            corners: buffer(
                gpu,
                "flats",
                wgpu::BufferUsages::VERTEX,
                &[<Corner as bytemuck::Zeroable>::zeroed(); MOST],
            ),
            now: Vec::with_capacity(MOST),
            order: Vec::new(),
            runs: Vec::new(),
        }
    }

    pub fn page(&mut self, gpu: &Gpu, which: usize, view: &wgpu::TextureView) {
        if self.pages.len() <= which {
            self.pages.resize(which + 1, None);
        }
        self.pages[which] = Some(group(gpu, "flats", &self.layout, &[TextureView(view), Sampler(&self.smooth)]));
    }

    fn sheet(&self, which: Sheet) -> Option<&wgpu::BindGroup> {
        match which {
            Sheet::Corner => Some(&self.corner),
            Sheet::Page(n) => self.pages.get(usize::from(n))?.as_ref(),
        }
    }

    pub fn set(&mut self, gpu: &Gpu, all: &[Flat]) {
        self.order.clear();
        let some = (0..).zip(all).take(MOST / 3);
        self.order.extend(some.map(|(i, f)| (if f.how == How::Cut { 0 } else { f.order.max(1) }, f.how, f.sheet, i)));
        // In their order; those of one order by what they are drawn with, and then as they came.
        self.order.sort_unstable();
        self.now.clear();
        self.runs.clear();
        for run in self.order.chunk_by(|a, b| (a.1, a.2) == (b.1, b.2)) {
            let from = self.now.len() as u32;
            self.now.extend(run.iter().flat_map(|o| all[o.3 as usize].corners));
            self.runs.push((run[0].1, run[0].2, from..self.now.len() as u32));
        }
        write(gpu, &self.corners, &self.now);
    }

    /// `solid`: those that are cut out. The others after everything solid.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, solid: bool) {
        for (how, sheet, which) in self.runs.iter().filter(|r| (r.0 == How::Cut) == solid) {
            // What is on a page waits until that is painted.
            let Some(sheet) = self.sheet(*sheet) else { continue };
            pass.set_bind_group(1, sheet, &[]);
            pass.set_pipeline(&self.pipes[*how as usize]);
            pass.set_vertex_buffer(0, self.corners.slice(..));
            pass.draw(which.clone(), 0..1);
        }
    }
}
