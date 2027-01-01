//! What only some finishers and spawns throw about. The rest of them is in `paper.rs`.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};

use crate::make::{Blend, Kind, Manner, Pipe, Slot, buffer, group, layout, list, shader, write};
use crate::math::{V3, cross, unit};
use crate::scene::COMMON;

/// Each about a metre before it is scaled. Its number is the one in things.wgsl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Its edges glow.
    Cube = 0,
    /// A bowling pin, standing round its middle.
    Pin = 1,
    /// The side of a cardboard box with its flap, standing on its lower edge.
    Panel = 2,
    /// A speck of light with 20 sides, one metre from its middle to its corners.
    Ball = 4,
    /// A thin ring of light round z, a metre from its middle.
    Hoop = 5,
    /// The same, flat and soft: brightest at 0.31 of its width.
    Ring = 6,
    /// Light standing on end, round y.
    Column = 7,
}

const FORMS: [Form; 7] = [Form::Cube, Form::Pin, Form::Panel, Form::Ball, Form::Hoop, Form::Ring, Form::Column];
/// The first so many are solid.
const SOLID: usize = 3;

impl Form {
    fn place(self) -> usize {
        // The outside of a box has a number of its own.
        if self as usize > 2 { self as usize - 1 } else { self as usize }
    }
}

/// Something in the air: three rows from its shape to the world, and its colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Put {
    place: [[f32; 4]; 3],
    color: [f32; 4],
}

/// A bolt between two points, as points with how wide and how bright it is there.
pub const JOINTS: usize = 10;

