//! What an intro is seen through (`game/intros/lens.ts`): what is far away is drawn on its own, half as
//! large, and goes soft in one step; the robot and what is near it are drawn sharp in front. Then the glow
//! of what is really bright, and the colours.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::Rgb;

use super::glow::{Glow, Halo, STRENGTH};
use super::scenery::Canvas;
use super::script::Grade;
use crate::frame::with;
use crate::make::{Blend, Kind, LIGHT, Manner, Pipe, Slot, group, layout, shader, target, uniform};

pub const TEXT: &str = include_str!("../shaders/intro_lens.wgsl");
/// Of the two discs, in shares of the first, and how they are turned.
const DISCS: [[f32; 2]; 2] = [[1.0, 0.0], [0.32, 1.7]];
/// How often what the floor mirrors is halved: it is never softer than that.
const SOFTER: u32 = 5;
/// The grain begins again after so many pictures.
const GRAINS: u32 = 97;

/// `Look` in intro_lens.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Look {
    film: [f32; 4],
    shadows: [f32; 4],
    lights: [f32; 4],
    flash: [f32; 4],
    glow: [f32; 4],
}

/// What changes while it plays.
#[derive(Clone, Copy, Debug)]
pub struct Film {
    pub grade: Grade,
    pub flash: Rgb,
    pub fade: f32,
    pub ink: bool,
    pub blur: f32,
    pub low: bool,
}

pub struct Lens {
    parts: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    disc: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    /// The same into a picture with several samples, before the rest of it.
    behind: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    look: wgpu::Buffer,
    discs: [wgpu::Buffer; 2],
    glow: Glow,
    samples: u32,
    count: u32,
}

/// The pictures between, for one size of window.
pub struct Plates {
    pub size: (u32, u32),
    pub front: Canvas,
    pub back: Canvas,
    pub wet: Canvas,
    /// Of `wet`: all of it, and each of its sizes.
    pub mirror: wgpu::TextureView,
    levels: Vec<(wgpu::TextureView, wgpu::BindGroup)>,
    /// From the picture of what is far away into another, and back.
    there: (wgpu::TextureView, wgpu::BindGroup),
    here: wgpu::BindGroup,
    soft: wgpu::BindGroup,
    halo: Halo,
    finish: wgpu::BindGroup,
}

