//! Pictures the game paints while it runs: boards, names, sums, things. Each page is painted as the pages
//! of the program are, in the colours of a screen, and then laid down as light with its smaller copies, or
//! it would flicker from afar.

use aim_gpu::Gpu;
use wgpu::BindingResource::{Sampler, TextureView};

use crate::make::{Slot, group, layout, shader};

/// What the game's brush has to paint onto.
pub const PAGE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const LAID: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// Each half as large as the one before.
const SIZES: u32 = 6;

struct Page {
    size: [u32; 2],
    sizes: Vec<wgpu::TextureView>,
    /// For each of them but the largest: the one before it.
    before: Vec<wgpu::BindGroup>,
    all: wgpu::TextureView,
}

/// What is painted before it is laid down. Pages of one size share it.
struct Wet {
    size: [u32; 2],
    to: wgpu::TextureView,
    from: wgpu::BindGroup,
}

pub struct Press {
    parts: wgpu::BindGroupLayout,
    smooth: wgpu::Sampler,
    lay: wgpu::RenderPipeline,
    halve: wgpu::RenderPipeline,
    wet: Vec<Wet>,
    pages: Vec<Option<Page>>,
}

fn texture(gpu: &Gpu, [width, height]: [u32; 2], sizes: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("page"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: sizes,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn pass<'a>(encoder: &'a mut wgpu::CommandEncoder, to: &wgpu::TextureView) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("page"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: to,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
        })],
        ..Default::default()
    })
}

impl Press {
    pub fn new(gpu: &Gpu) -> Press {
        let parts = layout(gpu, "page", &[Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "page", &[include_str!("shaders/page.wgsl")]);
        let groups = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("page"),
            bind_group_layouts: &[Some(&parts)],
            immediate_size: 0,
        });
        let pipe = |entry: &str| {
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("page"),
                layout: Some(&groups),
                vertex: wgpu::VertexState {
                    module: &code,
                    entry_point: Some("all"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &code,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(LAID.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("page"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Press { lay: pipe("lay"), halve: pipe("halve"), parts, smooth, wet: Vec::new(), pages: Vec::new() }
    }

    fn bind(&self, gpu: &Gpu, view: &wgpu::TextureView) -> wgpu::BindGroup {
        group(gpu, "page", &self.parts, &[TextureView(view), Sampler(&self.smooth)])
    }

    fn make(&self, gpu: &Gpu, size: [u32; 2]) -> Page {
        let sizes = SIZES.min(32 - size[0].min(size[1]).leading_zeros());
        let made = texture(gpu, size, sizes, LAID);
        let one = |level| {
            made.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let sizes: Vec<_> = (0..sizes).map(one).collect();
        let before = sizes[..sizes.len() - 1].iter().map(|v| self.bind(gpu, v)).collect();
        Page { size, sizes, before, all: made.create_view(&Default::default()) }
    }

    /// Paints one of the pages anew: `ready` once, then `draw` into the pass. True: it is a new picture, and
    /// whoever shows it has to ask for it again.
    pub fn paint<B>(
        &mut self,
        gpu: &Gpu,
        (which, size): (usize, [u32; 2]),
        brush: &mut B,
        ready: impl FnOnce(&mut B, &mut wgpu::CommandEncoder),
        draw: impl FnOnce(&mut B, &mut wgpu::RenderPass),
    ) -> bool {
        if self.pages.len() <= which {
            self.pages.resize_with(which + 1, || None);
        }
        let new = self.pages[which].as_ref().is_none_or(|p| p.size != size);
        if new {
            self.pages[which] = Some(self.make(gpu, size));
        }
        if !self.wet.iter().any(|w| w.size == size) {
            let to = texture(gpu, size, 1, PAGE).create_view(&Default::default());
            self.wet.push(Wet { size, from: self.bind(gpu, &to), to });
        }
        let (Some(wet), Some(page)) = (self.wet.iter().find(|w| w.size == size), &self.pages[which]) else {
            return false;
        };
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        ready(brush, &mut encoder);
        draw(brush, &mut pass(&mut encoder, &wet.to));
        let froms = std::iter::once((&self.lay, &wet.from)).chain(page.before.iter().map(|b| (&self.halve, b)));
        for (to, (pipe, from)) in page.sizes.iter().zip(froms) {
            let mut pass = pass(&mut encoder, to);
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, from, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([encoder.finish()]);
        new
    }

    pub fn view(&self, which: usize) -> Option<&wgpu::TextureView> {
        Some(&self.pages.get(which)?.as_ref()?.all)
    }
}
