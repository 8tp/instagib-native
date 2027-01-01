//! `src/game/doors/view.ts`: a black sheet a hand's breadth into the wall, as if the room had simply
//! not been finished. It ripples when somebody goes through, on both sides at once, in the colour of
//! the light on the other side; and for the last moment before somebody comes out it shivers, so
//! nobody steps out of one unannounced. The same with every quality, and calm.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::Map;
use ig_sim::doors::{DoorWay, HALF, HEIGHT, transit};

use crate::make::{Blend, Kind, Manner, Pipe, Slot, group, layout, shader, uniform};
use crate::scene::COMMON;

/// Ripples at once over all the doors, and seconds one of them lasts.
const HITS: usize = 8;
const RIPPLE: f32 = 1.1;
/// Somebody who runs at a door stirs it on the far side: so many seconds and metres before.
const WARN_SECONDS: f64 = 0.4;
const WARN_METRES: f64 = 6.0;
/// The shader has room for so many.
const MOST: usize = ig_pack::MOST_WAYS;

struct Body {
    id: u64,
    at: [f64; 3],
    told: f64,
}

/// `Door` in door.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sheet {
    /// The middle of its foot. w: how much it stirs.
    at: [f32; 4],
    /// To the right as seen from the room, x and z.
    right: [f32; 4],
    glow: [f32; 4],
}

/// `Doors` in door.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    /// Seconds, how many, half the width, the height.
    now: [f32; 4],
    /// Across, up, seconds since, and which door.
    hits: [[f32; 4]; HITS],
    sheets: [Sheet; MOST],
}

/// What goes on at the doors.
pub struct Doors {
    ways: Vec<DoorWay>,
    bodies: Vec<Body>,
    numbers: Numbers,
    next: usize,
    want: [f32; MOST],
    seconds: f64,
}

impl Doors {
    pub fn new(map: &Map) -> Option<Doors> {
        let look = map.looks.doors.as_ref()?;
        let mut ways = map.arena().ways;
        ways.truncate(MOST);
        let mut numbers = Numbers { hits: [[0.0, 0.0, 9.0, -9.0]; HITS], ..Numbers::zeroed() };
        numbers.now = [0.0, ways.len() as f32, look.half, look.height];
        for ((sheet, way), glow) in numbers.sheets.iter_mut().zip(&ways).zip(&look.glow) {
            let ([x, y, z], [ox, oz]) = (way.from.at, way.from.out);
            let deep = f64::from(look.black);
            sheet.at = [(x - ox * deep) as f32, y as f32, (z - oz * deep) as f32, 0.0];
            sheet.right = [oz as f32, -ox as f32, 0.0, 0.0];
            sheet.glow = [glow[0], glow[1], glow[2], 0.0];
        }
        Some(Doors { ways, bodies: Vec::with_capacity(32), numbers, next: 0, want: [0.0; MOST], seconds: 0.0 })
    }

    /// Where somebody is seen to be, once a picture.
    pub fn body(&mut self, id: u64, at: [f64; 3], alive: bool) {
        let Some(i) = self.bodies.iter().position(|b| b.id == id) else {
            if alive {
                self.bodies.push(Body { id, at, told: self.seconds });
            }
            return;
        };
        if !alive {
            self.bodies.swap_remove(i);
            return;
        }
        let b = &mut self.bodies[i];
        // Whoever moves in steps of the simulation stands still in between.
        if b.at == at && self.seconds - b.told < 0.05 {
            return;
        }
        let (was, dt) = (std::mem::replace(&mut b.at, at), self.seconds - b.told);
        b.told = self.seconds;
        if dt <= 0.0 || dt > 0.5 {
            return;
        }
        if let Some(gone) = transit(&self.ways, was, at, 0.4) {
            self.ripple(gone.way.index, gone.at);
            self.ripple(gone.way.index ^ 1, gone.out);
            return;
        }
        let speed = [(at[0] - was[0]) / dt, (at[2] - was[2]) / dt];
        for (i, way) in self.ways.iter().enumerate() {
            let (door, [ox, oz]) = (way.from, way.from.out);
            let out = door.out_of(at);
            if !(-0.2..=WARN_METRES).contains(&out) || (at[1] - door.at[1]).abs() > HEIGHT {
                continue;
            }
            let fast = -(speed[0] * ox + speed[1] * oz);
            if fast < 3.0 || out / fast > WARN_SECONDS {
                continue;
            }
            // Will they be in the frame by then?
            let soon = out / fast;
            let [x, z] = [at[0] + speed[0] * soon - door.at[0], at[2] + speed[1] * soon - door.at[2]];
            if (x * oz - z * ox).abs() <= HALF + 0.3 {
                let want = &mut self.want[i ^ 1];
                *want = want.max((1.0 - 0.6 * soon / WARN_SECONDS) as f32);
            }
        }
    }

