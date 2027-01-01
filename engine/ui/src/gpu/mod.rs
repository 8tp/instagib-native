//! Turns a recorded frame into draw calls inside a render pass someone else opened.

mod blur;
pub use blur::{Blur, Reach};

use crate::draw::atlas::{Atlas, PAGE};
use crate::draw::list::{Cmd, Ctx, DrawList, EffectId, Instance, Stop, TextureId};
use crate::draw::{Resources, effects};
use bytemuck::{Pod, Zeroable};
use wgpu::util::{DeviceExt, StagingBelt};

const BASE: &str = include_str!("ui.wgsl");
const EFFECT: &str = include_str!("effect.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, PartialEq, Default)]
struct FrameUniform {
    size: [f32; 2],
    backdrop: f32,
    pad: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    None,
    External(TextureId),
    Layer(usize),
}

struct Draw {
    effect: Option<EffectId>,
    source: Source,
    start: u32,
    end: u32,
}

/// The draws of one finished layer, and the layer texture they go to.
struct LayerPass {
    texture: usize,
    draws: Vec<Draw>,
}

struct Target {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

pub struct Renderer {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    pipeline_layout: wgpu::PipelineLayout,
    effects: Vec<wgpu::RenderPipeline>,
    main_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Upload memory that is used over and over: `Queue::write_buffer` makes a new buffer
    /// for every call.
    belt: StagingBelt,
    uniform: wgpu::Buffer,
    uniform_now: FrameUniform,
    instances: GrowBuffer,
    ctxs: GrowBuffer,
    stops: GrowBuffer,
    masks: AtlasTexture,
    colors: AtlasTexture,
    blank: Target,
    backdrop: Option<wgpu::TextureView>,
    main_bind: Option<wgpu::BindGroup>,
    externals: Vec<Option<wgpu::BindGroup>>,
    layers: Vec<Target>,
    draws: Vec<Draw>,
    /// How many of them lie behind what somebody else draws.
    split: Option<usize>,
    passes: Vec<LayerPass>,
    version: Option<u64>,
}

impl Renderer {
    /// `format` is the target's: 8-bit UNORM, not an `Srgb` one. The UI writes encoded values.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Renderer {
        debug_assert!(
            !format.has_srgb_suffix(),
            "give the UI a UNORM view of the target"
        );
        let main_layout = main_layout(device);
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui texture"),
            entries: &[texture_entry(0, wgpu::TextureViewDimension::D2)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui"),
            bind_group_layouts: &[Some(&main_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let pipeline = make_pipeline(device, &pipeline_layout, format, BASE, "fs");
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let vertex = wgpu::BufferUsages::VERTEX;
        let storage = wgpu::BufferUsages::STORAGE;
        let blank = make_target(device, &texture_layout, format, 1, 1);
        let mut renderer = Renderer {
            format,
            pipeline,
            pipeline_layout,
            effects: Vec::new(),
            texture_layout,
            main_layout,
            sampler,
            belt: StagingBelt::new(device.clone(), 256 * 1024),
            uniform: make_buffer(device, 16, wgpu::BufferUsages::UNIFORM),
            uniform_now: FrameUniform::default(),
            instances: GrowBuffer::new(device, 4096 * size_of::<Instance>() as u64, vertex),
            ctxs: GrowBuffer::new(device, 256 * size_of::<Ctx>() as u64, storage),
            stops: GrowBuffer::new(device, 64 * size_of::<Stop>() as u64, storage),
            masks: AtlasTexture::new(device, wgpu::TextureFormat::R8Unorm, 1),
            colors: AtlasTexture::new(device, wgpu::TextureFormat::Rgba8Unorm, 1),
            blank,
            backdrop: None,
            main_bind: None,
            externals: Vec::new(),
            layers: Vec::new(),
            draws: Vec::new(),
            split: None,
            passes: Vec::new(),
            version: None,
        };
        for wgsl in effects::BUILT_IN {
            renderer.add_effect(device, wgsl);
        }
        renderer
    }

    /// Compiles a custom shader. `wgsl` defines `fn effect(e: Effect) -> vec4f`; see
    /// `effect.wgsl` for what `Effect` holds. Do this at startup, never during a run.
    pub fn add_effect(&mut self, device: &wgpu::Device, wgsl: &str) -> EffectId {
        let source = effect_source(wgsl);
        let p = make_pipeline(
            device,
            &self.pipeline_layout,
            self.format,
            &source,
            "fs_effect",
        );
        self.effects.push(p);
        EffectId(self.effects.len() as u32 - 1)
    }

    /// Makes a texture drawable with `Painter::texture`. It must hold premultiplied sRGB values.
    pub fn add_texture(&mut self, device: &wgpu::Device, view: &wgpu::TextureView) -> TextureId {
        self.externals
            .push(Some(bind_texture(device, &self.texture_layout, view)));
        TextureId(self.externals.len() as u32 - 1)
    }

    /// Points an existing id at another texture, for example after a resize.
    pub fn set_texture(
        &mut self,
        device: &wgpu::Device,
        id: TextureId,
        view: Option<&wgpu::TextureView>,
    ) {
        self.externals[id.0 as usize] = view.map(|v| bind_texture(device, &self.texture_layout, v));
    }

    /// The picture shown by `Painter::backdrop`, covering the whole target. Usually `Blur::view`.
    pub fn set_backdrop(&mut self, view: Option<&wgpu::TextureView>) {
        self.backdrop = view.cloned();
        self.main_bind = None;
    }

    /// Uploads what changed and draws group layers. Call it before opening the render pass, and
    /// submit `encoder`: the uploads travel in it.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        ui: &mut crate::Ui,
    ) {
        let size = ui.window_px();
        let version = ui.version();
        let (list, res) = ui.frame_parts();
        self.upload_atlases(device, queue, encoder, res);
        self.write_uniform(queue, size);
        if self.version != Some(version) {
            self.version = Some(version);
            self.upload_list(device, encoder, list);
            self.plan(device, list, size);
        }
        if self.main_bind.is_none() {
            self.main_bind = Some(self.bind_main(device));
        }
        self.belt.finish_and_recall_on_submit(encoder);
        self.draw_layers(encoder);
    }

    /// Draws the prepared frame. The pass must cover the whole target.
    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.run(pass, &self.draws);
    }

    /// Only what comes before the frame's [`crate::Painter::split`]; nothing if it has none.
    pub fn render_behind(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.run(pass, &self.draws[..self.split.unwrap_or(0)]);
    }

    /// The frame says what comes before.
    pub fn is_split(&self) -> bool {
        self.split.is_some()
    }

    /// And the rest.
    pub fn render_before(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.run(pass, &self.draws[self.split.unwrap_or(0)..]);
    }

    fn write_uniform(&mut self, queue: &wgpu::Queue, size: [u32; 2]) {
        let want = FrameUniform {
            size: [size[0] as f32, size[1] as f32],
            backdrop: if self.backdrop.is_some() { 1.0 } else { 0.0 },
            pad: 0.0,
        };
        if self.uniform_now != want {
            self.uniform_now = want;
            queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&want));
        }
    }

    fn upload_list(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        list: &DrawList,
    ) {
        let to = &mut (&mut self.belt, encoder);
        self.instances
            .write(device, to, bytemuck::cast_slice(&list.instances));
        let grew = self
            .ctxs
            .write(device, to, bytemuck::cast_slice(&list.ctxs));
        if self
            .stops
            .write(device, to, bytemuck::cast_slice(&list.stops))
            || grew
        {
            self.main_bind = None;
        }
    }

    fn upload_atlases(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        res: &mut Resources,
    ) {
        let a = self.masks.sync(device, queue, encoder, &mut res.masks);
        let b = self.colors.sync(device, queue, encoder, &mut res.colors);
        if a || b {
            self.main_bind = None;
        }
    }

    /// Splits the recorded commands into the main pass and one pass per layer.
    fn plan(&mut self, device: &wgpu::Device, list: &DrawList, size: [u32; 2]) {
        self.passes.clear();
        let mut current = std::mem::take(&mut self.draws);
        current.clear();
        self.split = None;
        let mut outer: Vec<Vec<Draw>> = Vec::new();
        for cmd in &list.cmds {
            match *cmd {
                Cmd::Draw {
                    effect,
                    texture,
                    start,
                    end,
                } => {
                    let source = texture.map_or(Source::None, Source::External);
                    current.push(Draw {
                        effect,
                        source,
                        start,
                        end,
                    });
                }
                Cmd::Split if outer.is_empty() => self.split = Some(current.len()),
                Cmd::Split => {}
                Cmd::BeginLayer => outer.push(std::mem::take(&mut current)),
                Cmd::EndLayer { instance } => {
                    let texture = self.passes.len();
                    let draws = std::mem::replace(&mut current, outer.pop().unwrap_or_default());
                    self.passes.push(LayerPass { texture, draws });
                    current.push(Draw {
                        effect: None,
                        source: Source::Layer(texture),
                        start: instance,
                        end: instance + 1,
                    });
                }
            }
        }
        self.draws = current;
        self.fit_layers(device, size);
    }

    fn fit_layers(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        let fits = |t: &Target| {
            let s = t.view.texture().size();
            s.width == size[0].max(1) && s.height == size[1].max(1)
        };
        self.layers.retain(fits);
        while self.layers.len() < self.passes.len() {
            let t = make_target(
                device,
                &self.texture_layout,
                self.format,
                size[0].max(1),
                size[1].max(1),
            );
            self.layers.push(t);
        }
    }

    fn draw_layers(&self, encoder: &mut wgpu::CommandEncoder) {
        for p in &self.passes {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui layer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.layers[p.texture].view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.run(&mut pass, &p.draws);
        }
    }

    fn run(&self, pass: &mut wgpu::RenderPass<'_>, draws: &[Draw]) {
        let Some(main) = &self.main_bind else { return };
        if draws.is_empty() {
            return;
        }
        pass.set_bind_group(0, main, &[]);
        pass.set_vertex_buffer(0, self.instances.buffer.slice(..));
        let mut bound: (Option<Option<EffectId>>, Option<Source>) = (None, None);
        for d in draws {
            if bound.0 != Some(d.effect) {
                bound.0 = Some(d.effect);
                pass.set_pipeline(
                    d.effect
                        .map_or(&self.pipeline, |e| &self.effects[e.0 as usize]),
                );
            }
            if bound.1 != Some(d.source) {
                bound.1 = Some(d.source);
                pass.set_bind_group(1, self.source_bind(d.source), &[]);
            }
            pass.draw(0..4, d.start..d.end);
        }
    }

    fn source_bind(&self, s: Source) -> &wgpu::BindGroup {
        match s {
            Source::None => &self.blank.bind,
            Source::External(id) => self.externals[id.0 as usize]
                .as_ref()
                .unwrap_or(&self.blank.bind),
            Source::Layer(i) => &self.layers[i].bind,
        }
    }

    fn bind_main(&self, device: &wgpu::Device) -> wgpu::BindGroup {
        let backdrop = self.backdrop.as_ref().unwrap_or(&self.blank.view);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui"),
            layout: &self.main_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.ctxs.buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.stops.buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.masks.view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.colors.view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(backdrop),
                },
            ],
        })
    }
}

