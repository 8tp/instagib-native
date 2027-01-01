//! `src/game/world/wrong-clock.ts`: a plain office clock with no numbers. It shows one's own time,
//! mirrored: the second hand ticks backwards, and it is right twice a day.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};

use crate::make::{Kind, Pipe, Slot, group, layout, shader, uniform};
use crate::scene::COMMON;

/// `Clock` in clock.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    /// Its middle, and how large it is from there.
    at: [f32; 4],
    /// The way it looks.
    out: [f32; 4],
    /// Turns of the three hands.
    hands: [f32; 4],
}

pub struct ClockKit {
    parts: wgpu::BindGroupLayout,
    face: wgpu::RenderPipeline,
}

impl ClockKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> ClockKit {
        let parts = layout(gpu, "clock", &[Slot::Uniform]);
        let shader = shader(gpu, "clock", &[COMMON, include_str!("../shaders/clock.wgsl")]);
        let (groups, entries, kind) = (&[frame, &parts], ["plate", "face"], Kind::Solid);
        let face =
            Pipe { gpu, label: "clock", groups, shader: &shader, entries, vertex: None, kind, samples, constants: &[] }
                .build();
        ClockKit { parts, face }
    }
}

pub struct Clock {
    numbers: Numbers,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    shown: u32,
}

impl Clock {
    pub fn new(gpu: &Gpu, kit: &ClockKit, look: &ig_pack::Clock) -> Clock {
        let [x, y, z] = std::array::from_fn(|i| look.at[i] + look.out[i] * 0.06);
        let [ox, oy, oz] = look.out;
        let numbers = Numbers { at: [x, y, z, look.r], out: [ox, oy, oz, 0.0], hands: [0.0; 4] };
        let buffer = uniform(gpu, "clock", &numbers);
        let group = group(gpu, "clock", &kit.parts, &[buffer.as_entire_binding()]);
        Clock { numbers, buffer, group, shown: u32::MAX }
    }

    /// `second` of the day, where one is.
    pub fn set(&mut self, gpu: &Gpu, second: u32) {
        if second != self.shown {
            self.shown = second;
            self.numbers.hands = hands(second);
            gpu.queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&self.numbers));
        }
    }

    pub fn draw(&self, kit: &ClockKit, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&kit.face);
        pass.set_bind_group(1, &self.group, &[]);
        pass.draw(0..6, 0..1);
    }
}

/// Turns of the hands, hours first.
fn hands(second: u32) -> [f32; 4] {
    [43_200, 3600, 60, 1].map(|whole| (second % whole) as f32 / whole as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hands_stand_where_they_should() {
        let [hours, minutes, seconds, _] = hands(15 * 3600 + 30 * 60 + 45);
        assert!((hours - 3.5 / 12.0 - 45.0 / 43_200.0).abs() < 1e-6);
        assert!((minutes - (0.5 + 45.0 / 3600.0)).abs() < 1e-6);
        assert!((seconds - 0.75).abs() < 1e-6);
    }
}