#[derive(Clone, Copy, Debug)]
pub struct Bolt {
    pub at: [V3; JOINTS],
    pub color: V3,
    /// Metres, in its middle.
    pub wide: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Spark([[f32; 4]; 6]);

pub struct Things {
    by_form: [Vec<Put>; FORMS.len()],
    sparks: Vec<Spark>,
}

/// At once, of all forms together. More are not missed.
const MOST: usize = 640;
const MOST_SPARKS: usize = 24 * (JOINTS - 1);

fn with(v: V3, w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

impl Default for Things {
    /// With room for what there usually is, so that none has to be found in the middle of a match.
    fn default() -> Things {
        Things { by_form: FORMS.map(|_| Vec::with_capacity(256)), sparks: Vec::with_capacity(MOST_SPARKS) }
    }
}

impl Things {
    pub fn clear(&mut self) {
        self.by_form.iter_mut().for_each(Vec::clear);
        self.sparks.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.sparks.is_empty() && self.by_form.iter().all(Vec::is_empty)
    }

    pub fn put(&mut self, form: Form, place: [[f32; 4]; 3], color: V3) {
        self.by_form[form.place()].push(Put { place, color: with(color, form as u8 as f32) });
    }

    pub fn bolt(&mut self, b: &Bolt) {
        let last = JOINTS - 1;
        let way = |i: usize| -> V3 {
            let (from, to) = (b.at[i.saturating_sub(1)], b.at[(i + 1).min(last)]);
            unit(std::array::from_fn(|k| to[k] - from[k]))
        };
        let wide = |i: usize| b.wide * (1.0 - 0.5 * (i as f32 / last as f32 - 0.5).abs());
        for i in 0..last {
            let color = with(b.color, 0.0);
            let (a, c) = (with(b.at[i], wide(i)), with(b.at[i + 1], wide(i + 1)));
            self.sparks.push(Spark([a, c, with(way(i), 0.0), with(way(i + 1), 0.0), color, color]));
        }
    }
}

type Corner = [f32; 8];

const VERTEX: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 8 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
};

pub struct ThingKit {
    solid: wgpu::RenderPipeline,
    outside: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    /// For rings on a floor: what is painted on it lies nearer by a hair, and so must they.
    flat: wgpu::RenderPipeline,
    spark: wgpu::RenderPipeline,
    parts: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    shapes: wgpu::Buffer,
    corners: [std::ops::Range<u32>; FORMS.len()],
    things: wgpu::Buffer,
    sparks: wgpu::Buffer,
    now: Vec<Put>,
    of: [std::ops::Range<u32>; FORMS.len()],
    sparks_now: u32,
}

impl ThingKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> ThingKit {
        let parts = layout(gpu, "things", &[Slot::Storage, Slot::Storage]);
        let code = shader(gpu, "things", &[COMMON, include_str!("shaders/things.wgsl")]);
        let pipe = |label, entries, vertex, kind, outer: f64| {
            let (groups, constants) = (&[frame, &parts], &[("OUTER", outer)]);
            // Those for lightning know nothing of boxes.
            let constants: &[_] = if vertex { constants } else { &[] };
            let vertex = vertex.then_some(VERTEX);
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants }.build()
        };
        let compare = wgpu::CompareFunction::GreaterEqual;
        // Like paper: whoever is drawn later is drawn over it.
        let paper =
            Kind::Own(Manner { blend: Blend::Covers, cull: None, writes_depth: false, compare, lies_on: false });
        let solid = ["solid_vertex", "solid_fragment"];
        let shine = ["light_vertex", "light_fragment"];
        let on_floor = Kind::Own(Manner { lies_on: true, ..Kind::Glow.manner() });
        let things = list::<Put>(gpu, "things", MOST);
        let sparks = list::<Spark>(gpu, "sparks", MOST_SPARKS);
        let mut all: Vec<Corner> = Vec::new();
        let corners = FORMS.map(|form| {
            let from = all.len() as u32;
            all.extend(shape(form));
            from..all.len() as u32
        });
        ThingKit {
            solid: pipe("things", solid, true, paper, 0.0),
            outside: pipe("outsides", solid, true, paper, 1.0),
            light: pipe("light", shine, true, Kind::Glow, 0.0),
            flat: pipe("rings", shine, true, on_floor, 0.0),
            spark: pipe("lightning", ["spark_vertex", "spark_fragment"], false, Kind::Glow, 0.0),
            group: group(gpu, "things", &parts, &[things.as_entire_binding(), sparks.as_entire_binding()]),
            parts,
            shapes: buffer(gpu, "things' shapes", wgpu::BufferUsages::VERTEX, all.as_flattened()),
            corners,
            things,
            sparks,
            now: Vec::with_capacity(MOST),
            of: std::array::from_fn(|_| 0..0),
            sparks_now: 0,
        }
    }

    /// The same once more, for another picture.
    pub fn again(&self, gpu: &Gpu) -> ThingKit {
        let things = list::<Put>(gpu, "things", MOST);
        let sparks = list::<Spark>(gpu, "sparks", MOST_SPARKS);
        ThingKit {
            solid: self.solid.clone(),
            outside: self.outside.clone(),
            light: self.light.clone(),
            flat: self.flat.clone(),
            spark: self.spark.clone(),
            group: group(gpu, "things", &self.parts, &[things.as_entire_binding(), sparks.as_entire_binding()]),
            parts: self.parts.clone(),
            shapes: self.shapes.clone(),
            corners: self.corners.clone(),
            things,
            sparks,
            now: Vec::with_capacity(MOST),
            of: std::array::from_fn(|_| 0..0),
            sparks_now: 0,
        }
    }

    pub fn set(&mut self, gpu: &Gpu, all: &Things) {
        self.now.clear();
        for (of, some) in self.of.iter_mut().zip(&all.by_form) {
            let from = self.now.len();
            self.now.extend(some.iter().take(MOST - from));
            *of = from as u32..self.now.len() as u32;
        }
        let sparks = &all.sparks[..all.sparks.len().min(MOST_SPARKS)];
        self.sparks_now = sparks.len() as u32;
        write(gpu, &self.things, &self.now);
        write(gpu, &self.sparks, sparks);
    }

    fn some(&self, pass: &mut wgpu::RenderPass, form: Form, corners: std::ops::Range<u32>) {
        let who = self.of[form.place()].clone();
        if !who.is_empty() {
            pass.draw(corners, who);
        }
    }

    /// Before the players, so that none of it ever hides one.
    pub fn draw_solid(&self, pass: &mut wgpu::RenderPass) {
        if self.of[..SOLID].iter().all(|o| o.is_empty()) {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_vertex_buffer(0, self.shapes.slice(..));
        pass.set_pipeline(&self.solid);
        for form in [Form::Cube, Form::Pin] {
            self.some(pass, form, self.corners[form.place()].clone());
        }
        // Flap, wall, flap: from inside the flap is behind the wall, from outside before it.
        let c = self.corners[Form::Panel.place()].clone();
        self.some(pass, Form::Panel, c.start..c.end - 6);
        pass.set_pipeline(&self.outside);
        self.some(pass, Form::Panel, c.start + 6..c.end);
    }

    /// After everything solid.
    pub fn draw_light(&self, pass: &mut wgpu::RenderPass) {
        let rings = self.of[SOLID..].iter().any(|o| !o.is_empty());
        if !rings && self.sparks_now == 0 {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        if rings {
            pass.set_pipeline(&self.light);
            pass.set_vertex_buffer(0, self.shapes.slice(..));
            for form in FORMS[SOLID..].iter().filter(|f| **f != Form::Ring) {
                self.some(pass, *form, self.corners[form.place()].clone());
            }
            pass.set_pipeline(&self.flat);
            self.some(pass, Form::Ring, self.corners[Form::Ring.place()].clone());
        }
        if self.sparks_now > 0 {
            pass.set_pipeline(&self.spark);
            pass.draw(0..6, 0..self.sparks_now);
        }
    }
}

// --- the shapes

fn corner(p: V3, n: V3, uv: [f32; 2]) -> Corner {
    [p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1]]
}

