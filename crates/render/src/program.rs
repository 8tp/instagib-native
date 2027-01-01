//! Shaders that come whole from the web game: their text, what they read at each corner, and the
//! numbers they are given by name. Whoever draws one fills in the numbers it has asked for.

use aim_gpu::Gpu;
use ig_pack::{Pack, Part};
use serde::Deserialize;

use crate::make::{Blend, Kind, Manner, Pipe, Ways, buffer, shader};
use crate::math::{Mat4, set};
use crate::scene::COMMON;

#[derive(Clone, Debug, Deserialize)]
pub struct Attribute {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Number {
    name: String,
    at: usize,
}

/// As `blend` in `tools/export/finishes.ts` names them.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Blends {
    Add,
    Glow,
    Over,
    Normal,
    Bare,
}

impl Blends {
    fn blend(self) -> Blend {
        match self {
            Blends::Add => Blend::AddsAlpha,
            Blends::Glow => Blend::Adds,
            Blends::Over => Blend::Over,
            Blends::Normal => Blend::OverAlpha,
            Blends::Bare => Blend::Bare,
        }
    }
}

/// As `effect` in `tools/export/finishes.ts` writes one.
#[derive(Clone, Debug, Deserialize)]
pub struct Effect {
    pub name: String,
    wgsl: String,
    attributes: Vec<Attribute>,
    uniforms: Vec<Number>,
    bytes: usize,
    blend: Blends,
    side: String,
    depth: bool,
    values: Vec<f32>,
}

impl Effect {
    #[cfg(test)]
    pub fn text(&self) -> &str {
        &self.wgsl
    }
}

/// An effect's mesh: floats in the order its shader asks for them.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Plain {
    pub vertices: Part,
    pub indices: Option<Part>,
    pub count: u32,
}

/// A mesh on the graphics card. Floats in some order, and which corner comes when.
pub struct Mesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    pub count: u32,
}

impl Mesh {
    pub fn new(gpu: &Gpu, label: &str, vertices: &[f32], indices: &[u32]) -> Mesh {
        Mesh {
            vertices: buffer(gpu, label, wgpu::BufferUsages::VERTEX, vertices),
            indices: buffer(gpu, label, wgpu::BufferUsages::INDEX, indices),
            count: indices.len() as u32,
        }
    }

    pub fn plain<T: serde::de::DeserializeOwned>(gpu: &Gpu, pack: &Pack<T>, mesh: &Plain) -> Mesh {
        let in_order: Vec<u32>;
        let indices = match mesh.indices {
            Some(part) => pack.words(part),
            None => {
                in_order = (0..mesh.count).collect();
                &in_order
            }
        };
        Mesh::new(gpu, "effect", pack.floats(mesh.vertices), indices)
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, who: std::ops::Range<u32>) {
        self.draw_some(pass, self.count, who);
    }

    pub fn draw_some(&self, pass: &mut wgpu::RenderPass, count: u32, who: std::ops::Range<u32>) {
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..count, 0, who);
    }
}

/// `F` names the numbers that change from one picture to the next.
pub struct Program<F> {
    pipeline: Ways,
    feeds: Vec<(F, usize)>,
    values: Vec<f32>,
    /// It hides what is behind it, like a solid thing.
    pub solid: bool,
}

fn floats(kind: &str) -> wgpu::VertexFormat {
    match kind {
        "float" => wgpu::VertexFormat::Float32,
        "vec2" => wgpu::VertexFormat::Float32x2,
        "vec3" => wgpu::VertexFormat::Float32x3,
        _ => wgpu::VertexFormat::Float32x4,
    }
}

