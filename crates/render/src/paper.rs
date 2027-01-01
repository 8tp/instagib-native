//! What flies about after a shot: pieces of paper and paint, clouds, flashes, and what stays on the
//! walls. Whoever plays the match says where each of them is ([`Paper`]); here they are drawn.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};

use crate::make::{Ground, Kind, Picture, Pipe, Slot, buffer, group, layout, list, picture, shader, write};
use crate::math::{V3, cross, unit};
use crate::scene::COMMON;

/// Solid shapes, each about a metre before it is scaled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Thick paint, round in front (+z) and drawn out behind.
    Drop,
    /// A flat spike of one colour, along z.
    Dart,
    /// A splinter of whatever was struck.
    Chip,
    /// A scrap of paper.
    Flake,
    /// A streak of light, along z.
    Streak,
}

impl Shape {
    pub const COUNT: usize = 5;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Bit {
    /// Three rows, from the shape to the world.
    pub place: [[f32; 4]; 3],
    /// The last is filled in here.
    pub color: [f32; 4],
}

/// Something flat that faces us.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Facing {
    at: [f32; 4],
    color: [f32; 4],
    how: [f32; 4],
}

impl Facing {
    /// Dust, `size` across and turned by `turn`; cut out with a hard edge, or soft.
    pub fn cloud(at: V3, size: f32, turn: f32, color: V3, hard: bool) -> Facing {
        Facing::new(at, size, turn, color, [0.0, f32::from(u8::from(hard))])
    }

    fn new(at: V3, size: f32, turn: f32, color: V3, [kind, hard]: [f32; 2]) -> Facing {
        let (sin, cos) = turn.sin_cos();
        Facing {
            at: [at[0], at[1], at[2], size],
            color: [color[0], color[1], color[2], 1.0],
            how: [cos, sin, kind, hard],
        }
    }

    pub fn flash(at: V3, size: f32, turn: f32, color: V3, kind: Flash) -> Facing {
        Facing::new(at, size, turn, color, [kind as u8 as f32, 0.0])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flash {
    /// An uneven star cut out of paper.
    Star = 0,
    /// Soft light.
    Glow = 1,
    /// Streaks, a ring and a hard core.
    Burst = 2,
}

/// On a wall until it is old.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub at: V3,
    /// Half its size along the wall, the one way and the other.
    pub right: V3,
    pub up: V3,
    /// Below 0 it has not landed yet.
    pub age: f32,
    pub color: V3,
    /// Torn by a rail, or paint.
    pub hole: bool,
    pub seed: f32,
    /// The box it is on: it ends where that does.
    pub on: [V3; 2],
}

impl Mark {
    /// Seconds until nothing is left of it.
    pub fn lasts(hole: bool) -> f32 {
        if hole { 9.0 } else { 6.0 }
    }
}

/// A light that is there for a moment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pulse {
    pub at: V3,
    pub color: V3,
    /// Metres.
    pub reach: f32,
}

#[derive(Default)]
pub struct Paper {
    /// By [`Shape`].
    pub bits: [Vec<Bit>; Shape::COUNT],
    pub clouds: Vec<Facing>,
    /// Stars first, for they cover.
    pub stars: Vec<Facing>,
    pub lights: Vec<Facing>,
    pub marks: Vec<Mark>,
    pub pulses: [Pulse; 2],
}

impl Paper {
    pub fn clear(&mut self) {
        self.bits.iter_mut().for_each(Vec::clear);
        self.clouds.clear();
        self.stars.clear();
        self.lights.clear();
        self.marks.clear();
        self.pulses = Default::default();
    }
}

const MOST_BITS: usize = 3072;
const MOST_FACING: usize = 512;
pub const MOST_MARKS: usize = 96;
/// How much each shape glows by itself.
const GLOWS: [f32; Shape::COUNT] = [0.3, -1.0, 0.0, 0.14, 0.0];

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MarkNumbers([[f32; 4]; 6]);

