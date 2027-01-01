//! What our end does to the picture of the world while it is still light: the colours go out of it, and
//! it gets dark at the edges while the camera flies (`replay-grade.ts`); and one Parting Shot draws the
//! whole of it into a hole (`swallow.ts`). All of it only for as long as it is there.

use aim_gpu::Gpu;

use super::Over;
use super::over::SWALLOWED;
use crate::make::{DEPTH, LIGHT, Slot, group, layout, shader, target, uniform};

/// Less than this nobody sees.
const SEEN: f32 = 0.005;
/// As long as any Parting Shot.
const SECONDS: f32 = 0.95;

pub(super) struct GradeKit {
    numbers: wgpu::Buffer,
    told: wgpu::BindGroup,
    source: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    rich: wgpu::RenderPipeline,
    plain: wgpu::RenderPipeline,
    swallow: wgpu::RenderPipeline,
    copy: wgpu::RenderPipeline,
    /// Of this size of the window: the picture as light, and another one as large.
    screen: Option<Screen>,
    graded: Graded,
    pull: f32,
}

struct Screen {
    light: wgpu::BindGroup,
    other: wgpu::TextureView,
    back: wgpu::BindGroup,
}

/// How much the world is changed in this picture.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Graded {
    #[default]
    Not,
    /// It only gets darker: that can be laid over what is there.
    Light,
    /// What is there so far has to be read.
    Colors,
}

impl GradeKit {
    pub fn new(gpu: &Gpu, samples: u32) -> GradeKit {
        let numbers = uniform(gpu, "grade", &[0.0f32; 4]);
        let one = layout(gpu, "grade", &[Slot::Uniform]);
        let source = layout(gpu, "graded", &[Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "grade", &[include_str!("shaders/grade.wgsl")]);
        let lies = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grade"),
            bind_group_layouts: &[Some(&one), Some(&source)],
            immediate_size: 0,
        });
        let pipe = |entry, blend, inside: bool| {
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&lies),
                vertex: wgpu::VertexState {
                    module: &code,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                // Two of them are drawn among everything else.
                depth_stencil: inside.then(|| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState { count: if inside { samples } else { 1 }, ..Default::default() },
                fragment: Some(wgpu::FragmentState {
                    module: &code,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: LIGHT,
                        blend,
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let times = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::Src,
            operation: wgpu::BlendOperation::Add,
        };
        let darker = wgpu::BlendState { color: times, alpha: wgpu::BlendComponent::OVER };
        GradeKit {
            told: group(gpu, "grade", &one, &[numbers.as_entire_binding()]),
            numbers,
            source,
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("grade"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            rich: pipe("rich", None, true),
            plain: pipe("plain", Some(darker), true),
            swallow: pipe("swallow", None, false),
            copy: pipe("copy", None, false),
            screen: None,
            graded: Graded::Not,
            pull: 0.0,
        }
    }

    /// The window has another size: this is the picture of it, as light.
    pub fn fit(&mut self, gpu: &Gpu, size: (u32, u32), light: &wgpu::TextureView) {
        let bind = |view| {
            let parts = [wgpu::BindingResource::TextureView(view), wgpu::BindingResource::Sampler(&self.sampler)];
            group(gpu, "graded", &self.source, &parts)
        };
        let other = target(gpu, "swallowed", size, LIGHT, 1);
        self.screen = Some(Screen { light: bind(light), back: bind(&other), other });
    }

    pub fn set(&mut self, gpu: &Gpu, over: &Over) {
        self.graded = match over {
            o if o.gone > SEEN => Graded::Colors,
            o if o.fly > SEEN => Graded::Light,
            _ => Graded::Not,
        };
        let swallowed = over.parting.filter(|p| usize::from(p.0) == SWALLOWED && !over.low && !over.calm);
        self.pull = swallowed.map_or(0.0, |p| pull(p.1));
        if self.graded != Graded::Not || self.pull > 0.0 {
            let numbers = [over.gone, over.fly, self.pull, over.aspect];
            gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
        }
    }

    pub fn graded(&self) -> Graded {
        self.graded
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        let Some(screen) = &self.screen else { return };
        pass.set_pipeline(if self.graded == Graded::Colors { &self.rich } else { &self.plain });
        pass.set_bind_group(0, &self.told, &[]);
        pass.set_bind_group(1, &screen.light, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Everything that is drawn goes round and into the middle. `light`: as [`GradeKit::fit`] was told.
    pub fn swallow(&self, encoder: &mut wgpu::CommandEncoder, light: &wgpu::TextureView) {
        let Some(screen) = self.screen.as_ref().filter(|_| self.pull > 0.002) else { return };
        for (pipeline, from, to) in [(&self.swallow, &screen.light, &screen.other), (&self.copy, &screen.back, light)] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("swallowed"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &self.told, &[]);
            pass.set_bind_group(1, from, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// How far everything is drawn in, so long after the hit.
fn pull(sec: f32) -> f32 {
    let s = sec.max(0.0) / SECONDS;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    if s < 0.44 { ease(s / 0.44) } else { 1.0 - ease(((s - 0.44) / 0.5).min(1.0)) }
}
