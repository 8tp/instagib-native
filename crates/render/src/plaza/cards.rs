//! The cards that turn around somebody in a case battle: a ring of boards that follow it, each with the
//! picture of a thing and a strip in the colour of its tier. What moves fast is smeared along the ring, as
//! by the shutter of a camera, so that nothing flickers.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Pack, Rgb};
use wgpu::BindingResource::{Sampler, TextureView};

use super::Kit;
use super::files::BattleHead;
use crate::make::{Blend, Kind, Manner, Pipe, Slot, buffer, group, layout, list, shader, write};
use crate::math::{Mat4, rows};
use crate::scene::COMMON;

const MOST: usize = 96;
/// Looks at the picture of a card that moves, for its smear.
const TAPS: [u32; 2] = [7, 12];

/// One card. Those of a ring come from the back to the front.
#[derive(Clone, Copy, Debug)]
pub struct Card {
    /// Its middle at the ring, and how it is turned and how large it is beside the others.
    pub at: Mat4,
    /// The page its picture is on, and where: from the top left, and how much of it. None: bare.
    pub page: u8,
    pub picture: Option<[f32; 4]>,
    pub board: Rgb,
    /// How lit it is, 0 to 1.
    pub light: f32,
    pub strip: Rgb,
    pub frame: Rgb,
    /// Metres: how wide a card is, how far it is smeared, and the ring's radius.
    pub wide: f32,
    pub smear: f32,
    pub radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Told {
    at: [[f32; 4]; 3],
    picture: [f32; 4],
    board: [f32; 4],
    strip: [f32; 4],
    frame: [f32; 4],
    /// Wide, smear, and 1 over the radius.
    ring: [f32; 4],
}

pub struct Cards {
    pipe: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    corners: wgpu::Buffer,
    count: u32,
    told: wgpu::Buffer,
    /// By the page.
    groups: Vec<Option<wgpu::BindGroup>>,
    runs: Vec<(u8, std::ops::Range<u32>)>,
}

const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 7 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32],
};

/// The looks at a picture, one after the other: on some cards a loop kept only the first of them.
fn looks(taps: u32) -> String {
    (0..taps).map(|i| format!("    look({i}.0 / {taps}.0, {taps}.0, c, &seen);\n")).collect()
}

/// The shader with so many looks at a picture.
pub(super) fn text(taps: u32) -> String {
    include_str!("shaders/cards.wgsl").replace("    // LOOKS\n", &looks(taps)).replace("TAPS", &format!("{taps}.0"))
}

impl Cards {
    pub fn new(kit: &Kit, files: &Pack<BattleHead>) -> Cards {
        let Kit { gpu, frame, samples, .. } = *kit;
        let parts = layout(gpu, "cards", &[Slot::Storage, Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "cards", &[COMMON, &text(TAPS[usize::from(kit.rich)])]);
        let kind = Kind::Own(Manner {
            blend: Blend::Over,
            cull: Some(wgpu::Face::Back),
            writes_depth: true,
            compare: wgpu::CompareFunction::GreaterEqual,
            lies_on: false,
        });
        let (groups, entries, vertex) = (&[frame, &parts], ["card", "board"], Some(CORNER));
        let pipe = Pipe { gpu, label: "cards", groups, shader: &code, entries, vertex, kind, samples, constants: &[] };
        let card = &files.head.card;
        // (The exporter writes every corner of every triangle.)
        let corners = files.floats(card.vertices);
        Cards {
            pipe: pipe.build(),
            layout: parts,
            smooth: kit.smooth.clone(),
            corners: buffer(gpu, "card", wgpu::BufferUsages::VERTEX, corners),
            count: corners.len() as u32 / 7,
            told: list::<Told>(gpu, "cards", MOST),
            groups: Vec::new(),
            runs: Vec::new(),
        }
    }

    pub fn page(&mut self, gpu: &Gpu, which: usize, view: &wgpu::TextureView) {
        if self.groups.len() <= which {
            self.groups.resize(which + 1, None);
        }
        let parts = [self.told.as_entire_binding(), TextureView(view), Sampler(&self.smooth)];
        self.groups[which] = Some(group(gpu, "cards", &self.layout, &parts));
    }

    pub fn set(&mut self, gpu: &Gpu, all: &[Card]) {
        let all = &all[..all.len().min(MOST)];
        let of = |[r, g, b]: Rgb, w: f32| [r, g, b, w];
        let told = all.iter().map(|c| Told {
            at: rows(&c.at),
            picture: c.picture.unwrap_or([0.0; 4]),
            board: of(c.board, c.light),
            strip: of(c.strip, 0.0),
            frame: of(c.frame, if c.picture.is_some() { 1.0 } else { 0.0 }),
            ring: [c.wide, c.smear, 1.0 / c.radius.max(0.1), 0.0],
        });
        write(gpu, &self.told, &told.collect::<Vec<_>>());
        self.runs.clear();
        let mut at = 0;
        for run in all.chunk_by(|a, b| a.page == b.page) {
            self.runs.push((run[0].page, at..at + run.len() as u32));
            at += run.len() as u32;
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        for (page, which) in &self.runs {
            let Some(Some(group)) = self.groups.get(usize::from(*page)) else { continue };
            pass.set_bind_group(1, group, &[]);
            pass.set_pipeline(&self.pipe);
            pass.set_vertex_buffer(0, self.corners.slice(..));
            pass.draw(0..self.count, which.clone());
        }
    }
}