pub struct Papers {
    solid: wgpu::RenderPipeline,
    streak: wgpu::RenderPipeline,
    cloud: wgpu::RenderPipeline,
    flash: wgpu::RenderPipeline,
    mark: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    shapes: wgpu::Buffer,
    /// The corners of each shape.
    corners: [std::ops::Range<u32>; Shape::COUNT],
    bits: wgpu::Buffer,
    facing: wgpu::Buffer,
    marks: wgpu::Buffer,
    now: Vec<Bit>,
    /// Which of them are of each shape.
    of: [std::ops::Range<u32>; Shape::COUNT],
    facing_now: Vec<Facing>,
    /// Clouds come first, then flashes.
    clouds: u32,
    marks_now: Vec<MarkNumbers>,
}

const VERTEX: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 6 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
};

impl Papers {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, ground: Ground) -> Papers {
        let parts = layout(gpu, "paper", &[Slot::Storage, Slot::Storage, Slot::Storage, Slot::Texture]);
        let code = shader(gpu, "paper", &[COMMON, include_str!("shaders/paper.wgsl")]);
        let pipe = |label, entries, vertex, kind| {
            let groups = &[frame, &parts];
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let bits = list::<Bit>(gpu, "bits", MOST_BITS);
        let facing = list::<Facing>(gpu, "facing", MOST_FACING);
        let marks = list::<MarkNumbers>(gpu, "marks", MOST_MARKS);
        let pixels = blots();
        let size = [BLOT as u32; 2];
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let blots = picture(gpu, "blots", Picture { size, format, mips: true, pixels: &pixels });
        let bindings = [
            bits.as_entire_binding(),
            facing.as_entire_binding(),
            marks.as_entire_binding(),
            wgpu::BindingResource::TextureView(&blots),
        ];
        let mut all: Vec<[V3; 2]> = Vec::new();
        let corners = [drop_shape(), dart(), chip(), flake(), block()].map(|shape| {
            let from = all.len() as u32;
            all.extend(shape);
            from..all.len() as u32
        });
        Papers {
            solid: pipe("paper", ["bit_vertex", "bit_fragment"], Some(VERTEX), ground.kind(Kind::Paper)),
            streak: pipe("streaks", ["streak_vertex", "streak_fragment"], Some(VERTEX), Kind::Glow),
            cloud: pipe("clouds", ["cloud_vertex", "cloud_fragment"], None, ground.kind(Kind::Cover)),
            flash: pipe("flashes", ["flash_vertex", "flash_fragment"], None, Kind::Cover),
            mark: pipe("marks", ["mark_vertex", "mark_fragment"], None, ground.kind(Kind::Mark)),
            group: group(gpu, "paper", &parts, &bindings),
            shapes: buffer(gpu, "paper shapes", wgpu::BufferUsages::VERTEX, all.as_flattened()),
            corners,
            bits,
            facing,
            marks,
            now: Vec::with_capacity(MOST_BITS),
            of: std::array::from_fn(|_| 0..0),
            facing_now: Vec::with_capacity(MOST_FACING),
            clouds: 0,
            marks_now: Vec::with_capacity(MOST_MARKS),
        }
    }

    pub fn set(&mut self, gpu: &Gpu, paper: &Paper) {
        self.now.clear();
        for (i, bits) in paper.bits.iter().enumerate() {
            let from = self.now.len();
            let glows = |b: &Bit| Bit { color: [b.color[0], b.color[1], b.color[2], GLOWS[i]], ..*b };
            self.now.extend(bits.iter().take(MOST_BITS - from).map(glows));
            self.of[i] = from as u32..self.now.len() as u32;
        }
        self.facing_now.clear();
        self.facing_now.extend(paper.clouds.iter().take(MOST_FACING / 2));
        self.clouds = self.facing_now.len() as u32;
        self.facing_now.extend(paper.stars.iter().chain(&paper.lights).take(MOST_FACING / 2));
        self.marks_now.clear();
        let with = |v: V3, w: f32| [v[0], v[1], v[2], w];
        self.marks_now.extend(paper.marks.iter().take(MOST_MARKS).map(|m| {
            let kind = f32::from(u8::from(!m.hole));
            let [low, high] = m.on;
            MarkNumbers([
                with(m.at, m.age),
                with(m.right, kind),
                with(m.up, m.seed),
                with(m.color, 0.0),
                with(low, 0.0),
                with(high, 0.0),
            ])
        }));
        write(gpu, &self.bits, &self.now);
        write(gpu, &self.facing, &self.facing_now);
        write(gpu, &self.marks, &self.marks_now);
    }

