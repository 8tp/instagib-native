//! Short words for what wgpu wants long ones for.

use std::cell::Cell;
use std::num::NonZeroU64;

use aim_gpu::Gpu;
use bytemuck::Pod;
use wgpu::ShaderStages;

use crate::math::{Mat4, V3, cross, dot};

/// Light before the film curve.
pub const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub fn buffer<T: Pod>(gpu: &Gpu, label: &str, usage: wgpu::BufferUsages, data: &[T]) -> wgpu::Buffer {
    let bytes: &[u8] = bytemuck::cast_slice(data);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&buffer, 0, bytes);
    buffer
}

pub fn uniform<T: Pod>(gpu: &Gpu, label: &str, value: &T) -> wgpu::Buffer {
    buffer(gpu, label, wgpu::BufferUsages::UNIFORM, std::slice::from_ref(value))
}

pub enum Slot {
    Uniform,
    Storage,
    Texture,
    /// A list of pictures of one size.
    Layers,
    Cube,
    Depth,
    Sampler,
    Comparison,
}

/// The bindings 0, 1, 2 … of a group, seen by both shaders.
pub fn layout(gpu: &Gpu, label: &str, slots: &[Slot]) -> wgpu::BindGroupLayout {
    let entries: Vec<_> = slots
        .iter()
        .enumerate()
        .map(|(binding, slot)| {
            let buffer = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
            let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
                sample_type,
                view_dimension,
                multisampled: false,
            };
            let float = wgpu::TextureSampleType::Float { filterable: true };
            wgpu::BindGroupLayoutEntry {
                binding: binding as u32,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: match slot {
                    Slot::Uniform => buffer(wgpu::BufferBindingType::Uniform),
                    Slot::Storage => buffer(wgpu::BufferBindingType::Storage { read_only: true }),
                    Slot::Texture => texture(float, wgpu::TextureViewDimension::D2),
                    Slot::Layers => texture(float, wgpu::TextureViewDimension::D2Array),
                    Slot::Cube => texture(float, wgpu::TextureViewDimension::Cube),
                    Slot::Depth => texture(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2),
                    Slot::Sampler => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    Slot::Comparison => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                },
                count: None,
            }
        })
        .collect();
    gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries })
}

pub fn group(
    gpu: &Gpu,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    parts: &[wgpu::BindingResource],
) -> wgpu::BindGroup {
    let entries: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(binding, part)| wgpu::BindGroupEntry { binding: binding as u32, resource: part.clone() })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries: &entries })
}

pub fn shader(gpu: &Gpu, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    let source = wgpu::ShaderSource::Wgsl(parts.concat().into());
    gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source })
}

thread_local! {
    static QUIET: Cell<bool> = const { Cell::new(false) };
}

/// Nobody waits for what this thread makes from now on, and there may be a match that needs the processor: it does
/// one thing at a time.
pub fn in_background() {
    QUIET.set(true);
}

/// Both at the same time, where somebody waits for them. Windows takes a second or two for each of our largest
/// shaders, and has a compiler that several threads may use at once.
pub fn both<A: Send, B>(there: impl FnOnce() -> A + Send, here: impl FnOnce() -> B) -> (A, B) {
    if QUIET.get() {
        return (there(), here());
    }
    std::thread::scope(|s| {
        let there = s.spawn(there);
        let here = here();
        (there.join().unwrap_or_else(|why| std::panic::resume_unwind(why)), here)
    })
}

/// What a pipeline does with the pixels it makes.
#[derive(Clone, Copy, PartialEq)]
pub struct Manner {
    /// What is there already: covered, added to, covered as far as it is there, or brighter by it.
    pub blend: Blend,
    pub cull: Option<wgpu::Face>,
    pub writes_depth: bool,
    pub compare: wgpu::CompareFunction,
    /// Nearer by a hair.
    pub lies_on: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Blend {
    Covers,
    Adds,
    /// Adds as much as its alpha says.
    AddsAlpha,
    /// Its colour is multiplied with its alpha already.
    Over,
    /// Its colour is not.
    OverAlpha,
    /// As `Over`, and what the picture knows of being solid stays as it is.
    Bare,
    /// Covers what is there, but never somebody who lives: in a match they leave 0 in the picture's alpha
    /// (`solid` in common.wgsl), which nothing else does.
    Under,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Own(Manner),
    Solid,
    /// Lies on something solid, by a hair.
    Decal,
    /// Where nothing else is.
    Behind,
    /// Lies on something solid and covers it as far as it is there.
    Mark,
    /// Solid, but what is drawn later is drawn over it, however far away.
    Paper,
    /// Covers what is behind it as far as it is there, and hides behind what is nearer.
    Cover,
    /// Adds light, and hides behind what is nearer.
    Glow,
    /// Over everything, whatever is in front of it.
    Flare,
    /// Only depth, for the sun. Drawn from behind, so that a lit face does not shade itself.
    Shadow,
}

/// The light that robots and guns are drawn in.
#[derive(Clone, Copy)]
pub struct Setting {
    /// What becomes of the text of their shaders.
    pub text: fn(&str) -> String,
    /// One may see into them.
    pub both_sides: bool,
}

impl Setting {
    /// That of a match and of every page.
    pub const ARENA: Setting = Setting { text: str::to_owned, both_sides: false };

