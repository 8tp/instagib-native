//! Whose shadows fall on the big screen. They are real: whoever stands between the lens and the picture
//! is drawn once more, as the lens sees them, into a picture of depths that lies over the film. Sixteen
//! slices of it say how dark each is, the darkest before the others.

use aim_gpu::Gpu;

use super::files::ScreenHead;
use crate::figure::Figure;
use crate::figures::{FigureBatch, FigureKit};
use crate::frame::Frame;
use crate::make::{DEPTH, target, uniform, write};
use crate::math::{Mat4, V3, long, minus};
use crate::robot::bone;
use crate::stock::Porter;

/// Close to the lens a shadow grows without end: from the first on it fades, at the second it is gone.
const CLOSE: f32 = 5.0;
const TOO_CLOSE: f32 = 3.8;
/// Whoever only stands there for so many seconds stops being in the way, and is so dark from then on.
const STILL: f32 = 15.0;
const STILL_DARK: f32 = 0.3;
/// Metres the head has to move to count as stirring.
const STIR: f32 = 0.06;
/// From the feet to the middle of somebody, and how far they reach from there.
const MIDDLE: f32 = 0.95;
const REACH: f32 = 1.25;
const NEAR: f32 = 0.5;
const SLICES: f32 = 16.0;
const NONE: u32 = u32::MAX;
/// So many different darknesses at once: everybody is at their full one, or has just begun to fade.
const KINDS: usize = 4;

/// Somebody who may stand in the light. `key`: the same one from picture to picture.
#[derive(Clone, Copy)]
pub struct Caster<'a> {
    pub figure: &'a Figure,
    pub key: u64,
    /// Ourselves, who cast also while we look out of our own eyes and aren't drawn.
    pub ours: bool,
}

struct Known {
    key: u64,
    head: V3,
    idle: f32,
    casts: bool,
    seen: u32,
}

/// 0 to 1. `far`: metres from the lens, `idle`: seconds they stood still.
pub fn shade_of(far: f32, idle: f32) -> f32 {
    let near = ((far - TOO_CLOSE) / (CLOSE - TOO_CLOSE)).clamp(0.0, 1.0);
    let rest = ((idle - STILL) / 2.0).clamp(0.0, 1.0);
    near * (1.0 - rest * (1.0 - STILL_DARK))
}

/// More people in the light than may cast: ourselves first, then who has a shadow and moves (it never
/// jumps from one to the other), who only moves, and last who stands there.
pub fn turn_of(ours: bool, idle: f32, casts: bool) -> u8 {
    match (ours, idle > STILL, casts) {
        (true, ..) => 0,
        (_, true, _) => 3,
        (.., true) => 1,
        _ => 2,
    }
}

pub struct Shade {
    pub view: wgpu::TextureView,
    size: (u32, u32),
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    lens: V3,
    /// The middle of the picture and half its size, as the lens has them.
    middle: [f32; 2],
    half: [f32; 2],
    far: f32,
    batches: Vec<(FigureBatch, u32)>,
    known: Vec<Known>,
    lit: Vec<(u8, usize, f32)>,
    most: usize,
    tick: u32,
    /// How many are drawn.
    pub cast: usize,
}

impl Shade {
    pub fn new(
        gpu: &Gpu,
        head: &ScreenHead,
        rich: bool,
        kit: &FigureKit,
        bind: impl Fn(&wgpu::Buffer) -> wgpu::BindGroup,
    ) -> Shade {
        let wide = if rich { 1536 } else { 768 };
        let size = (wide, (wide as f32 * head.size[1] / head.size[0]).round() as u32);
        let most = if rich { 16 } else { 8 };
        let numbers = uniform(gpu, "lens", &<Frame as bytemuck::Zeroable>::zeroed());
        Shade {
            view: target(gpu, "shade", size, DEPTH, 1),
            size,
            group: bind(&numbers),
            numbers,
            lens: head.lens,
            middle: [head.at[0] - head.lens[0], head.at[1] - head.lens[1]],
            half: [head.size[0] / 2.0, head.size[1] / 2.0],
            far: head.lens[2] - head.at[2],
            batches: (0..KINDS).map(|_| (kit.batch(gpu, most), 0)).collect(),
            known: Vec::new(),
            lit: Vec::new(),
            most,
            tick: 0,
            cast: 0,
        }
    }

    /// What the lens sees: the picture fills it exactly. Columns.
    fn looks(&self) -> Mat4 {
        let ([mx, my], [w, h], [x, y, z]) = (self.middle, self.half, self.lens);
        let (far, k) = (self.far, self.far / (self.far - NEAR));
        // Across: (x far - middle d) / half, where d = z of the lens less z is the way to go.
        [
            [far / w, 0.0, 0.0, 0.0],
            [0.0, far / h, 0.0, 0.0],
            [mx / w, my / h, -k, -1.0],
            [-(x * far + mx * z) / w, -(y * far + my * z) / h, k * (z - NEAR), z],
        ]
    }