    /// Before the players, so that none of it ever hides one.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass) {
        if self.marks_now.is_empty() && self.now.is_empty() && self.clouds == 0 {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(&self.mark);
        pass.draw(0..6, 0..self.marks_now.len() as u32);
        pass.set_pipeline(&self.cloud);
        pass.draw(0..6, 0..self.clouds);
        pass.set_pipeline(&self.solid);
        pass.set_vertex_buffer(0, self.shapes.slice(..));
        for shape in [Shape::Chip, Shape::Flake, Shape::Drop, Shape::Dart] {
            self.draw_shape(pass, shape);
        }
    }

    /// After everything solid.
    pub fn draw_light(&self, pass: &mut wgpu::RenderPass) {
        let flashes = self.clouds..self.facing_now.len() as u32;
        let streaks = !self.of[Shape::Streak as usize].is_empty();
        if flashes.is_empty() && !streaks {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        if streaks {
            pass.set_pipeline(&self.streak);
            pass.set_vertex_buffer(0, self.shapes.slice(..));
            self.draw_shape(pass, Shape::Streak);
        }
        pass.set_pipeline(&self.flash);
        pass.draw(0..6, flashes);
    }

    fn draw_shape(&self, pass: &mut wgpu::RenderPass, shape: Shape) {
        let i = shape as usize;
        if !self.of[i].is_empty() {
            pass.draw(self.corners[i].clone(), self.of[i].clone());
        }
    }
}

// --- the shapes, as corners with their normals

/// A triangle with one normal.
fn face(t: [V3; 3]) -> [[V3; 2]; 3] {
    let edge = |i: usize| -> V3 { std::array::from_fn(|k| t[i][k] - t[0][k]) };
    let n = unit(cross(edge(1), edge(2)));
    t.map(|p| [p, n])
}

fn icosahedron() -> Vec<[V3; 3]> {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let p = [
        [-1.0, t, 0.0],
        [1.0, t, 0.0],
        [-1.0, -t, 0.0],
        [1.0, -t, 0.0],
        [0.0, -1.0, t],
        [0.0, 1.0, t],
        [0.0, -1.0, -t],
        [0.0, 1.0, -t],
        [t, 0.0, -1.0],
        [t, 0.0, 1.0],
        [-t, 0.0, -1.0],
        [-t, 0.0, 1.0],
    ]
    .map(unit);
    [
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ]
    .iter()
    .map(|f| f.map(|i: usize| p[i]))
    .collect()
}

fn chip() -> Vec<[V3; 2]> {
    icosahedron().iter().flat_map(|t| face(t.map(|p| p.map(|v| v * 0.5)))).collect()
}

fn drop_shape() -> Vec<[V3; 2]> {
    let middle = |a: V3, b: V3| unit(std::array::from_fn(|i| a[i] + b[i]));
    let mut out = Vec::new();
    for [a, b, c] in icosahedron() {
        let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
        for t in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
            out.extend(t.map(|n| {
                let p = n.map(|v| v * 0.5);
                let k = ((p[2] + 0.5) / 0.75).clamp(0.0, 1.0).powf(0.8);
                [[p[0] * k, p[1] * k, p[2]], n]
            }));
        }
    }
    out
}

fn dart() -> Vec<[V3; 2]> {
    let mut out = Vec::new();
    for (x, y, z) in
        [(1, 1, 1), (-1, 1, 1), (-1, -1, 1), (1, -1, 1), (1, 1, -1), (-1, 1, -1), (-1, -1, -1), (1, -1, -1)]
    {
        let (px, py, pz) = ([x as f32 * 0.5, 0.0, 0.0], [0.0, y as f32 * 0.5, 0.0], [0.0, 0.0, z as f32 * 0.5]);
        out.extend(face(if x * y * z > 0 { [px, py, pz] } else { [py, px, pz] }));
    }
    out
}

