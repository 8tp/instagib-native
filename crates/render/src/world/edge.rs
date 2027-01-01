//! `src/game/world/edge-grid.ts`: over a low wall around a map the air is solid, and there is nothing
//! to see. Within a couple of metres a faint grid shows where it is, and a rail that ends on it
//! leaves a ring. Only the patch nearest to ourselves lights up, so it says nothing about where
//! anybody else is; the rings show what the beam already showed.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};

use crate::make::{Kind, Pipe, Slot, group, layout, shader, uniform};
use crate::scene::COMMON;

/// Metres from the wall.
const REACH: f32 = 2.6;
const HITS: usize = 6;
/// Seconds a ring lasts.
const RING: f32 = 0.7;

/// `Edge` in edge.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Numbers {
    /// The spot of the grid nearest to us, and how near that is, 0 to 1.
    near: [f32; 4],
    /// The inner faces of the walls: x, z, x, z.
    area: [f32; 4],
    /// From where to where they go on unseen, and the seconds.
    high: [f32; 4],
    /// Where, and how long ago: 0 to 1.
    hits: [[f32; 4]; HITS],
}

pub struct Edge {
    numbers: Numbers,
    next: usize,
    /// Which of the four is to be seen, by its number in the shader.
    shown: [bool; 4],
}

impl Edge {
    pub fn new(look: &ig_pack::Edge) -> Edge {
        let [x0, z0, x1, z1] = look.area;
        // A hair into the room.
        let area = [x0 + 0.02, z0 + 0.02, x1 - 0.02, z1 - 0.02];
        let numbers =
            Numbers { near: [0.0; 4], area, high: [look.from, look.to, 0.0, 0.0], hits: [[0.0, 0.0, 0.0, 1.0]; HITS] };
        Edge { numbers, next: 0, shown: [false; 4] }
    }

    /// How far a point is from each of the walls: the two along z, then the two along x.
    fn away(&self, at: [f32; 3]) -> [f32; 4] {
        let [x0, z0, x1, z1] = self.numbers.area;
        [at[0] - x0, at[0] - x1, at[2] - z0, at[2] - z1].map(f32::abs)
    }

    /// A rail that stopped there.
    pub fn shot(&mut self, to: [f32; 3]) {
        if to[1] > self.numbers.high[0] + 0.02 && self.away(to).iter().any(|d| *d < 0.12) {
            self.numbers.hits[self.next] = [to[0], to[1], to[2], 0.0];
            self.next = (self.next + 1) % HITS;
        }
    }

    /// For our own eye, if we are there ourselves.
    fn step(&mut self, dt: f32, eye: Option<[f32; 3]>) {
        let mut ringing = false;
        for hit in &mut self.numbers.hits {
            if hit[3] < 1.0 {
                hit[3] = (hit[3] + dt / RING).min(1.0);
                ringing |= hit[3] < 1.0;
            }
        }
        let from = self.numbers.high[0];
        let near = eye.filter(|e| e[1] > from - 1.2).and_then(|e| {
            let (wall, far) = self.away(e).into_iter().enumerate().min_by(|a, b| a.1.total_cmp(&b.1))?;
            (far < REACH).then_some((wall, far, e))
        });
        self.numbers.near[3] = 0.0;
        if let Some((wall, far, [x, y, z])) = near {
            let [x0, z0, x1, z1] = self.numbers.area;
            let at = [[x0, z], [x1, z], [x, z0], [x, z1]][wall];
            self.numbers.near = [at[0], y.max(from), at[1], 1.0 - (far - 0.6).max(0.0) / (REACH - 0.6)];
        }
        self.numbers.high[2] = (self.numbers.high[2] + dt) % 1000.0;
        self.shown = std::array::from_fn(|i| ringing || near.is_some_and(|n| n.0 == i));
    }
}

pub struct EdgeKit {
    parts: wgpu::BindGroupLayout,
    grid: wgpu::RenderPipeline,
}

impl EdgeKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> EdgeKit {
        let parts = layout(gpu, "edge", &[Slot::Uniform]);
        let shader = shader(gpu, "edge", &[COMMON, include_str!("../shaders/edge.wgsl")]);
        let (groups, entries, kind) = (&[frame, &parts], ["wall", "grid"], Kind::Glow);
        let grid =
            Pipe { gpu, label: "edge", groups, shader: &shader, entries, vertex: None, kind, samples, constants: &[] }
                .build();
        EdgeKit { parts, grid }
    }
}

pub struct Grid {
    pub edge: Edge,
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Grid {
    pub fn new(gpu: &Gpu, kit: &EdgeKit, edge: Edge) -> Grid {
        let numbers = uniform(gpu, "edge", &edge.numbers);
        Grid { edge, group: group(gpu, "edge", &kit.parts, &[numbers.as_entire_binding()]), numbers }
    }

    pub fn step(&mut self, gpu: &Gpu, dt: f32, eye: Option<[f32; 3]>) {
        self.edge.step(dt, eye);
        if self.edge.shown.contains(&true) {
            gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&self.edge.numbers));
        }
    }

    pub fn draw(&self, kit: &EdgeKit, pass: &mut wgpu::RenderPass) {
        for wall in (0..4).filter(|i| self.edge.shown[*i as usize]) {
            pass.set_pipeline(&kit.grid);
            pass.set_bind_group(1, &self.group, &[]);
            pass.draw(0..6, wall..wall + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge() -> Edge {
        Edge::new(&ig_pack::Edge { area: [-30.0, -20.0, 30.0, 20.0], from: 3.2, to: 26.0 })
    }

    #[test]
    fn only_the_wall_one_stands_at_lights_up() {
        let mut e = edge();
        e.step(0.01, Some([0.0, 6.0, 0.0]));
        assert_eq!(e.shown, [false; 4], "in the middle there is nothing");
        e.step(0.01, Some([5.0, 6.0, 18.4]));
        assert_eq!(e.shown, [false, false, false, true]);
        let [x, y, z, near] = e.numbers.near;
        assert_eq!([x, y, z], [5.0, 6.0, 19.98]);
        assert!((0.4..0.6).contains(&near), "{near}");
        e.step(0.01, Some([5.0, 1.6, 18.4]));
        assert_eq!(e.shown, [false; 4], "down there is a wall to be seen");
        e.step(0.01, None);
        assert_eq!(e.shown, [false; 4], "who watches has no edge to run into");
    }

    #[test]
    fn a_rail_leaves_a_ring_only_where_nothing_is_drawn() {
        let mut e = edge();
        e.shot([0.0, 2.0, 20.0]);
        e.shot([0.0, 9.0, 15.0]);
        e.step(0.01, None);
        assert_eq!(e.shown, [false; 4]);
        e.shot([0.0, 9.0, 20.0]);
        e.step(0.01, None);
        assert_eq!(e.shown, [true; 4]);
        for _ in 0..80 {
            e.step(0.01, None);
        }
        assert_eq!(e.shown, [false; 4], "gone after {RING} s");
    }
}
