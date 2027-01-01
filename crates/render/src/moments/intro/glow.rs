//! The glow of an intro: made as the match's is (`post.rs`), from darker lights on and wider.

use aim_gpu::Gpu;

use crate::make::{LIGHT, shader, uniform};

/// `WEIGHTS` in `post.rs`, which are three's bloom at radius 0.35, for radius 0.55: each times the
/// ratio of three's own weights at these two, by how wide it is.
const WEIGHTS: [f64; 8] = [0.0374, 0.5874, 0.0979, 0.5817, 0.236, 0.549, 0.4108, LAST];
const LAST: f64 = 0.4081;
/// For one of what three's bloom calls its strength. (Measured beside the web's pictures: with 0.93 twenty
/// moments of four intros are as bright as theirs.)
pub const STRENGTH: f32 = 0.93 * 3.0 * LAST as f32;
/// From where on something glows, and from where on all of it does (`lens.ts`). Each point of what glows is
/// one of four here, so that the finest spark counts.
const OTHERWISE: [[&str; 2]; 2] = [
    ["smoothstep(1.5, 2.5", "smoothstep(1.15, 2.15"],
    ["let c = smaller(middle(at));", "let c = tap(middle(at), 0.0, 0.0);"],
];

pub struct Glow {
    bright: wgpu::ComputePipeline,
    down: wgpu::ComputePipeline,
    up: wgpu::ComputePipeline,
    sampler: wgpu::Sampler,
    weights: Vec<wgpu::Buffer>,
}

struct Step {
    group: wgpu::BindGroup,
    squares: [u32; 2],
}

/// For one size of picture. In `steps` the first is how it begins, then it grows smaller and wide again.
pub struct Halo {
    steps: Vec<Step>,
    sizes: usize,
    pub view: wgpu::TextureView,
}

impl Glow {
    pub fn new(gpu: &Gpu) -> Glow {
        let text = text();
        let code = shader(gpu, "intro glow", &[&text]);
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
        let weight = |w: &f64| uniform(gpu, "glow", &[(w / LAST) as f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        Glow {
            bright: step("bright"),
            down: step("down"),
            up: step("up"),
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("intro glow"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            weights: WEIGHTS.iter().map(weight).collect(),
        }
    }

    pub fn fit(&self, gpu: &Gpu, size: (u32, u32), light: &wgpu::TextureView) -> Halo {
        let view = wgpu::BindingResource::TextureView;
        let sizes: Vec<_> = (1..=WEIGHTS.len()).map(|i| [size.0 >> i, size.1 >> i].map(|v| v.max(1))).collect();
        let small: Vec<_> = sizes.iter().map(|s| written(gpu, *s)).collect();
        let last = sizes.len() - 1;
        let wide: Vec<_> = sizes[..last].iter().map(|s| written(gpu, *s)).collect();
        let step =
            |pipeline: &wgpu::ComputePipeline, from, to, size: [u32; 2], more: &[(u32, wgpu::BindingResource)]| {
                let first = [(0, view(from)), (1, wgpu::BindingResource::Sampler(&self.sampler)), (4, view(to))];
                let entries: Vec<_> = first
                    .iter()
                    .chain(more)
                    .map(|(binding, r)| wgpu::BindGroupEntry { binding: *binding, resource: r.clone() })
                    .collect();
                let layout = pipeline.get_bind_group_layout(0);
                let about = wgpu::BindGroupDescriptor { label: Some("intro glow"), layout: &layout, entries: &entries };
                Step { group: gpu.device.create_bind_group(&about), squares: size.map(|v| v.div_ceil(8)) }
            };
        let mut steps = vec![step(&self.bright, light, &small[0], sizes[0], &[])];
        steps.extend((0..last).map(|i| step(&self.down, &small[i], &small[i + 1], sizes[i + 1], &[])));
        steps.extend((0..last).rev().map(|i| {
            let from = if i + 1 == last { &small[last] } else { &wide[i + 1] };
            let more = [(2, self.weights[i].as_entire_binding()), (3, view(&small[i]))];
            step(&self.up, from, &wide[i], sizes[i], &more)
        }));
        Halo { steps, sizes: sizes.len(), view: wide[0].clone() }
    }

    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, halo: &Halo) {
        let about = wgpu::ComputePassDescriptor { label: Some("intro glow"), ..Default::default() };
        let mut pass = encoder.begin_compute_pass(&about);
        for (i, step) in halo.steps.iter().enumerate() {
            pass.set_pipeline(match i {
                0 => &self.bright,
                i if i < halo.sizes => &self.down,
                _ => &self.up,
            });
            pass.set_bind_group(0, &step.group, &[]);
            pass.dispatch_workgroups(step.squares[0], step.squares[1], 1);
        }
    }
}

pub fn text() -> String {
    let text = concat!(include_str!("../../shaders/film.wgsl"), include_str!("../../shaders/post.wgsl")).to_owned();
    OTHERWISE.iter().fold(text, |t, [from, to]| t.replace(from, to))
}

fn written(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("intro glow"),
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
