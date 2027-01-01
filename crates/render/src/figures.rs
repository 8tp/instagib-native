//! Everybody else.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Character, Gun, Pack};

use crate::held::{Charge, FinishNumbers, GUN_VERTEX};
use crate::make::{Kind, Pipe, Slot, buffer, group, layout, list, shader, uniform, write};
use crate::math::Mat4;
use crate::pose::{BONES, Clips, Pose};
use crate::scene::COMMON;

/// Somebody, as they are to be drawn.
#[derive(Clone, Copy, Debug)]
pub struct Figure {
    pub feet: [f32; 3],
    pub vel: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    /// 0 on the ground, 1 off it.
    pub air: f32,
    /// Metres run.
    pub run: f32,
    pub color: [f32; 3],
    /// Shots pass through.
    pub safe: bool,
    /// Seconds since their last shot.
    pub since_shot: f32,
}

/// Somebody who is no more: the same body, each bone going its own way.
#[derive(Clone, Debug)]
pub struct Wreck {
    pub bones: Pose,
    pub color: [f32; 3],
    /// Light from within.
    pub glow: [f32; 3],
    /// 0 to 1.
    pub burnt: f32,
}

/// The server lets fewer into a room. Those who were just shot come on top.
const MOST: usize = 32;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Person {
    color: [f32; 4],
    gun: Mat4,
    charge: Charge,
    fate: [f32; 4],
}

pub struct Figures {
    clips: Clips,
    accents: [[f32; 3]; 2],
    body: wgpu::RenderPipeline,
    body_shadow: wgpu::RenderPipeline,
    gun: wgpu::RenderPipeline,
    gun_shadow: wgpu::RenderPipeline,
    group: wgpu::BindGroup,
    people: wgpu::Buffer,
    bones: wgpu::Buffer,
    body_model: (wgpu::Buffer, u32),
    gun_model: (wgpu::Buffer, u32),
    now: Vec<Person>,
    poses: Vec<Pose>,
    /// How many of them hold a gun.
    alive: u32,
}

const BODY_VERTEX: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 17 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Float32x3, 5 => Float32
    ],
};

impl Figures {
    pub fn new(
        gpu: &Gpu,
        frame: &wgpu::BindGroupLayout,
        samples: u32,
        body: &Pack<Character>,
        gun: &Pack<Gun>,
    ) -> Figures {
        let parts = layout(gpu, "figures", &[Slot::Storage, Slot::Storage, Slot::Uniform]);
        let code = [COMMON, include_str!("shaders/guns.wgsl"), include_str!("shaders/figures.wgsl")];
        let code = shader(gpu, "figures", &code);
        let pipe = |label, entries, vertex, kind, samples| {
            let groups = &[frame, &parts];
            Pipe { gpu, label, groups, shader: &code, entries, vertex: Some(vertex), kind, samples, constants: &[] }
                .build()
        };
        let people = list::<Person>(gpu, "people", MOST);
        let bones = list::<Pose>(gpu, "bones", MOST);
        let finish = uniform(gpu, "finish", &FinishNumbers::new(&gun.head));
        let bindings = [people.as_entire_binding(), bones.as_entire_binding(), finish.as_entire_binding()];
        let vertices = body.floats(body.head.vertices);
        let low = gun.floats(gun.head.low.vertices);
        Figures {
            clips: Clips::new(body),
            accents: [gun.head.accent, gun.head.accent_hot],
            body: pipe("body", ["body_vertex", "body_fragment"], BODY_VERTEX, Kind::Solid, samples),
            body_shadow: pipe("body shadow", ["body_shadow", ""], BODY_VERTEX, Kind::Shadow, 1),
            gun: pipe("their gun", ["gun_vertex", "gun_fragment"], GUN_VERTEX, Kind::Solid, samples),
            gun_shadow: pipe("gun shadow", ["gun_shadow", ""], GUN_VERTEX, Kind::Shadow, 1),
            group: group(gpu, "figures", &parts, &bindings),
            people,
            bones,
            body_model: (buffer(gpu, "body", wgpu::BufferUsages::VERTEX, vertices), (vertices.len() / 17) as u32),
            gun_model: (buffer(gpu, "low gun", wgpu::BufferUsages::VERTEX, low), gun.head.low.count),
            now: Vec::with_capacity(MOST),
            poses: Vec::with_capacity(MOST),
            alive: 0,
        }
    }

    pub fn set(&mut self, gpu: &Gpu, figures: &[Figure], wrecks: &[Wreck]) {
        self.now.clear();
        self.poses.clear();
        for f in figures.iter().take(MOST) {
            let (pose, gun) = self.clips.pose(f);
            let safe = f32::from(u8::from(f.safe));
            let color = [f.color[0], f.color[1], f.color[2], safe];
            self.now.push(Person { color, gun, charge: Charge::theirs(self.accents, f.since_shot), fate: [0.0; 4] });
            self.poses.push(pose);
        }
        self.alive = self.now.len() as u32;
        for w in wrecks.iter().take(MOST - self.now.len()) {
            let with = |c: [f32; 3], last: f32| [c[0], c[1], c[2], last];
            let charge = Charge::theirs(self.accents, 9.0);
            self.now.push(Person {
                color: with(w.color, 0.0),
                gun: [[0.0; 4]; 4],
                charge,
                fate: with(w.glow, w.burnt),
            });
            self.poses.push(w.bones);
        }
        write(gpu, &self.people, &self.now);
        write(gpu, &self.bones, self.poses.as_flattened());
        const { assert!(size_of::<Pose>() == BONES * 48) };
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, shadow: bool) {
        let who = 0..self.now.len() as u32;
        if who.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        let [body, gun] = if shadow { [&self.body_shadow, &self.gun_shadow] } else { [&self.body, &self.gun] };
        for (pipeline, (vertices, count), who) in [(body, &self.body_model, who), (gun, &self.gun_model, 0..self.alive)]
        {
            pass.set_pipeline(pipeline);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.draw(0..*count, who);
        }
    }
}
