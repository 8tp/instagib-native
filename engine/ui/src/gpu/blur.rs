//! Blurs a picture of the scene, for use as `Renderer::set_backdrop`.

/// How far a blur reaches: how often the picture is halved, and how far apart
/// each pass reads, where 1 is as far as it goes without gaps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    steps: usize,
    spread: f32,
}

/// The standard deviation after one halving at each spread, in pixels, as
/// measured. Each further halving doubles it.
const MEASURED: [(f32, f32); 4] = [(0.5, 1.105), (0.75, 1.59), (1.0, 1.94), (1.25, 2.22)];
/// Halving more often would leave a 4K picture with less than twenty rows.
const MOST: usize = 7;

impl Reach {
    /// The plain filter: 2 is soft, 5 is heavy.
    pub fn steps(steps: usize) -> Reach {
        Reach {
            steps: steps.clamp(1, MOST),
            spread: 1.0,
        }
    }

    /// A blur with this standard deviation in pixels, which is what CSS calls
    /// its radius. Nothing for a picture that stays as it is.
    pub fn pixels(sigma: f32) -> Option<Reach> {
        if sigma < 0.5 {
            return None;
        }
        let (least, most) = (MEASURED[0], MEASURED[3]);
        let halvings = |n: usize| (1 << (n - 1)) as f32;
        let steps = (1..MOST)
            .find(|n| most.1 * halvings(*n) >= sigma)
            .unwrap_or(MOST);
        let once = (sigma / halvings(steps)).clamp(least.1, most.1);
        let above = MEASURED
            .iter()
            .position(|(_, s)| *s >= once)
            .unwrap_or(3)
            .max(1);
        let ((a, low), (b, high)) = (MEASURED[above - 1], MEASURED[above]);
        Some(Reach {
            steps,
            spread: a + (b - a) * (once - low) / (high - low),
        })
    }
}

struct Level {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

pub struct Blur {
    down: wgpu::RenderPipeline,
    up: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// The spread, and what the GPU has of it.
    uniform: wgpu::Buffer,
    spread: f32,
    format: wgpu::TextureFormat,
    levels: Vec<Level>,
    size: (u32, u32),
}

impl Blur {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Blur {
        let layout = blur_layout(device);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui blur"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ui blur"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let module = device.create_shader_module(wgpu::include_wgsl!("blur.wgsl"));
        Blur {
            down: blur_pipeline(device, &module, &layout, format, "down"),
            up: blur_pipeline(device, &module, &layout, format, "up"),
            layout,
            sampler,
            uniform,
            spread: 0.0,
            format,
            levels: Vec::new(),
            size: (0, 0),
        }
    }

    /// Blurs `source` and returns the result, which stays the same texture for as
    /// long as the size and the steps do.
    pub fn run(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::TextureView,
        reach: Reach,
    ) -> &wgpu::TextureView {
        let steps = reach.steps;
        if self.spread != reach.spread {
            self.spread = reach.spread;
            queue.write_buffer(
                &self.uniform,
                0,
                bytemuck::cast_slice(&[reach.spread, 0.0, 0.0, 0.0]),
            );
        }
        let size = (source.texture().width(), source.texture().height());
        if self.size != size || self.levels.len() != steps {
            self.resize(device, size, steps);
        }
        let first = self.bind(device, source);
        self.pass(encoder, &self.down, &first, &self.levels[0].view);
        for i in 1..steps {
            self.pass(
                encoder,
                &self.down,
                &self.levels[i - 1].bind,
                &self.levels[i].view,
            );
        }
        for i in (1..steps).rev() {
            self.pass(
                encoder,
                &self.up,
                &self.levels[i].bind,
                &self.levels[i - 1].view,
            );
        }
        &self.levels[0].view
    }

    fn resize(&mut self, device: &wgpu::Device, size: (u32, u32), steps: usize) {
        self.size = size;
        self.levels.clear();
        for i in 1..=steps {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("ui blur"),
                size: wgpu::Extent3d {
                    width: (size.0 >> i).max(1),
                    height: (size.1 >> i).max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let bind = self.bind(device, &view);
            self.levels.push(Level { view, bind });
        }
    }

    fn bind(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui blur"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform.as_entire_binding(),
                },
            ],
        })
    }

    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        bind: &wgpu::BindGroup,
        target: &wgpu::TextureView,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui blur"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn blur_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ui blur"),
        entries: &[
            super::texture_entry(0, wgpu::TextureViewDimension::D2),
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

fn blur_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    entry: &str,
) -> wgpu::RenderPipeline {
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ui blur"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ui blur"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(format.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without a handler of ours the first error ends the test.
    #[test]
    fn it_can_be_made_on_this_system() {
        let Some(card) = crate::headless::Headless::new() else {
            return;
        };
        Blur::new(&card.device, wgpu::TextureFormat::Rgba8Unorm);
    }

    #[test]
    fn a_wider_blur_halves_as_often_as_it_must() {
        assert_eq!(Reach::pixels(0.0), None);
        assert_eq!(Reach::pixels(1.94), Some(Reach::steps(1)));
        assert_eq!(Reach::pixels(1.94 * 16.0), Some(Reach::steps(5)));
        assert_eq!(
            Reach::pixels(1000.0),
            Some(Reach {
                steps: MOST,
                spread: 1.25
            })
        );
        let all: Vec<Reach> = (1..200)
            .filter_map(|i| Reach::pixels(i as f32 * 0.6))
            .collect();
        let on = |w: &[Reach]| {
            w[1].steps > w[0].steps || w[1].steps == w[0].steps && w[1].spread >= w[0].spread
        };
        assert!(all.windows(2).all(on), "{all:?}");
    }
}