/// A picture with its smaller copies: all of it, and each of them.
fn mirrors(gpu: &Gpu, (width, height): (u32, u32)) -> (wgpu::TextureView, Vec<wgpu::TextureView>) {
    let count = SOFTER.min(32 - width.max(height).leading_zeros());
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("intro mirror"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: count,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: LIGHT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let level = |i| {
        let about = wgpu::TextureViewDescriptor { base_mip_level: i, mip_level_count: Some(1), ..Default::default() };
        texture.create_view(&about)
    };
    (texture.create_view(&Default::default()), (0..count).map(level).collect())
}

fn flat(
    gpu: &Gpu,
    parts: &wgpu::BindGroupLayout,
    code: &wgpu::ShaderModule,
    entry: &str,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("intro lens"),
        bind_group_layouts: &[Some(parts)],
        immediate_size: 0,
    });
    gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("intro lens"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: code,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: code,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

impl Lens {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, samples: u32) -> Lens {
        let parts = layout(gpu, "intro lens", &[Slot::Texture, Slot::Sampler, Slot::Uniform, Slot::Texture]);
        let code = shader(gpu, "intro lens", &[TEXT]);
        let over = Kind::Own(Manner {
            blend: Blend::Covers,
            cull: None,
            writes_depth: false,
            compare: wgpu::CompareFunction::Always,
            lies_on: false,
        });
        let behind = Pipe {
            gpu,
            label: "intro back",
            groups: &[&parts],
            shader: &code,
            entries: ["vertex", "copy"],
            vertex: None,
            kind: over,
            samples,
            constants: &[],
        };
        Lens {
            disc: flat(gpu, &parts, &code, "disc", LIGHT),
            copy: flat(gpu, &parts, &code, "copy", LIGHT),
            behind: behind.build(),
            finish: flat(gpu, &parts, &code, "finish", format),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("intro lens"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            // (A buffer holds at least as much as the shader's largest.)
            look: uniform(gpu, "intro look", &Look::zeroed()),
            discs: [(); 2].map(|()| uniform(gpu, "intro blur", &Look::zeroed())),
            glow: Glow::new(gpu),
            parts,
            samples,
            count: 0,
        }
    }

    pub fn plates(&self, gpu: &Gpu, size: (u32, u32)) -> Plates {
        let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        let light = target(gpu, "intro", size, LIGHT, 1);
        let far = target(gpu, "intro back", half, LIGHT, 1);
        let soft = target(gpu, "intro back", half, LIGHT, 1);
        let (mirror, levels) = mirrors(gpu, half);
        let halo = self.glow.fit(gpu, size, &light);
        let bind = |from: &wgpu::TextureView, numbers: &wgpu::Buffer, glow: &wgpu::TextureView| {
            use wgpu::BindingResource::{Sampler, TextureView};
            let all = [TextureView(from), Sampler(&self.sampler), numbers.as_entire_binding(), TextureView(glow)];
            group(gpu, "intro lens", &self.parts, &all)
        };
        let first = levels[0].clone();
        let smaller = levels.windows(2).map(|w| (w[1].clone(), bind(&w[0], &self.look, &w[0]))).collect();
        Plates {
            size,
            finish: bind(&light, &self.look, &halo.view),
            front: Canvas::new(gpu, light, size, self.samples),
            there: (soft.clone(), bind(&far, &self.discs[0], &far)),
            here: bind(&soft, &self.discs[1], &soft),
            soft: bind(&far, &self.look, &far),
            back: Canvas::new(gpu, far, half, self.samples),
            wet: Canvas::new(gpu, first, half, self.samples),
            mirror,
            levels: smaller,
            halo,
        }
    }

    pub fn set(&mut self, gpu: &Gpu, size: (u32, u32), film: &Film) {
        self.count = (self.count + 1) % GRAINS;
        let g = &film.grade;
        let glow = if film.low { 0.0 } else { g.bloom * STRENGTH };
        let look = Look {
            film: [g.exposure, g.contrast, g.sat, g.corners],
            shadows: with(g.shadows, film.fade),
            lights: with(g.lights, self.count as f32),
            flash: with(film.flash, f32::from(u8::from(film.ink && !film.low))),
            glow: [glow, 0.0, 0.0, 0.0],
        };
        gpu.queue.write_buffer(&self.look, 0, bytemuck::bytes_of(&look));
        for (to, [k, turn]) in self.discs.iter().zip(DISCS) {
            let high = film.blur * k;
            let way = [high * size.1 as f32 / size.0 as f32, high, turn, 0.0];
            gpu.queue.write_buffer(to, 0, bytemuck::bytes_of(&way));
        }
    }

    fn over(
        encoder: &mut wgpu::CommandEncoder,
        pipe: &wgpu::RenderPipeline,
        from: &wgpu::BindGroup,
        to: &wgpu::TextureView,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("intro lens"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, from, &[]);
        pass.draw(0..3, 0..1);
    }

    /// What is far away goes soft.
    pub fn soften(&self, encoder: &mut wgpu::CommandEncoder, p: &Plates) {
        Self::over(encoder, &self.disc, &p.there.1, &p.there.0);
        Self::over(encoder, &self.disc, &p.here, &p.back.light);
    }

    /// The smaller sizes of what the floor mirrors.
    pub fn shrink(&self, encoder: &mut wgpu::CommandEncoder, p: &Plates) {
        for (to, from) in &p.levels {
            Self::over(encoder, &self.copy, from, to);
        }
    }

    /// Into the picture that begins: what is far away.
    pub fn lay(&self, pass: &mut wgpu::RenderPass, p: &Plates) {
        pass.set_pipeline(&self.behind);
        pass.set_bind_group(0, &p.soft, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn finish(&self, encoder: &mut wgpu::CommandEncoder, p: &Plates, film: &Film, to: &wgpu::TextureView) {
        if film.grade.bloom > 0.0 && !film.low {
            self.glow.draw(encoder, &p.halo);
        }
        Self::over(encoder, &self.finish, &p.finish, to);
    }
}