impl<F: Copy> Program<F> {
    /// `known` says which of the numbers we fill in by its name. The rest stay as the file has them.
    pub fn new(
        gpu: &Gpu,
        [frame, numbers]: [&wgpu::BindGroupLayout; 2],
        samples: u32,
        effect: &Effect,
        known: impl Fn(&str) -> Option<F>,
    ) -> Program<F> {
        let mut at = 0;
        let attributes: Vec<_> = (0..)
            .zip(&effect.attributes)
            .map(|(shader_location, a)| {
                let format = floats(&a.kind);
                let offset = at;
                at += format.size();
                wgpu::VertexAttribute { format, offset, shader_location }
            })
            .collect();
        let vertex = wgpu::VertexBufferLayout {
            array_stride: at,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        };
        let manner = Manner {
            blend: effect.blend.blend(),
            cull: (effect.side == "front").then_some(wgpu::Face::Back),
            writes_depth: effect.depth,
            compare: wgpu::CompareFunction::GreaterEqual,
            lies_on: false,
        };
        let code = shader(gpu, &effect.name, &[COMMON, &effect.wgsl]);
        let pipe = Pipe {
            gpu,
            label: &effect.name,
            groups: &[frame, numbers],
            shader: &code,
            entries: ["vertex", "fragment"],
            vertex: Some(vertex),
            kind: Kind::Own(manner),
            samples,
            constants: &[],
        };
        let mut values = effect.values.clone();
        values.resize(effect.bytes.div_ceil(4), 0.0);
        Program {
            pipeline: pipe.both(),
            feeds: effect.uniforms.iter().filter_map(|u| Some((known(&u.name)?, u.at / 4))).collect(),
            values,
            solid: effect.depth,
        }
    }
}

/// Most numbers that one program has.
const ROOM: usize = 1024;

/// The numbers of everything drawn with such programs in one picture.
pub struct Numbers {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    now: Vec<f32>,
    most: usize,
}

impl Numbers {
    pub fn layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
        gpu.device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("numbers"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: None,
                },
                count: None,
            }],
        })
    }

    pub fn new(gpu: &Gpu, layout: &wgpu::BindGroupLayout, most: usize) -> Numbers {
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("numbers"),
            size: (most * ROOM) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let part = wgpu::BufferBinding { buffer: &buffer, offset: 0, size: std::num::NonZeroU64::new(ROOM as u64) };
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("numbers"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(part) }],
        });
        Numbers { buffer, group, now: Vec::with_capacity(most * ROOM / 4), most }
    }

    pub fn clear(&mut self) {
        self.now.clear();
    }

    /// Room for one more drawing, filled in. None when there are too many.
    pub fn add<F: Copy>(&mut self, program: &Program<F>, mut fill: impl FnMut(F, &mut [f32])) -> Option<u32> {
        let at = self.now.len();
        if at >= self.most * ROOM / 4 || program.values.len() > ROOM / 4 {
            return None;
        }
        self.now.extend_from_slice(&program.values);
        for (feed, offset) in &program.feeds {
            fill(*feed, &mut self.now[at + offset..]);
        }
        self.now.resize(at + ROOM / 4, 0.0);
        Some((at * 4) as u32)
    }

    pub fn write(&self, gpu: &Gpu) {
        crate::make::write(gpu, &self.buffer, &self.now);
    }

    /// What comes next is drawn with this program and the numbers from there.
    pub fn with<F>(&self, pass: &mut wgpu::RenderPass, program: &Program<F>, at: u32) {
        self.with_placed(pass, program, &set([0.0; 3], crate::math::STILL, 1.0), at);
    }

    /// The same, for something that may be seen as in a mirror.
    pub fn with_placed<F>(&self, pass: &mut wgpu::RenderPass, program: &Program<F>, place: &Mat4, at: u32) {
        pass.set_pipeline(program.pipeline.of(place));
        pass.set_bind_group(1, &self.group, &[at]);
    }
}

#[cfg(test)]
pub mod tests {
    use wgpu::naga::{front::wgsl, valid};

    /// What is wrong with a shader, if anything is.
    pub fn sound(name: &str, parts: &[&str]) -> Option<String> {
        let text = parts.concat();
        let module = match wgsl::parse_str(&text) {
            Ok(module) => module,
            Err(e) => return Some(format!("{name}: {}", e.emit_to_string(&text))),
        };
        let checked =
            valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all()).validate(&module);
        checked.err().map(|e| format!("{name}: {}", e.emit_to_string(&text)))
    }
}
