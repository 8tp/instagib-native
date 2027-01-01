//! From light to a picture.

use aim_gpu::Gpu;

use crate::make::{LIGHT, shader, target, uniform};

/// How strongly each size of the glow counts, small to large, as three's bloom does it at radius
/// 0.35. Each is laid over the next larger one, so they are relative to the last.
const WEIGHTS: [f64; 5] = [0.72 / 0.48, 0.66 / 0.48, 0.6 / 0.48, 0.54 / 0.48, 1.0];
const STRENGTH: f32 = 0.5 * 0.48;

pub struct Post {
    resolve: wgpu::RenderPipeline,
    bright: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    numbers: wgpu::Buffer,
}

/// The pictures between, which are as large as the window.
pub struct PostTargets {
    scene: wgpu::TextureView,
    glow: Vec<wgpu::TextureView>,
    resolve: wgpu::BindGroup,
    bright: wgpu::BindGroup,
    down: Vec<wgpu::BindGroup>,
    up: Vec<wgpu::BindGroup>,
    finish: wgpu::BindGroup,
}

impl Post {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, samples: u32) -> Post {
        // A picture with one sample a pixel is of another type, and read with the same words.
        let text = include_str!("shaders/post.wgsl");
        let plain = text.replace("texture_multisampled_2d", "texture_2d");
        let code = shader(gpu, "post", &[if samples > 1 { text } else { &plain }]);
        let pipe = |label, format, blend| {
            let constants: &[(&str, f64)] = if label == "resolve" { &[("SAMPLES", f64::from(samples))] } else { &[] };
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &code,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &code,
                    entry_point: Some(label),
                    compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let over = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::Constant,
            operation: wgpu::BlendOperation::Add,
        };
        Post {
            resolve: pipe("resolve", LIGHT, None),
            bright: pipe("bright", LIGHT, None),
            down: pipe("down", LIGHT, None),
            up: pipe("up", LIGHT, Some(wgpu::BlendState { color: over, alpha: over })),
            finish: pipe("finish", format, None),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("post"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            numbers: uniform(gpu, "post", &[0.0f32; 4]),
        }
    }

    pub fn targets(&self, gpu: &Gpu, size: (u32, u32), samples: &wgpu::TextureView) -> PostTargets {
        let scene = target(gpu, "scene", size, LIGHT, 1);
        let glow: Vec<_> =
            (1..=WEIGHTS.len()).map(|i| target(gpu, "glow", (size.0 >> i, size.1 >> i), LIGHT, 1)).collect();
        let bind = |pipeline: &wgpu::RenderPipeline, entries: &[(u32, wgpu::BindingResource)]| {
            let entries: Vec<_> = entries
                .iter()
                .map(|(binding, r)| wgpu::BindGroupEntry { binding: *binding, resource: r.clone() })
                .collect();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        let view = wgpu::BindingResource::TextureView;
        let sampler = wgpu::BindingResource::Sampler(&self.sampler);
        let read = |pipeline, from| bind(pipeline, &[(0, view(from)), (1, sampler.clone())]);
        let finish =
            [(0, view(&scene)), (1, sampler.clone()), (2, self.numbers.as_entire_binding()), (3, view(&glow[0]))];
        PostTargets {
            resolve: bind(&self.resolve, &[(0, view(samples))]),
            bright: read(&self.bright, &scene),
            down: glow[..glow.len() - 1].iter().map(|g| read(&self.down, g)).collect(),
            up: glow[1..].iter().map(|g| read(&self.up, g)).collect(),
            finish: bind(&self.finish, &finish),
            scene,
            glow,
        }
    }

    pub fn set(&self, gpu: &Gpu, exposure: f32, glow: bool, corners: bool, frame: u32) {
        let on = |v: bool| f32::from(u8::from(v));
        let numbers = [exposure, STRENGTH * on(glow), on(corners), (frame % 64) as f32];
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, t: &PostTargets, glow: bool, to: &wgpu::TextureView) {
        let mut step =
            |pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, to: &wgpu::TextureView, over: Option<f64>| {
                let load = if over.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(wgpu::Color::BLACK) };
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("post"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: to,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                if let Some(k) = over {
                    pass.set_blend_constant(wgpu::Color { r: k, g: k, b: k, a: k });
                }
                pass.draw(0..3, 0..1);
            };
        step(&self.resolve, &t.resolve, &t.scene, None);
        if glow {
            step(&self.bright, &t.bright, &t.glow[0], None);
            for (from, to) in t.down.iter().zip(&t.glow[1..]) {
                step(&self.down, from, to, None);
            }
            for i in (0..t.up.len()).rev() {
                step(&self.up, &t.up[i], &t.glow[i], Some(WEIGHTS[i]));
            }
        }
        step(&self.finish, &t.finish, to, None);
    }
}