fn effect_source(wgsl: &str) -> String {
    format!("{BASE}\n{EFFECT}\n{wgsl}")
}

/// Every shader of the crate as it is compiled, for the test that checks them without a GPU.
#[doc(hidden)]
pub fn shader_sources() -> Vec<(&'static str, String)> {
    let names = ["sheen", "grain", "dither", "scan"];
    let effects = names.into_iter().zip(effects::BUILT_IN.map(effect_source));
    [
        ("ui", BASE.to_owned()),
        ("blur", include_str!("blur.wgsl").to_owned()),
    ]
    .into_iter()
    .chain(effects)
    .collect()
}

fn texture_entry(binding: u32, dim: wgpu::TextureViewDimension) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: dim,
            multisampled: false,
        },
        count: None,
    }
}

fn main_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let buffer = |binding: u32, ty: wgpu::BufferBindingType| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let storage = wgpu::BufferBindingType::Storage { read_only: true };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ui"),
        entries: &[
            buffer(0, wgpu::BufferBindingType::Uniform),
            buffer(1, storage),
            buffer(2, storage),
            texture_entry(3, wgpu::TextureViewDimension::D2Array),
            texture_entry(4, wgpu::TextureViewDimension::D2Array),
            wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            texture_entry(6, wgpu::TextureViewDimension::D2),
        ],
    })
}