    pub fn shader(&self, gpu: &Gpu, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
        let source = wgpu::ShaderSource::Wgsl(parts.iter().map(|p| (self.text)(p)).collect::<String>().into());
        gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(label), source })
    }

    pub fn solid(&self) -> Kind {
        if self.both_sides { Kind::Own(Manner { cull: None, ..Kind::Solid.manner() }) } else { Kind::Solid }
    }
}

/// What is dead or only flies about, and where it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ground {
    /// A match: whatever it is, no player is hidden by it.
    Match,
    /// A page, which is laid over another picture and has to know what is solid.
    Page,
}

impl Ground {
    pub fn kind(self, kind: Kind) -> Kind {
        let manner = kind.manner();
        match (self, manner.blend) {
            (Ground::Match, Blend::Covers) => Kind::Own(Manner { blend: Blend::Under, ..manner }),
            // What one can see through leaves the mark of the living as it is.
            (Ground::Match, Blend::Over) => Kind::Own(Manner { blend: Blend::Bare, ..manner }),
            _ => kind,
        }
    }
}

pub struct Pipe<'a> {
    pub gpu: &'a Gpu,
    pub label: &'a str,
    pub groups: &'a [&'a wgpu::BindGroupLayout],
    pub shader: &'a wgpu::ShaderModule,
    /// For the corners and for the pixels; without the second only depth is written.
    pub entries: [&'a str; 2],
    pub vertex: Option<wgpu::VertexBufferLayout<'a>>,
    pub kind: Kind,
    pub samples: u32,
    pub constants: &'a [(&'a str, f64)],
}

impl Kind {
    pub fn manner(self) -> Manner {
        use wgpu::{CompareFunction as Compare, Face};
        if let Kind::Own(own) = self {
            return own;
        }
        Manner {
            blend: match self {
                Kind::Glow => Blend::Adds,
                Kind::Mark | Kind::Cover | Kind::Flare => Blend::Over,
                _ => Blend::Covers,
            },
            cull: match self {
                Kind::Solid | Kind::Decal | Kind::Mark | Kind::Paper => Some(Face::Back),
                Kind::Shadow => Some(Face::Front),
                _ => None,
            },
            writes_depth: matches!(self, Kind::Solid | Kind::Decal | Kind::Shadow),
            // Nearer is greater, but for the sun.
            compare: match self {
                Kind::Shadow => Compare::LessEqual,
                Kind::Flare => Compare::Always,
                _ => Compare::GreaterEqual,
            },
            lies_on: matches!(self, Kind::Decal | Kind::Mark),
        }
    }
}

impl Blend {
    fn state(self) -> Option<wgpu::BlendState> {
        use wgpu::BlendFactor::{DstAlpha, One, OneMinusDstAlpha, OneMinusSrcAlpha, SrcAlpha, Zero};
        let part = |src_factor, dst_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor,
            operation: wgpu::BlendOperation::Add,
        };
        // Light alone hides nothing, which counts where the picture is laid over a page.
        let light = |src| Some(wgpu::BlendState { color: part(src, One), alpha: part(Zero, One) });
        let over =
            |src| Some(wgpu::BlendState { color: part(src, OneMinusSrcAlpha), alpha: part(One, OneMinusSrcAlpha) });
        match self {
            Blend::Covers => None,
            Blend::Adds => light(One),
            Blend::AddsAlpha => light(SrcAlpha),
            Blend::Over => over(One),
            Blend::OverAlpha => over(SrcAlpha),
            Blend::Bare => Some(wgpu::BlendState { color: part(One, OneMinusSrcAlpha), alpha: part(Zero, One) }),
            Blend::Under => Some(wgpu::BlendState { color: part(DstAlpha, OneMinusDstAlpha), alpha: part(Zero, One) }),
        }
    }
}

/// The same twice: as it is, and for what is seen as in a mirror, where every corner is turned the other
/// way round.
pub struct Ways([wgpu::RenderPipeline; 2]);

impl Ways {
    /// For something that lies there.
    pub fn of(&self, place: &Mat4) -> &wgpu::RenderPipeline {
        &self.0[usize::from(dot(cross(axis(place, 0), axis(place, 1)), axis(place, 2)) < 0.0)]
    }
}

