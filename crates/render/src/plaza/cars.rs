//! The market's cars, in the paint of their owners' robots: the robots' own shader, so every dye, pattern
//! and finish there is fits a car as well.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Pack, Part, Rgb};

use super::Kit;
use super::files::CarsHead;
use crate::figures::CORNER;
use crate::frame::with;
use crate::make::{Kind, Pipe, Slot, buffer, group, layout, list, shader, write};
use crate::math::{Mat4, rows};
use crate::robot::Paint;
use crate::scene::COMMON;

/// As many as the market has spots, and some.
const MOST: usize = 16;
/// The low graphics' cars glow so much less, where nothing takes the light and lets it shine.
const DIM: f32 = 0.42;

/// A car on its spot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Car {
    /// As [`super::Files::car`] says.
    pub kind: u8,
    pub at: Mat4,
    /// From near by one sees more of it.
    pub near: bool,
    pub paint: Paint,
}

/// `Person` in figures.wgsl: to that shader a car is somebody without bones.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Painted {
    color: [f32; 4],
    core: [f32; 4],
    slits: [f32; 4],
    rim: [f32; 4],
    fate: [f32; 4],
    dye: [f32; 4],
    finish: [f32; 4],
    abc: [[f32; 4]; 3],
    press: [f32; 4],
}

impl Painted {
    fn new(p: &Paint) -> Painted {
        // On something this large the same colour looks paler: a little deeper, and it is theirs again.
        let deep = |c: Rgb| c.map(|v| v.max(0.0).powf(1.45));
        let (plain, a) = (deep(p.color), deep(p.a));
        let first = if p.pattern[0] > 0.5 { a } else { plain };
        Painted {
            color: with(first, 0.0),
            core: [0.0, 0.0, 0.0, 0.1],
            slits: [0.0; 4],
            // A car needn't stand out as a player must.
            rim: with(first.map(|v| (v + (1.0 - v) * 0.1) * 0.5), 0.5),
            fate: [0.0; 4],
            dye: [p.pattern[0], p.pattern[1], p.pattern[2], 0.0],
            finish: [p.finish[0], p.finish[1], 0.0, 0.0],
            abc: [a, deep(p.b), deep(p.c)].map(|c| with(c, 0.0)),
            press: [1e3, 0.0, 0.0, 1.0],
        }
    }
}

struct Body {
    corners: wgpu::Buffer,
    count: u32,
}

pub struct Cars {
    /// From near by, and from far away.
    bodies: Vec<[Body; 2]>,
    pipe: wgpu::RenderPipeline,
    paints: wgpu::Buffer,
    places: wgpu::Buffer,
    group: wgpu::BindGroup,
    now: Vec<Car>,
}

impl Cars {
    pub fn new(kit: &Kit, files: &Pack<CarsHead>) -> Cars {
        let Kit { gpu, frame, samples, .. } = *kit;
        let parts = layout(gpu, "cars", &[Slot::Storage, Slot::Storage]);
        let text = [
            COMMON,
            include_str!("../shaders/figures.wgsl"),
            include_str!("../shaders/made/body_skin.wgsl"),
            include_str!("shaders/cars.wgsl"),
        ];
        let code = shader(gpu, "cars", &text);
        let constants = &[("DIM", if kit.rich { 1.0 } else { f64::from(DIM) })];
        let (groups, vertex, entries) = (&[frame, &parts], Some(CORNER), ["car_vertex", "car_fragment"]);
        let pipe =
            Pipe { gpu, label: "cars", groups, shader: &code, entries, vertex, kind: Kind::Solid, samples, constants };
        let paints = list::<Painted>(gpu, "cars' paint", MOST);
        let places = list::<[[f32; 4]; 3]>(gpu, "cars", MOST);
        let body = |part: Part| {
            let corners = files.floats(part).as_chunks::<16>().0;
            let flat = corners.iter().flat_map(|v| {
                let edges = (0..3).map(|k| if v[13 + k] > 0.5 { 32 << k } else { 0 }).sum::<u32>();
                v[..13].iter().map(|v| v.to_bits()).chain([edges])
            });
            let flat: Vec<u32> = flat.collect();
            Body { count: corners.len() as u32, corners: buffer(gpu, "car", wgpu::BufferUsages::VERTEX, &flat) }
        };
        Cars {
            bodies: files.head.cars.iter().map(|c| [body(c.near), body(c.far)]).collect(),
            pipe: pipe.build(),
            group: group(gpu, "cars", &parts, &[paints.as_entire_binding(), places.as_entire_binding()]),
            paints,
            places,
            now: Vec::with_capacity(MOST),
        }
    }

    pub fn set(&mut self, gpu: &Gpu, cars: &[Car]) {
        self.now.clear();
        self.now.extend(cars.iter().take(MOST).filter(|c| usize::from(c.kind) < self.bodies.len()));
        self.now.sort_unstable_by_key(|c| (c.kind, c.near));
        let paints: Vec<_> = self.now.iter().map(|c| Painted::new(&c.paint)).collect();
        let places: Vec<_> = self.now.iter().map(|c| rows(&c.at)).collect();
        write(gpu, &self.paints, &paints);
        write(gpu, &self.places, &places);
    }

    /// They take the sun's shadow and throw none, as in the web.
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.now.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(&self.pipe);
        let mut at = 0;
        for run in self.now.chunk_by(|a, b| (a.kind, a.near) == (b.kind, b.near)) {
            let who = at..at + run.len() as u32;
            at = who.end;
            let body = &self.bodies[usize::from(run[0].kind)][usize::from(!run[0].near)];
            pass.set_vertex_buffer(0, body.corners.slice(..));
            pass.draw(0..body.count, who);
        }
    }
}