    fn ripple(&mut self, way: usize, at: [f64; 3]) {
        let door = self.ways[way].from;
        let across = (at[0] - door.at[0]) * door.out[1] - (at[2] - door.at[2]) * door.out[0];
        self.numbers.hits[self.next] = [across as f32, (at[1] - door.at[1] + 1.0) as f32, 0.0, way as f32];
        self.next = (self.next + 1) % HITS;
    }

    fn step(&mut self, dt: f32) {
        self.seconds += f64::from(dt);
        self.numbers.now[0] = (self.seconds % 1000.0) as f32;
        for hit in &mut self.numbers.hits {
            hit[2] += dt;
            if hit[2] > RIPPLE {
                (hit[2], hit[3]) = (9.0, -9.0);
            }
        }
        for (sheet, want) in self.numbers.sheets.iter_mut().zip(&mut self.want) {
            let stir = &mut sheet.at[3];
            let quick = if *want > *stir { 22.0 } else { 6.0 };
            *stir += (*want - *stir) * (1.0 - (-quick * dt).exp());
            *want = 0.0;
        }
        self.bodies.retain(|b| self.seconds - b.told < 1.0);
    }
}

pub struct DoorKit {
    parts: wgpu::BindGroupLayout,
    sheet: wgpu::RenderPipeline,
}

impl DoorKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> DoorKit {
        let parts = layout(gpu, "doors", &[Slot::Uniform]);
        let shader = shader(gpu, "doors", &[COMMON, include_str!("../shaders/door.wgsl")]);
        // One may look at it from behind, out of the wall.
        let manner = Manner { blend: Blend::Covers, cull: None, writes_depth: true, ..Kind::Solid.manner() };
        let sheet = Pipe {
            gpu,
            label: "doors",
            groups: &[frame, &parts],
            shader: &shader,
            entries: ["sheet", "ripples"],
            vertex: None,
            kind: Kind::Own(manner),
            samples,
            constants: &[],
        }
        .build();
        DoorKit { parts, sheet }
    }
}

/// The doors of one map, for the card.
pub struct Sheets {
    pub doors: Doors,
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Sheets {
    pub fn new(gpu: &Gpu, kit: &DoorKit, doors: Doors) -> Sheets {
        let numbers = uniform(gpu, "doors", &doors.numbers);
        Sheets { doors, group: group(gpu, "doors", &kit.parts, &[numbers.as_entire_binding()]), numbers }
    }

    pub fn step(&mut self, gpu: &Gpu, dt: f32) {
        self.doors.step(dt);
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&self.doors.numbers));
    }

    pub fn draw(&self, kit: &DoorKit, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&kit.sheet);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..6, 0..self.doors.ways.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use ig_sim::doors::{Door, door_ways};

    use super::*;

    fn doors() -> Doors {
        // Two doors, the first looks along +z, the second along +x.
        let pair = [Door { at: [0.0; 3], out: [0.0, 1.0] }, Door { at: [40.0, 6.0, 0.0], out: [1.0, 0.0] }];
        Doors {
            ways: door_ways(&[pair]),
            bodies: Vec::new(),
            numbers: Numbers { hits: [[0.0, 0.0, 9.0, -9.0]; HITS], ..Numbers::zeroed() },
            next: 0,
            want: [0.0; MOST],
            seconds: 0.0,
        }
    }

    /// Runs at the first door, so many pictures a second, and through it.
    fn run(rate: f64) -> (Vec<(f64, f32)>, [[f32; 4]; HITS]) {
        let (mut doors, mut stirs) = (doors(), Vec::new());
        let speed = 10.0;
        for i in 0..rate as usize {
            let z = 5.0 - i as f64 / rate * speed;
            let through = z < -0.1;
            let at = if through { doors.ways[0].carried([0.4, 0.0, z]) } else { [0.4, 0.0, z] };
            doors.body(7, at, true);
            doors.step((1.0 / rate) as f32);
            stirs.push((z, doors.numbers.sheets[1].at[3]));
            if through {
                return (stirs, doors.numbers.hits);
            }
        }
        panic!("never got there");
    }

    #[test]
    fn a_door_stirs_before_somebody_comes_out_and_ripples_when_they_do() {
        for rate in [60.0, 560.0] {
            let (stirs, hits) = run(rate);
            let at = |z: f64| stirs.iter().find(|s| s.0 <= z).expect("went by there").1;
            assert_eq!(at(4.2), 0.0, "further than 0.4 s away");
            assert!((0.5..0.9).contains(&at(0.5)), "{rate}: {}", at(0.5));
            let [near, far] = [hits[0], hits[1]];
            assert_eq!([near[3], far[3]], [0.0, 1.0], "both sheets ripple");
            assert!((near[0] - 0.4).abs() < 1e-3 && (near[1] - 1.0).abs() < 1e-3, "where the body went in: {near:?}");
        }
    }

    #[test]
    fn who_walks_by_stirs_nothing() {
        let mut doors = doors();
        for i in 0..60 {
            doors.body(7, [-3.0 + f64::from(i) * 0.1, 0.0, 1.5], true);
            doors.step(1.0 / 60.0);
            assert!(doors.numbers.sheets[1].at[3] < 1e-6);
        }
    }
}
