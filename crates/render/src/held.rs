//! The gun in our hands, and what the energy in any gun does.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Gun, Pack, Rgb};

use crate::make::{Kind, Pipe, Slot, buffer, group, layout, shader, uniform};
use crate::math::Mat4;
use crate::scene::COMMON;

/// Our gun now.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    /// From the gun's space to the camera's.
    pub place: Mat4,
    /// 0 just fired, 1 ready.
    pub charge: f32,
    pub since_shot: f32,
    pub since_ready: f32,
    /// 0 to 1.
    pub flare: f32,
    /// How it lies, in radians: every shot has its own.
    pub flare_turn: f32,
}

pub const GUN_VERTEX: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 9 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3],
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FinishNumbers {
    colors: [[f32; 4]; 8],
    metals: [[f32; 4]; 8],
    coil_z: [f32; 4],
    edge: [f32; 4],
    accent: [f32; 4],
    accent_hot: [f32; 4],
}

impl FinishNumbers {
    pub fn new(gun: &Gun) -> FinishNumbers {
        let with = |c: Rgb, w: f32| [c[0], c[1], c[2], w];
        FinishNumbers {
            colors: std::array::from_fn(|i| with(gun.colors[i], gun.surfaces[i][0])),
            metals: std::array::from_fn(|i| [gun.surfaces[i][1], 0.0, 0.0, 0.0]),
            coil_z: gun.coil_z,
            edge: with(gun.edge, 0.0),
            accent: with(gun.accent, 0.0),
            accent_hot: with(gun.accent_hot, 0.0),
        }
    }
}

/// `Charge` in guns.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Charge {
    coils: [[f32; 4]; 4],
    core: [f32; 4],
    window: [f32; 4],
    cap: [f32; 4],
    flash: [f32; 4],
}

fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0))
}

fn times(c: Rgb, k: f32, w: f32) -> [f32; 4] {
    [c[0] * k, c[1] * k, c[2] * k, w]
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

impl Charge {
    /// `CoilDriver` in the web game's `weapon-model.ts`: a shot empties the coils, and they light
    /// again one after the other towards the muzzle.
    fn ours([accent, hot]: [Rgb; 2], h: &Hands, time: f32, calm: bool) -> Charge {
        let decay = |since: f32, k: f32| if since >= 0.0 { (-since * k).exp() } else { 0.0 };
        let (flash, ready) = (decay(h.since_shot, 26.0), decay(h.since_ready, 8.0));
        let fill = ((h.charge - 0.12) / 0.86).clamp(0.0, 1.0);
        let coils = std::array::from_fn(|i| {
            // The first one is at the muzzle and lights last.
            let p = (fill * 4.0 - (3 - i) as f32).clamp(0.0, 1.0);
            let (level, edge) = (smooth(p), 4.0 * p * (1.0 - p));
            let hum = if calm { 1.0 } else { 1.0 + 0.12 * level * (time * 5.2 + i as f32 * 1.1).sin() };
            let k = (0.03 + 1.97 * level) * hum + 1.6 * edge + 7.0 * flash + 1.1 * ready;
            times(mix(accent, hot, 0.08 + flash * 1.4 + edge * 0.7 + ready * 0.8), k, 0.0)
        });
        let core = 0.05 + 0.9 * fill + 6.0 * flash + 0.7 * ready;
        let window = 0.8 * (0.7 + 0.3 * h.charge) + 3.0 * flash + 0.8 * ready;
        Charge {
            coils,
            core: times(
                mix(accent, hot, 0.35 + flash * 1.5 + ready * 0.4),
                core,
                0.8 + 3.7 * decay(h.since_shot, 11.9),
            ),
            window: times(mix(accent, hot, 0.3 + 0.6 * ready + flash), window, h.charge),
            cap: times(mix(accent, hot, flash + 0.35), 0.08 + 0.45 * fill + 5.0 * flash + 0.8 * ready, 0.0),
            flash: times(hot, 2.2 * flash, 0.0),
        }
    }

    /// In somebody else's hands it stays too dark to glow, but for the moment of the shot.
    pub fn theirs([accent, hot]: [Rgb; 2], since_shot: f32) -> Charge {
        let fill = (since_shot / 1.2).clamp(0.0, 1.0);
        let pulse = (-since_shot * 18.0).exp();
        let coils = std::array::from_fn(|i| {
            let p = (fill * 4.0 - (3 - i) as f32).clamp(0.0, 1.0);
            // The pulse is at the muzzle.
            let front = [1.0, 0.45, 0.1, 0.0][i];
            times(accent, 0.08 + 0.92 * smooth(p) + 2.2 * pulse * front, 0.0)
        });
        Charge {
            coils,
            core: times(accent, 0.12 + 0.78 * fill, 0.9 + 3.0 * pulse),
            window: times(accent, 0.3 + 0.5 * fill, fill),
            cap: times(accent, 0.25 + 0.45 * fill, 0.0),
            flash: times(hot, pulse, 0.0),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Held {
    place: Mat4,
    project: Mat4,
    charge: Charge,
    flare: [f32; 4],
}

pub struct HeldGun {
    accents: [Rgb; 2],
    solid: wgpu::RenderPipeline,
    flare: wgpu::RenderPipeline,
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    model: (wgpu::Buffer, u32),
}

impl HeldGun {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, gun: &Pack<Gun>) -> HeldGun {
        let parts = layout(gpu, "held", &[Slot::Uniform, Slot::Uniform]);
        let code = [COMMON, include_str!("shaders/guns.wgsl"), include_str!("shaders/held.wgsl")];
        let code = shader(gpu, "held", &code);
        let pipe = |label, entries, vertex, kind| {
            let groups = &[frame, &parts];
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let numbers = uniform(gpu, "held", &Held::zeroed());
        let finish = uniform(gpu, "finish", &FinishNumbers::new(&gun.head));
        let high = gun.floats(gun.head.high.vertices);
        HeldGun {
            accents: [gun.head.accent, gun.head.accent_hot],
            solid: pipe("held", ["vertex", "fragment"], Some(GUN_VERTEX), Kind::Solid),
            flare: pipe("flare", ["flare_vertex", "flare_fragment"], None, Kind::Flare),
            group: group(gpu, "held", &parts, &[numbers.as_entire_binding(), finish.as_entire_binding()]),
            numbers,
            model: (buffer(gpu, "high gun", wgpu::BufferUsages::VERTEX, high), gun.head.high.count),
        }
    }

    pub fn set(&self, gpu: &Gpu, hands: &Hands, project: Mat4, time: f32, calm: bool) {
        let charge = Charge::ours(self.accents, hands, time, calm);
        let held = Held {
            place: hands.place,
            project,
            charge,
            flare: [hands.flare, hands.flare_turn, f32::from(u8::from(calm)), 0.0],
        };
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&held));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.solid);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_vertex_buffer(0, self.model.0.slice(..));
        pass.draw(0..self.model.1, 0..1);
    }

    pub fn draw_flare(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.flare);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..96, 0..1);
    }
}
