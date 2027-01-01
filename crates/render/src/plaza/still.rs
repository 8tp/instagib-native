//! What stands there and never changes: the free shapes in the light of the map, the slide and the
//! slopes, lamps and tubes, wires, and the words on the signs.

use aim_gpu::Gpu;
use ig_pack::Pack;
use wgpu::BindingResource::{Sampler, TextureView};

use super::files::{Lit, SceneryHead};
use super::pipe::Own;
use super::{Kit, PAINTED};
use crate::make::{Blend, Kind, Manner, Picture, Pipe, Slot, buffer, group, layout, picture, shader, uniform};
use crate::map::{VERTEX, WALLS};
use crate::scene::COMMON;

const SCENERY: &str = include_str!("shaders/still.wgsl");

/// `new MeshStandardMaterial({ roughness: 0.5, metalness: 0.05, … })` of map.ts, as `Material` in
/// map.wgsl.
const PAINT: [[f32; 4]; 4] = [[1.0, 1.0, 1.0, 0.0], [0.0; 4], [0.0, 0.0, 0.5, 0.05], [0.0; 4]];

const TINTED: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 6 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
};
const SLOPE: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 9 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
};
const PLACE: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 3 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3],
};

struct Mesh {
    corners: wgpu::Buffer,
    count: u32,
}

impl Mesh {
    fn new(gpu: &Gpu, label: &str, corners: &[f32], wide: usize) -> Mesh {
        let count = (corners.len() / wide) as u32;
        Mesh { corners: buffer(gpu, label, wgpu::BufferUsages::VERTEX, corners), count }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass, [from, to]: [u32; 2]) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(from..to, 0..1);
    }

    fn all(&self, pass: &mut wgpu::RenderPass) {
        self.draw(pass, [0, self.count]);
    }
}

struct Pipes {
    lit: wgpu::RenderPipeline,
    lit_shadow: wgpu::RenderPipeline,
    slopes: wgpu::RenderPipeline,
    slopes_shadow: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    wires: wgpu::RenderPipeline,
    words: wgpu::RenderPipeline,
}

pub struct Still {
    pipes: Pipes,
    walls: wgpu::BindGroup,
    own: wgpu::BindGroup,
    shapes: (Mesh, Lit),
    hall: (Mesh, Lit),
    slopes: Mesh,
    glows: Mesh,
    neon: Mesh,
    wires: Mesh,
    words: Mesh,
    open: [u32; 2],
    shut: [u32; 2],
}

fn pipes(kit: &Kit, walls: &wgpu::BindGroupLayout, own: &wgpu::BindGroupLayout) -> Pipes {
    use wgpu::CompareFunction::{GreaterEqual, LessEqual};
    let Kit { gpu, frame, samples, .. } = *kit;
    let lit = shader(gpu, "plaza walls", &[COMMON, WALLS]);
    let text = shader(gpu, "plaza", &[COMMON, SCENERY]);
    let pipe = |label, groups, shader, entries, vertex, kind, samples| {
        Pipe { gpu, label, groups, shader, entries, vertex: Some(vertex), kind, samples, constants: &[] }.build()
    };
    let manner = Manner { blend: Blend::Covers, cull: None, writes_depth: true, compare: GreaterEqual, lies_on: false };
    let (both, sun) = (Kind::Own(manner), Kind::Own(Manner { compare: LessEqual, ..manner }));
    let words =
        Kind::Own(Manner { blend: Blend::OverAlpha, cull: Some(wgpu::Face::Back), writes_depth: false, ..manner });
    let (ours, theirs) = (&[frame, own], &[frame, walls]);
    Pipes {
        lit: pipe("plaza shapes", theirs, &lit, ["vertex", "lit"], VERTEX, Kind::Solid, samples),
        lit_shadow: pipe("plaza shapes' shadow", theirs, &lit, ["shadow", ""], VERTEX, Kind::Shadow, 1),
        slopes: pipe("plaza slopes", ours, &text, ["slope", "painted"], SLOPE, both, samples),
        slopes_shadow: pipe("plaza slopes' shadow", ours, &text, ["slope_shadow", ""], SLOPE, sun, 1),
        glow: pipe("plaza glows", ours, &text, ["tinted", "glowing"], TINTED, both, samples),
        words: pipe("plaza words", ours, &text, ["word", "written"], PAINTED, words, samples),
        wires: Own {
            label: "plaza wires",
            groups: ours,
            shader: &text,
            entries: ["wire", "glowing"],
            vertex: PLACE,
            samples,
            lines: true,
        }
        .build(gpu),
    }
}