/// Seen from both sides.
fn flake() -> Vec<[V3; 2]> {
    let [a, b, c, d] = [[-0.5, -0.5, 0.0], [0.5, -0.5, 0.0], [0.5, 0.5, 0.0], [-0.5, 0.5, 0.0]];
    [[a, b, c], [a, c, d], [c, b, a], [d, c, a]].into_iter().flat_map(face).collect()
}

fn block() -> Vec<[V3; 2]> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for side in [-0.5f32, 0.5] {
            let at = |u: f32, v: f32| {
                let mut p = [0.0; 3];
                (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (side, u, v);
                p
            };
            let [a, b, c, d] = [at(-0.5, -0.5), at(0.5, -0.5), at(0.5, 0.5), at(-0.5, 0.5)];
            for t in if side > 0.0 { [[a, b, c], [a, c, d]] } else { [[c, b, a], [d, c, a]] } {
                out.extend(face(t));
            }
        }
    }
    out
}

const BLOT: usize = 128;

/// The same numbers every time.
fn chance(i: usize, k: f32) -> f32 {
    let s = ((i as f32 * 3.7 + 1.3) * 127.1 + (k * 9.1 + 0.4) * 311.7).sin() * 43_758.547;
    s - s.floor()
}

/// Two blots as distances to their edge: thin spatter thrown to the right, and a thick splat.
fn blots() -> Vec<u8> {
    // Each of round blobs: x, y, radius, how much longer than high.
    let mut splat = vec![[0.0, 0.0, 0.4, 1.0]];
    for i in 0..13 {
        let a = i as f32 / 13.0 * std::f32::consts::TAU + chance(i, 1.0) * 0.4;
        let r = 0.36 + chance(i, 2.0) * 0.2;
        splat.push([a.cos() * r, a.sin() * r, 0.07 + chance(i, 3.0) * 0.1, 1.0]);
        if i % 2 == 1 {
            splat.push([a.cos() * (r + 0.24), a.sin() * (r + 0.24), 0.03 + chance(i, 4.0) * 0.045, 1.0]);
        }
    }
    let mut spatter = vec![[-0.52, 0.0, 0.17, 1.5], [-0.3, 0.07, 0.12, 2.0], [-0.36, -0.1, 0.1, 1.8]];
    for i in 0..34 {
        let x = -0.45 + 1.3 * chance(i, 5.0).powf(0.8);
        let y = (chance(i, 6.0) - 0.5) * (0.35 + 0.85 * (x + 0.6) * 0.75);
        let r = (0.02 + 0.075 * chance(i, 7.0).powi(2)) * (1.15 - 0.5 * (x + 0.5));
        spatter.push([x, y, r, 1.4 + 2.2 * chance(i, 8.0)]);
    }
    let inside = |blobs: &[[f32; 4]], u: f32, v: f32, join: f32| {
        let near = |[x, y, r, k]: &[f32; 4]| ((r - ((u - x) / k).hypot(v - y)) * join).exp();
        (blobs.iter().map(near).sum::<f32>() + 1e-9).ln() / join
    };
    let mut pixels = Vec::with_capacity(BLOT * BLOT * 4);
    for y in 0..BLOT {
        for x in 0..BLOT {
            let [u, v] = [x, y].map(|i| (i as f32 + 0.5) / BLOT as f32 * 2.0 - 1.0);
            let r = 127.5 + inside(&spatter, u, v, 46.0) * 340.0;
            let g = 127.5 + inside(&splat, u, v, 26.0) * 300.0;
            pixels.extend([r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, 0, 255]);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::dot;

    #[test]
    fn every_side_faces_out() {
        for shape in [drop_shape(), dart(), chip(), block()] {
            for t in shape.as_chunks::<3>().0 {
                let n = face(t.map(|c| c[0]))[0][1];
                assert!(dot(n, t[0][0]) > 0.0, "{t:?}");
            }
        }
    }
}
