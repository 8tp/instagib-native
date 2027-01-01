//! Shots. All of a beam is made on the graphics card from a few numbers, so it costs nothing here.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};

use crate::make::{Kind, Pipe, Slot, group, layout, list, shader, write};
use crate::scene::COMMON;

#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub age: f32,
    pub core: [f32; 3],
    pub glow: [f32; 3],
    pub ours: bool,
    /// Seconds, see [`Beam::lasts`].
    pub life: f32,
    /// 0 to 1, a different one for each.
    pub seed: f32,
}

impl Beam {
    pub fn lasts(ours: bool, calm: bool) -> f32 {
        match (ours, calm) {
            (true, false) => 1.05,
            (true, true) => 0.68,
            (false, _) => 0.85,
        }
    }
}

const MOST: usize = 16;
const CORE: u32 = 44 * 6;
/// As in the shader.
const STEP: f32 = 0.055;
const WOUND_FROM: f32 = 0.3;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers([[f32; 4]; 4]);

pub struct Rails {
    core: wgpu::RenderPipeline,
    curl: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    beams: wgpu::Buffer,
    now: Vec<Numbers>,
    /// How many corners the strip round each has.
    long: Vec<u32>,
}

impl Rails {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> Rails {
        let parts = layout(gpu, "rails", &[Slot::Storage]);
        let code = shader(gpu, "rails", &[COMMON, include_str!("shaders/beams.wgsl")]);
        let pipe = |label, entries| {
            let groups = &[frame, &parts];
            let kind = Kind::Cover;
            Pipe { gpu, label, groups, shader: &code, entries, vertex: None, kind, samples, constants: &[] }.build()
        };
        let beams = list::<Numbers>(gpu, "beams", MOST);
        Rails {
            core: pipe("rail core", ["core_vertex", "core_fragment"]),
            curl: pipe("rail curls", ["curl_vertex", "curl_fragment"]),
            group: group(gpu, "rails", &parts, &[beams.as_entire_binding()]),
            beams,
            now: Vec::with_capacity(MOST),
            long: Vec::with_capacity(MOST),
        }
    }

    pub fn set(&mut self, gpu: &Gpu, beams: &[Beam]) {
        self.now.clear();
        self.long.clear();
        let with = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        // The newest, when there are too many.
        for b in beams.iter().rev().take(MOST) {
            let far = (0..3).map(|i| (b.to[i] - b.from[i]).powi(2)).sum::<f32>().sqrt();
            let ours = f32::from(u8::from(b.ours));
            self.now.push(Numbers([with(b.from, b.age), with(b.to, b.life), with(b.core, ours), with(b.glow, b.seed)]));
            self.long.push((((far - WOUND_FROM).max(0.0) / STEP).ceil() as u32).min(3200) * 6);
        }
        write(gpu, &self.beams, &self.now);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.now.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(&self.curl);
        for (i, long) in (0..).zip(&self.long) {
            pass.draw(0..*long, i..i + 1);
        }
        pass.set_pipeline(&self.core);
        pass.draw(0..CORE, 0..self.now.len() as u32);
    }
}