    /// Is there light on somebody whose feet are here?
    pub fn lights(&self, feet: V3) -> bool {
        let p = minus([feet[0], feet[1] + MIDDLE, feet[2]], self.lens);
        let d = -p[2];
        if d < NEAR - REACH || d > self.far + REACH {
            return false;
        }
        (0..2).all(|i| {
            [-1.0, 1.0].iter().all(|side| {
                // The plane through the lens and one edge of the picture.
                let edge = (self.middle[i] + side * self.half[i]) / self.far;
                (p[i] - edge * d) * side <= REACH * edge.hypot(1.0)
            })
        })
    }

    /// Everybody who may be in the way, before each picture.
    pub fn set(&mut self, gpu: &Gpu, kit: &mut FigureKit, porter: &Porter, all: &[Caster], dt: f32) {
        self.tick = self.tick.wrapping_add(1);
        self.lit.clear();
        for (n, c) in all.iter().enumerate() {
            let rows = c.figure.bones.as_chunks::<12>().0;
            // Of something as high as this in the resting body, which is where the bone moved it.
            let at = |i: usize, y: f32| {
                let m = &rows[i];
                [m[1] * y + m[3], m[5] * y + m[7], m[9] * y + m[11]]
            };
            let (root, head) = (at(bone::ROOT, 0.0), at(bone::HEAD, 1.6));
            if !self.lights(root) {
                continue;
            }
            let i = self.known.iter().position(|k| k.key == c.key).unwrap_or_else(|| {
                self.known.push(Known { key: c.key, head, idle: 0.0, casts: false, seen: 0 });
                self.known.len() - 1
            });
            let known = &mut self.known[i];
            known.seen = self.tick;
            if (0..3).map(|i| (head[i] - known.head[i]).abs()).sum::<f32>() > STIR {
                (known.head, known.idle) = (head, 0.0);
            } else {
                known.idle += dt;
            }
            let middle = [root[0], root[1] + MIDDLE, root[2]];
            let dark = shade_of(long(minus(middle, self.lens)), known.idle);
            if dark > 0.01 {
                self.lit.push((turn_of(c.ours, known.idle, known.casts), n, dark));
            }
        }
        let tick = self.tick;
        self.known.retain(|k| k.seen == tick);
        self.lit.sort_by_key(|l| l.0);
        self.lit.truncate(self.most);
        self.cast = self.lit.len();
        for k in &mut self.known {
            k.casts = self.lit.iter().any(|l| all[l.1].key == k.key);
        }
        if self.cast == 0 {
            return;
        }
        for (batch, slice) in &mut self.batches {
            batch.clear();
            *slice = NONE;
        }
        for &(_, n, dark) in &self.lit {
            let slice = ((1.0 - dark) * SLICES).round().min(SLICES - 1.0) as u32;
            // One of its own, or the one whose darkness is the nearest: NONE is further than any.
            let near = self
                .batches
                .iter()
                .position(|b| b.1 == slice)
                .or_else(|| self.batches.iter().position(|b| b.1 == NONE));
            let near = near.or_else(|| (0..KINDS).min_by_key(|i| self.batches[*i].1.abs_diff(slice)));
            let Some((batch, its)) = near.map(|i| &mut self.batches[i]) else { continue };
            if *its == NONE {
                *its = slice;
            }
            batch.add(gpu, kit, porter, all[n].figure, true);
        }
        for (batch, _) in self.batches.iter_mut().filter(|b| b.1 != NONE) {
            batch.write(gpu);
        }
        let frame = Frame { view_proj: self.looks(), ..bytemuck::Zeroable::zeroed() };
        write(gpu, &self.numbers, &[frame]);
    }

    /// Before the scene. Nobody in the light: nothing to draw.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, kit: &FigureKit) {
        if self.cast == 0 {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("big screen"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        for (batch, slice) in self.batches.iter().filter(|b| b.1 != NONE) {
            // A little less than a slice each, so that none reaches into the next.
            let from = *slice as f32 / SLICES;
            pass.set_viewport(0.0, 0.0, w, h, from, from + 0.98 / SLICES);
            pass.set_bind_group(0, &self.group, &[]);
            batch.draw(kit, &mut pass, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests/hub-screen.test.ts of the web game.
    #[test]
    fn a_shadow_fades_near_the_lens_and_when_nobody_stirs() {
        assert_eq!(shade_of(20.0, 0.0), 1.0);
        assert_eq!(shade_of(3.8, 0.0), 0.0);
        assert!((shade_of(4.4, 0.0) - 0.5).abs() < 1e-6);
        assert!((shade_of(20.0, 16.0) - 0.65).abs() < 1e-6);
        assert!((shade_of(20.0, 60.0) - 0.3).abs() < 1e-6);
    }

    #[test]
    fn who_casts_first() {
        assert_eq!(turn_of(true, 99.0, false), 0);
        assert_eq!(turn_of(false, 0.0, true), 1);
        assert_eq!(turn_of(false, 0.0, false), 2);
        assert_eq!(turn_of(false, 20.0, true), 3);
    }
}