fn make_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    source: &str,
    entry: &str,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ui"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Uint32x4
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ui"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn make_target(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    w: u32,
    h: u32,
) -> Target {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ui layer"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let view = texture.create_view(&Default::default());
    let bind = bind_texture(device, layout, &view);
    Target { view, bind }
}

fn bind_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ui texture"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(view),
        }],
    })
}

fn make_buffer(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ui"),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// A buffer that is replaced by a bigger one when it no longer fits.
struct GrowBuffer {
    buffer: wgpu::Buffer,
    usage: wgpu::BufferUsages,
    /// What the GPU has, so that only what changed is sent.
    sent: Vec<u8>,
}

impl GrowBuffer {
    fn new(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> GrowBuffer {
        GrowBuffer {
            buffer: make_buffer(device, size, usage),
            usage,
            sent: Vec::new(),
        }
    }
    /// Returns true when the buffer was replaced and bind groups must be made again.
    fn write(
        &mut self,
        device: &wgpu::Device,
        (belt, encoder): &mut (&mut StagingBelt, &mut wgpu::CommandEncoder),
        bytes: &[u8],
    ) -> bool {
        let need = bytes.len() as u64;
        let grow = need > self.buffer.size();
        if grow {
            self.buffer = make_buffer(device, need.next_power_of_two(), self.usage);
            self.sent.clear();
        }
        let part = changed(&self.sent, bytes);
        if let Some(size) = wgpu::BufferSize::new(part.len() as u64) {
            let mut view = belt.write_buffer(encoder, &self.buffer, part.start as u64, size);
            view.copy_from_slice(&bytes[part.clone()]);
            self.sent.resize(self.sent.len().max(bytes.len()), 0);
            self.sent[part.clone()].copy_from_slice(&bytes[part]);
        }
        grow
    }
}

/// The part of `new` that differs from `old`, in whole blocks. `old` may be longer: what lies
/// behind `new` is not drawn.
fn changed(old: &[u8], new: &[u8]) -> std::ops::Range<usize> {
    const BLOCK: usize = 256;
    let same = |i: usize| {
        let end = (i + BLOCK).min(new.len());
        old.get(i..end).is_some_and(|o| o == &new[i..end])
    };
    let mut blocks = (0..new.len()).step_by(BLOCK);
    let Some(first) = blocks.find(|i| !same(*i)) else {
        return 0..0;
    };
    let last = blocks.rfind(|i| !same(*i)).unwrap_or(first);
    first..(last + BLOCK).min(new.len())
}

/// The GPU copy of an atlas: one array layer per page.
struct AtlasTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    format: wgpu::TextureFormat,
}

impl AtlasTexture {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, pages: u32) -> AtlasTexture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui atlas"),
            size: wgpu::Extent3d {
                width: PAGE,
                height: PAGE,
                depth_or_array_layers: pages,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        AtlasTexture {
            texture,
            view,
            format,
        }
    }

    /// Copies pending bitmaps over. Returns true when the texture itself was replaced.
    fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        atlas: &mut Atlas,
    ) -> bool {
        let grow = atlas.page_count() > self.texture.depth_or_array_layers();
        if grow {
            self.add_pages(device, queue, atlas.page_count());
        }
        if atlas.uploads.is_empty() {
            return grow;
        }
        // One buffer for all of them. A `write_texture` for each makes a buffer each, and a new
        // page has hundreds of letters: 5 ms on DirectX.
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ui atlas upload"),
            contents: &atlas.bytes,
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        for u in atlas.uploads.drain(..) {
            let layout = wgpu::TexelCopyBufferLayout {
                offset: u.start as u64,
                bytes_per_row: Some(u.pitch as u32),
                rows_per_image: None,
            };
            encoder.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: u.x,
                        y: u.y,
                        z: u.page,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: u.w,
                    height: u.h,
                    depth_or_array_layers: 1,
                },
            );
        }
        atlas.bytes.clear();
        grow
    }

    fn add_pages(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pages: u32) {
        let next = AtlasTexture::new(device, self.format, pages);
        // Submitted at once: the writes that follow go into the new texture, and a copy that ran
        // after them would undo them.
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            next.texture.as_image_copy(),
            self.texture.size(),
        );
        queue.submit([encoder.finish()]);
        *self = next;
    }
}

#[cfg(test)]
mod tests {
    use super::changed;

    #[test]
    fn only_the_blocks_that_differ_are_sent() {
        let old = vec![0u8; 2000];
        let mut new = old.clone();
        assert!(changed(&old, &new).is_empty());
        assert!(
            changed(&old, &new[..700]).is_empty(),
            "a shorter list that is the same so far"
        );
        new[600] = 1;
        new[1100] = 1;
        assert_eq!(changed(&old, &new), 512..1280);
        new.push(1);
        assert_eq!(changed(&old, &new), 512..2001);
        assert_eq!(changed(&[], &new), 0..2001);
    }
}