impl Still {
    pub fn new(kit: &Kit, files: &Pack<SceneryHead>, light: &wgpu::TextureView) -> Still {
        use Slot::{Sampler as Smooth, Texture, Uniform};
        let gpu = kit.gpu;
        let head = &files.head;
        let plain = |pixels: [u8; 4]| {
            let format = wgpu::TextureFormat::Rgba8Unorm;
            picture(gpu, "plain", Picture { size: [1, 1], format, mips: false, pixels: &pixels })
        };
        let (white, level) = (plain([255; 4]), plain([128, 128, 255, 255]));
        let walls = layout(gpu, "plaza wall", &[Uniform, Texture, Texture, Texture, Texture, Smooth]);
        let own = layout(gpu, "plaza", &[Uniform, Texture, Smooth]);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let words = &head.words;
        let pixels = files.bytes(words.picture.pixels);
        let sheet = picture(gpu, "plaza words", Picture { size: words.picture.size, format, mips: true, pixels });
        let dim = if kit.rich { 1.0 } else { head.dim };
        let [r, g, b] = head.wire;
        let numbers = uniform(gpu, "plaza", &[[r, g, b, dim], [words.bright, 0.0, 0.0, 0.0]]);
        let mesh = |label, part, wide| Mesh::new(gpu, label, files.floats(part), wide);
        let material = uniform(gpu, "plaza paint", &PAINT);
        let parts = [
            material.as_entire_binding(),
            TextureView(&white),
            TextureView(&level),
            TextureView(&white),
            TextureView(light),
            Sampler(&kit.smooth),
        ];
        Still {
            pipes: pipes(kit, &walls, &own),
            walls: group(gpu, "plaza wall", &walls, &parts),
            own: group(gpu, "plaza", &own, &[numbers.as_entire_binding(), TextureView(&sheet), Sampler(&kit.smooth)]),
            shapes: (mesh("plaza shapes", head.shapes.vertices, 13), head.shapes),
            hall: (mesh("plaza hall", head.hall.vertices, 13), head.hall),
            slopes: mesh("plaza slopes", head.slopes, 9),
            glows: mesh("plaza glows", head.glows, 6),
            neon: mesh("plaza neon", head.neon, 6),
            wires: mesh("plaza wires", head.wires, 3),
            words: mesh("plaza words", words.vertices, 5),
            open: words.open,
            shut: words.shut,
        }
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(1, &self.walls, &[]);
        pass.set_pipeline(&self.pipes.lit_shadow);
        self.shapes.0.draw(pass, self.shapes.1.casts);
        pass.set_bind_group(1, &self.own, &[]);
        pass.set_pipeline(&self.pipes.slopes_shadow);
        self.slopes.all(pass);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, games: bool) {
        pass.set_bind_group(1, &self.walls, &[]);
        pass.set_pipeline(&self.pipes.lit);
        for (mesh, lit) in [&self.shapes, &self.hall] {
            mesh.draw(pass, lit.seen);
        }
        pass.set_bind_group(1, &self.own, &[]);
        pass.set_pipeline(&self.pipes.slopes);
        self.slopes.all(pass);
        pass.set_pipeline(&self.pipes.glow);
        self.glows.all(pass);
        if games {
            self.neon.all(pass);
        }
        pass.set_pipeline(&self.pipes.wires);
        self.wires.all(pass);
    }

    pub fn draw_words(&self, pass: &mut wgpu::RenderPass, games: bool) {
        pass.set_bind_group(1, &self.own, &[]);
        pass.set_pipeline(&self.pipes.words);
        self.words.draw(pass, if games { self.open } else { self.shut });
    }
}
