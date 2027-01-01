//! From light to a picture.

use aim_gpu::Gpu;

use crate::make::{LIGHT, shader, target, uniform};

/// How strongly each size of the glow counts, small to large. Each is twice as wide as the one
/// before; together they are what three's bloom does at radius 0.35, whose five are as wide as
/// 4, 14, 39, 102 and 252 points: closer than 1 in 20 to it from 10 points off to 500.
const WEIGHTS: [f64; 8] = [0.0481, 0.7552, 0.1174, 0.6502, 0.2417, 0.5101, 0.3439, LAST];
const LAST: f64 = 0.3061;
/// Three's bloom counts three times what one asks of it, and the game asks for a half.
const STRENGTH: f32 = 3.0 * 0.5 * LAST as f32;

pub struct Post {
    resolve: wgpu::RenderPipeline,
    bright: wgpu::ComputePipeline,
    down: wgpu::ComputePipeline,
    up: wgpu::ComputePipeline,
    finish: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    numbers: wgpu::Buffer,
    /// How much each size counts beside the next larger one.
    weights: Vec<wgpu::Buffer>,
}

/// One step of the glow: what it reads and writes, and how many squares of 8 points that is.
struct Step {
    group: wgpu::BindGroup,
    squares: [u32; 2],
}

/// The pictures between, which are as large as the window.
pub struct PostTargets {
    scene: wgpu::TextureView,
    resolve: wgpu::BindGroup,
    bright: Step,
    /// Smaller and smaller, and back.
    down: Vec<Step>,
    up: Vec<Step>,
    finish: wgpu::BindGroup,
}

impl Post {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, samples: u32) -> Post {
        // A picture with one sample a pixel is of another type, and read with the same words.
        let text = include_str!("shaders/post.wgsl");
        let plain = text.replace("texture_multisampled_2d", "texture_2d");
        let text = if samples > 1 { text } else { &plain };
        let code = shader(gpu, "post", &[include_str!("shaders/film.wgsl"), text]);
        let pipe = |label, format| {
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
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let step = |label| {
            gpu.device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &code,
                entry_point: Some(label),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Post {
            resolve: pipe("resolve", LIGHT),
            bright: step("bright"),
            down: step("down"),
            up: step("up"),
            finish: pipe("finish", format),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("post"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            numbers: uniform(gpu, "post", &[0.0f32; 8]),
            weights: WEIGHTS
                .iter()
                .map(|w| {
                    uniform(
                        gpu,
                        "glow",
                        &std::array::from_fn::<f32, 8, _>(|i| (w / LAST) as f32 * f32::from(u8::from(i == 0))),
                    )
                })
                .collect(),
        }
    }

    pub fn targets(&self, gpu: &Gpu, size: (u32, u32), samples: &wgpu::TextureView) -> PostTargets {
        let scene = target(gpu, "scene", size, LIGHT, 1);
        let sizes: Vec<_> = (1..=WEIGHTS.len()).map(|i| [size.0 >> i, size.1 >> i].map(|v| v.max(1))).collect();
        let shrunk: Vec<_> = sizes.iter().map(|s| written(gpu, *s)).collect();
        // On the way back. The smallest is where that begins.
        let spread: Vec<_> = sizes[..sizes.len() - 1].iter().map(|s| written(gpu, *s)).collect();
        let bind = |layout: wgpu::BindGroupLayout, entries: &[(u32, wgpu::BindingResource)]| {
            let entries: Vec<_> = entries
                .iter()
                .map(|(binding, r)| wgpu::BindGroupEntry { binding: *binding, resource: r.clone() })
                .collect();
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post"),
                layout: &layout,
                entries: &entries,
            })
        };
        let view = wgpu::BindingResource::TextureView;
        let sampler = wgpu::BindingResource::Sampler(&self.sampler);
        let step = |pipeline: &wgpu::ComputePipeline, from, to, size: [u32; 2], more: &[_]| {
            let entries = [&[(0, view(from)), (1, sampler.clone()), (4, view(to))], more].concat();
            Step { group: bind(pipeline.get_bind_group_layout(0), &entries), squares: size.map(|v| v.div_ceil(8)) }
        };
        let last = shrunk.len() - 1;
        let up = |i: usize| {
            let from = if i + 1 == last { &shrunk[last] } else { &spread[i + 1] };
            let more = [(2, self.weights[i].as_entire_binding()), (3, view(&shrunk[i]))];
            step(&self.up, from, &spread[i], sizes[i], &more)
        };
        let finish =
            [(0, view(&scene)), (1, sampler.clone()), (2, self.numbers.as_entire_binding()), (3, view(&spread[0]))];
        PostTargets {
            resolve: bind(self.resolve.get_bind_group_layout(0), &[(0, view(samples))]),
            bright: step(&self.bright, &scene, &shrunk[0], sizes[0], &[]),
            down: (0..last).map(|i| step(&self.down, &shrunk[i], &shrunk[i + 1], sizes[i + 1], &[])).collect(),
            up: (0..last).rev().map(up).collect(),
            finish: bind(self.finish.get_bind_group_layout(0), &finish),
            scene,
        }
    }

    /// `glow` is how much of it, 0 for none. `scaled`: the window has more or fewer pixels than the
    /// picture.
    pub fn set(&self, gpu: &Gpu, exposure: f32, glow: f32, [corners, scaled]: [bool; 2], frame: u32) {
        let [corners, scaled] = [corners, scaled].map(|b| f32::from(u8::from(b)));
        let numbers = [exposure, STRENGTH * glow, corners, (frame % 64) as f32, scaled, 0.0, 0.0, 0.0];
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
    }

    /// What is drawn so far, as one picture of light: [`PostTargets::light`].
    pub fn resolve(&self, encoder: &mut wgpu::CommandEncoder, t: &PostTargets) {
        over(encoder, &self.resolve, &t.resolve, &t.scene);
    }

    /// After [`Post::resolve`].
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, t: &PostTargets, glow: bool, to: &wgpu::TextureView) {
        if glow {
            let mut pass =
                encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("glow"), ..Default::default() });
            let all = [(&self.bright, std::slice::from_ref(&t.bright)), (&self.down, &t.down), (&self.up, &t.up)];
            for (pipeline, steps) in all {
                pass.set_pipeline(pipeline);
                for step in steps {
                    pass.set_bind_group(0, &step.group, &[]);
                    pass.dispatch_workgroups(step.squares[0], step.squares[1], 1);
                }
            }
        }
        over(encoder, &self.finish, &t.finish, to);
    }
}

impl PostTargets {
    pub fn light(&self) -> &wgpu::TextureView {
        &self.scene
    }
}

fn over(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    to: &wgpu::TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("post"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: to,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

/// Something a compute step writes, and the next one reads.
fn written(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("glow"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: LIGHT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}