fn shape(form: Form) -> Vec<Corner> {
    match form {
        Form::Cube => cube(),
        Form::Pin => turned(&PIN, 10),
        Form::Panel => panel(),
        Form::Ball => ball(),
        Form::Hoop => hoop(),
        Form::Ring => {
            let at = |x: f32, y: f32| corner([x, y, 0.0], [0.0, 0.0, 1.0], [x + 0.5, y + 0.5]);
            let [a, b, c, d] = [at(-0.5, -0.5), at(0.5, -0.5), at(0.5, 0.5), at(-0.5, 0.5)];
            vec![a, b, c, a, c, d]
        }
        // A little narrower at its top.
        Form::Column => turned(&[[1.0, -0.5], [0.7, 0.5]], 12),
    }
}

fn cube() -> Vec<Corner> {
    let mut out = Vec::new();
    for axis in 0..3 {
        for side in [-0.5f32, 0.5] {
            let at = |u: f32, v: f32| {
                let (mut p, mut n) = ([0.0; 3], [0.0; 3]);
                (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (side, u, v);
                n[axis] = side * 2.0;
                corner(p, n, [u + 0.5, v + 0.5])
            };
            let [a, b, c, d] = [at(-0.5, -0.5), at(0.5, -0.5), at(0.5, 0.5), at(-0.5, 0.5)];
            out.extend(if side > 0.0 { [a, b, c, a, c, d] } else { [c, b, a, d, c, a] });
        }
    }
    out
}

/// How far out it is at each height (`pinGeometry` in fx-pool.ts).
const PIN: [[f32; 2]; 11] = [
    [0.0, -0.5],
    [0.075, -0.5],
    [0.13, -0.38],
    [0.158, -0.2],
    [0.14, -0.03],
    [0.085, 0.16],
    [0.062, 0.26],
    [0.072, 0.35],
    [0.084, 0.42],
    [0.06, 0.485],
    [0.0, 0.5],
];

/// A line of points turned round y. The second number of its picture runs along the line.
fn turned(line: &[[f32; 2]], sides: usize) -> Vec<Corner> {
    let slope = |i: usize| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
        let (dr, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = dr.hypot(dy).max(1e-6);
        [dy / long, -dr / long]
    };
    let at = |i: usize, k: usize| {
        let (sin, cos) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
        let ([r, y], [nr, ny]) = (line[i], slope(i));
        let uv = [k as f32 / sides as f32, i as f32 / (line.len() - 1) as f32];
        corner([r * sin, y, r * cos], [nr * sin, ny, nr * cos], uv)
    };
    let mut out = Vec::new();
    for i in 0..line.len() - 1 {
        for k in 0..sides {
            let [a, b, c, d] = [at(i, k), at(i, k + 1), at(i + 1, k + 1), at(i + 1, k)];
            out.extend([a, b, c, a, c, d]);
        }
    }
    out
}

/// Its flap, its wall, and its flap again. The flap hangs outwards, which is +z.
fn panel() -> Vec<Corner> {
    let quad = |p: [V3; 4], uv: [[f32; 2]; 4]| {
        let edge = |i: usize| -> V3 { std::array::from_fn(|k| p[i][k] - p[0][k]) };
        let n = unit(cross(edge(1), edge(2)));
        [0, 1, 2, 0, 2, 3].map(|i| corner(p[i], n, uv[i]))
    };
    let wall = quad(
        [[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.5, 1.0, 0.0], [-0.5, 1.0, 0.0]],
        [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]],
    );
    let flap = quad(
        [[-0.5, 1.0, 0.0], [-0.47, 0.86, 0.4], [0.47, 0.86, 0.4], [0.5, 1.0, 0.0]],
        [[0.1, 0.9], [0.1, 0.98], [0.9, 0.98], [0.9, 0.9]],
    );
    [flap, wall, flap].concat()
}