fn axis(m: &Mat4, i: usize) -> V3 {
    [m[i][0], m[i][1], m[i][2]]
}

impl Pipe<'_> {
    pub fn build(self) -> wgpu::RenderPipeline {
        self.made(wgpu::FrontFace::Ccw)
    }

    pub fn both(self) -> Ways {
        Ways([self.made(wgpu::FrontFace::Ccw), self.made(wgpu::FrontFace::Cw)])
    }

    fn made(&self, front_face: wgpu::FrontFace) -> wgpu::RenderPipeline {
        let device = &self.gpu.device;
        let groups: Vec<_> = self.groups.iter().map(|g| Some(*g)).collect();
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(self.label),
            bind_group_layouts: &groups,
            immediate_size: 0,
        });
        let options = wgpu::PipelineCompilationOptions { constants: self.constants, ..Default::default() };
        let manner = self.kind.manner();
        let only_depth = self.entries[1].is_empty();
        let target = [Some(wgpu::ColorTargetState {
            format: LIGHT,
            blend: manner.blend.state(),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let vertex = [self.vertex.clone()];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: self.shader,
                entry_point: Some(self.entries[0]),
                compilation_options: options.clone(),
                buffers: if vertex[0].is_some() { &vertex } else { &[] },
            },
            primitive: wgpu::PrimitiveState { cull_mode: manner.cull, front_face, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(manner.writes_depth),
                depth_compare: Some(manner.compare),
                stencil: Default::default(),
                bias: if manner.lies_on {
                    wgpu::DepthBiasState { constant: 4, slope_scale: 2.0, clamp: 0.0 }
                } else {
                    Default::default()
                },
            }),
            multisample: wgpu::MultisampleState { count: self.samples, ..Default::default() },
            fragment: (!only_depth).then_some(wgpu::FragmentState {
                module: self.shader,
                entry_point: Some(self.entries[1]),
                compilation_options: options,
                targets: &target,
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

pub struct Picture<'a> {
    pub size: [u32; 2],
    pub format: wgpu::TextureFormat,
    pub mips: bool,
    pub pixels: &'a [u8],
}

/// Four bytes a pixel. The smaller copies are averaged in linear light.
pub fn picture(gpu: &Gpu, label: &str, p: Picture) -> wgpu::TextureView {
    let [mut w, mut h] = p.size;
    let levels = if p.mips { 32 - w.max(h).leading_zeros() } else { 1 };
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: p.format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let mut pixels = p.pixels.to_vec();
    for level in 0..levels {
        let to = wgpu::TexelCopyTextureInfo { mip_level: level, ..texture.as_image_copy() };
        let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: None };
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        gpu.queue.write_texture(to, &pixels, rows, size);
        if level + 1 < levels {
            pixels = halved(&pixels, [w, h], p.format != p.format.remove_srgb_suffix());
            (w, h) = ((w / 2).max(1), (h / 2).max(1));
        }
    }
    texture.create_view(&Default::default())
}

fn halved(from: &[u8], [w, h]: [u32; 2], srgb: bool) -> Vec<u8> {
    let decode = |v: u8| {
        let v = f32::from(v) / 255.0;
        if !srgb {
            v
        } else if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let encode = |v: f32| {
        if !srgb {
            v
        } else if v <= 0.0031308 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        }
    };
    let table: [f32; 256] = std::array::from_fn(|i| decode(i as u8));
    let mut to = Vec::with_capacity((w / 2).max(1) as usize * (h / 2).max(1) as usize * 4);
    for y in 0..(h / 2).max(1) {
        for x in 0..(w / 2).max(1) {
            for c in 0..4 {
                let at = |dx: u32, dy: u32| {
                    let (x, y) = ((x * 2 + dx).min(w - 1), (y * 2 + dy).min(h - 1));
                    let v = from[((y * w + x) * 4 + c) as usize];
                    if c == 3 { f32::from(v) / 255.0 } else { table[v as usize] }
                };
                let v = (at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4.0;
                to.push(((if c == 3 { v } else { encode(v) }) * 255.0 + 0.5) as u8);
            }
        }
    }
    to
}

/// Room for `most` things that are told anew each frame.
pub fn list<T: Pod>(gpu: &Gpu, label: &str, most: usize) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: (most * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Straight into the memory the card reads, without a list of our own.
pub fn write<T: Pod>(gpu: &Gpu, to: &wgpu::Buffer, things: &[T]) {
    let bytes: &[u8] = bytemuck::cast_slice(things);
    if let Some(size) = NonZeroU64::new(bytes.len() as u64)
        && let Some(mut view) = gpu.queue.write_buffer_with(to, 0, size)
    {
        view.copy_from_slice(bytes);
    }
}

pub fn target(
    gpu: &Gpu,
    label: &str,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    samples: u32,
) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}