fn hoop() -> Vec<Corner> {
    const ROUND: usize = 32;
    const THICK: usize = 8;
    const WIDE: f32 = 0.08;
    let at = |i: usize, k: usize| {
        let (s, c) = (i as f32 / ROUND as f32 * std::f32::consts::TAU).sin_cos();
        let (t, d) = (k as f32 / THICK as f32 * std::f32::consts::TAU).sin_cos();
        let r = 1.0 + WIDE * d;
        corner([r * c, r * s, WIDE * t], [d * c, d * s, t], [0.0; 2])
    };
    let mut out = Vec::new();
    for i in 0..ROUND {
        for k in 0..THICK {
            let [a, b, c, d] = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
            out.extend([a, b, c, a, c, d]);
        }
    }
    out
}

fn ball() -> Vec<Corner> {
    let t = (1.0 + 5f32.sqrt()) / 2.0;
    let mut p = Vec::new();
    for (a, b) in [(1.0, t), (-1.0, t), (1.0, -t), (-1.0, -t)] {
        p.extend([[a, b, 0.0], [0.0, a, b], [b, 0.0, a]].map(unit));
    }
    let near = |a: V3, b: V3| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>() < 1.2;
    let mut out = Vec::new();
    for i in 0..p.len() {
        for j in i + 1..p.len() {
            for k in j + 1..p.len() {
                if !(near(p[i], p[j]) && near(p[j], p[k]) && near(p[i], p[k])) {
                    continue;
                }
                let edge = |a: V3, b: V3| -> V3 { std::array::from_fn(|n| b[n] - a[n]) };
                let n = unit(cross(edge(p[i], p[j]), edge(p[i], p[k])));
                let out_way = (0..3).map(|c| n[c] * p[i][c]).sum::<f32>() > 0.0;
                let all = if out_way { [p[i], p[j], p[k]] } else { [p[i], p[k], p[j]] };
                out.extend(all.map(|q| corner(q, q, [0.0; 2])));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_side_faces_out() {
        for form in [Form::Cube, Form::Pin, Form::Ball, Form::Column] {
            let all = shape(form);
            assert!(all.len().is_multiple_of(3) && !all.is_empty());
            for t in all.as_chunks::<3>().0 {
                let p = t.map(|c| [c[0], c[1], c[2]]);
                let edge = |i: usize| -> V3 { std::array::from_fn(|k| p[i][k] - p[0][k]) };
                let n = cross(edge(1), edge(2));
                // What is as thin as a line at its end has no side there.
                if n.iter().all(|v| v.abs() < 1e-7) {
                    continue;
                }
                let middle: V3 = std::array::from_fn(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0);
                let out = if form == Form::Column { [middle[0], 0.0, middle[2]] } else { middle };
                assert!((0..3).map(|k| n[k] * out[k]).sum::<f32>() > 0.0, "{form:?} {p:?}");
            }
        }
        assert_eq!(shape(Form::Ball).len(), 60);
    }
}
