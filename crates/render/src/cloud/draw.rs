//! Draws what hangs in the air around everybody: first what is dark, then all strips, then all that
//! shines, each in one go.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use wgpu::BindingResource::{Sampler, TextureView};

use super::{Aura, Cloud, Eyes, Knot, P3, Seen, Spark, read, smooth};
use crate::figure::Figure;
use crate::frame::Frame;
use crate::make::{Kind, Picture, Pipe, Slot, group, layout, list, picture, shader, write};
use crate::scene::COMMON;

/// For one figure: every particle and every knot it could have.
const SPARKS: usize = 190;
const KNOTS: usize = 790;
/// A taunt never blinds those who stand next to it: from there on it is seen, and gone nearer than
/// half of that.
const AURA_FROM: f64 = 3.0;
/// The narrowest that strips get, in pixels.
const THIN: [f32; 4] = [2.0, 1.6, 1.4, 1.4];
const CROWN_COVERS: f32 = 0.9;
const TRAIL_COVERS: f32 = 0.8;
const EYES_COVER: f64 = 0.3;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Sprite {
    at: [f32; 3],
    size: f32,
    color: [f32; 4],
    cell: f32,
    turn: f32,
    covers: f32,
    pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Point {
    at: [f32; 3],
    wide: f32,
    /// The way the strip goes there.
    way: [f32; 3],
    /// Below 0 on the last one.
    thin: f32,
    color: [f32; 3],
    covers: f32,
}

pub(crate) struct CloudKit {
    sprites: wgpu::RenderPipeline,
    strips: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sheet: wgpu::TextureView,
    smooth: wgpu::Sampler,
}

/// Where somebody is looked at from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Eye {
    pub at: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
    /// Half of what is seen, up and down, one metre away, and how many times as much to the sides.
    pub half: f32,
    pub aspect: f32,
    pub rows: f32,
}

impl Eye {
    pub fn of(frame: &Frame) -> Eye {
        let of = |v: [f32; 4]| [v[0], v[1], v[2]];
        let rows = frame.up[3];
        Eye {
            at: of(frame.eye),
            right: of(frame.right),
            up: of(frame.up),
            forward: of(frame.forward),
            half: frame.right[3] * rows / 2.0,
            aspect: frame.sun_dir[3],
            rows,
        }
    }

    /// Pixels a metre covers at `at`, and how far away that is. `least`: as if no nearer.
    fn metre(&self, at: P3, least: f64) -> (f64, f64) {
        let far = (0..3).map(|i| (f64::from(self.at[i]) - at[i]).powi(2)).sum::<f64>().sqrt().max(least);
        (f64::from(self.rows) / (2.0 * f64::from(self.half) * far), far)
    }

    /// If anything within `radius` of it may be in the picture.
    fn sees(&self, at: P3, radius: f32) -> bool {
        let to: [f32; 3] = std::array::from_fn(|i| at[i] as f32 - self.at[i]);
        let along = |axis: [f32; 3]| (0..3).map(|i| to[i] * axis[i]).sum::<f32>();
        let deep = along(self.forward);
        let inside = |across: f32, half: f32| across.abs() <= deep * half + radius * (1.0 + half * half).sqrt();
        deep > -radius && inside(along(self.right), self.half * self.aspect) && inside(along(self.up), self.half)
    }
}

/// Those of one picture.
pub(crate) struct Clouds {
    sprites: wgpu::Buffer,
    points: wgpu::Buffer,
    group: wgpu::BindGroup,
    dark: Vec<Sprite>,
    light: Vec<Sprite>,
    knots: Vec<Point>,
    darks: u32,
    most: [usize; 2],
}

impl CloudKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> CloudKit {
        let pack = read();
        let sheet = &pack.head.sheet;
        let (white, there) = (pack.bytes(sheet.white), pack.bytes(sheet.there));
        let pixels: Vec<u8> = white.iter().zip(there).flat_map(|(w, a)| [*w, *w, *w, *a]).collect();
        let size = [sheet.size; 2];
        let plain = Picture { size, format: wgpu::TextureFormat::Rgba8Unorm, mips: true, pixels: &pixels };
        let sheet = picture(gpu, "sprites", plain);
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprites"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let layout = layout(gpu, "clouds", &[Slot::Storage, Slot::Storage, Slot::Texture, Slot::Sampler]);
        let code = shader(gpu, "clouds", &[COMMON, include_str!("../shaders/clouds.wgsl")]);
        let pipe = |label, entries| {
            let groups = &[frame, &layout];
            Pipe {
                gpu,
                label,
                groups,
                shader: &code,
                entries,
                vertex: None,
                kind: Kind::Cover,
                samples,
                constants: &[],
            }
            .build()
        };
        CloudKit {
            sprites: pipe("sprites", ["sprite", "sprite_light"]),
            strips: pipe("strips", ["strip", "strip_light"]),
            layout,
            sheet,
            smooth,
        }
    }

    /// For as many figures as `most`.
    pub fn batch(&self, gpu: &Gpu, most: usize) -> Clouds {
        let sizes = [most * SPARKS, most * KNOTS];
        let (sprites, points) = (list::<Sprite>(gpu, "sprites", sizes[0]), list::<Point>(gpu, "strips", sizes[1]));
        let parts =
            [sprites.as_entire_binding(), points.as_entire_binding(), TextureView(&self.sheet), Sampler(&self.smooth)];
        Clouds {
            group: group(gpu, "clouds", &self.layout, &parts),
            sprites,
            points,
            dark: Vec::new(),
            light: Vec::new(),
            knots: Vec::new(),
            darks: 0,
            most: sizes,
        }
    }
}

/// How bright a cloud is, and how bright any of it may be and has to be.
struct Shine {
    light: [f64; 3],
    covers: f64,
    thin: f32,
    strips_cover: f32,
    /// It fades nearer than that.
    from: f64,
}

impl Clouds {
    pub fn clear(&mut self) {
        self.dark.clear();
        self.light.clear();
        self.knots.clear();
    }

    /// All there is around somebody, and tells them how it is seen.
    pub fn add(&mut self, f: &Figure, eye: &Eye) {
        let around = &f.around;
        if let Some(crown) = &around.crown {
            let at = [crown.at[0], crown.at[1] + 0.15, crown.at[2]];
            if eye.sees(at, 1.2) {
                let (metre, far) = eye.metre(crown.at, 0.1);
                around.seen.set(Some(Seen { eye: eye.at.map(f64::from), metre }));
                let light = crown.light(metre, far);
                let shine =
                    Shine { light, covers: crown.covers(), thin: THIN[0], strips_cover: CROWN_COVERS, from: 0.0 };
                self.cloud(&crown.cloud, &shine, eye);
            }
        }
        if let Some(aura) = &around.aura {
            let (metre, _) = eye.metre([aura.at[0], aura.at[1] + 1.0, aura.at[2]], 0.5);
            around.near.set(metre);
            let light = Aura::light(metre);
            let shine = Shine { light, covers: aura.covers(), thin: THIN[1], strips_cover: 0.0, from: AURA_FROM };
            self.cloud(&aura.cloud, &shine, eye);
        }
        if let Some(eyes) = &around.eyes {
            let (metre, _) = eye.metre(eyes.at, 0.3);
            around.near.set(metre);
            let light = Eyes::light(metre);
            let shine = Shine { light, covers: EYES_COVER, thin: THIN[2], strips_cover: 0.0, from: 0.0 };
            self.cloud(&eyes.cloud, &shine, eye);
        }
        for strip in around.heels.strips.all() {
            self.strip(strip, THIN[3], TRAIL_COVERS);
        }
    }

    fn cloud(&mut self, cloud: &Cloud, shine: &Shine, eye: &Eye) {
        let sprite = |s: &Spark, covers: f64| {
            let [gain, most, least] = shine.light;
            let color = s.color.map(|c| c * gain);
            let peak = color[0].max(color[1]).max(color[2]);
            let k = match peak {
                p if p > most => most / p,
                p if p < least && p > 0.015 => least / p,
                _ => 1.0,
            };
            let mut alpha = s.alpha;
            if shine.from > 0.0 {
                let deep: f64 = (0..3).map(|i| (s.at[i] - f64::from(eye.at[i])) * f64::from(eye.forward[i])).sum();
                alpha *= smooth(shine.from / 2.0, shine.from, deep);
            }
            let [r, g, b] = color.map(|c| (c * k) as f32);
            Sprite {
                at: s.at.map(|v| v as f32),
                size: s.size as f32,
                color: [r, g, b, alpha as f32],
                cell: f32::from(s.cell as u8),
                turn: s.turn as f32,
                covers: covers as f32,
                pad: 0.0,
            }
        };
        self.dark.extend(cloud.dark.iter().map(|s| sprite(s, 1.0)));
        self.light.extend(cloud.light.iter().map(|s| sprite(s, shine.covers)));
        for strip in cloud.strips.all() {
            self.strip(strip, shine.thin, shine.strips_cover);
        }
    }

    fn strip(&mut self, knots: &[Knot], thin: f32, covers: f32) {
        if knots.len() < 2 {
            return;
        }
        for (i, k) in knots.iter().enumerate() {
            let (a, b) = (knots[i.saturating_sub(1)].at, knots[(i + 1).min(knots.len() - 1)].at);
            let way: P3 = std::array::from_fn(|i| b[i] - a[i]);
            let long = way.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
            let there = k.wide > 0.0;
            self.knots.push(Point {
                at: k.at.map(|v| v as f32),
                wide: k.wide as f32,
                way: way.map(|v| (v / long) as f32),
                thin: if i + 1 == knots.len() { -thin } else { thin },
                color: k.color.map(|v| if there { v as f32 } else { 0.0 }),
                covers,
            });
        }
    }

    /// After the last one is in.
    pub fn write(&mut self, gpu: &Gpu) {
        self.darks = self.dark.len() as u32;
        // One list, the dark ones first.
        self.dark.append(&mut self.light);
        self.dark.truncate(self.most[0]);
        self.darks = self.darks.min(self.most[0] as u32);
        self.knots.truncate(self.most[1]);
        write(gpu, &self.sprites, &self.dark);
        write(gpu, &self.points, &self.knots);
    }

    pub fn draw(&self, kit: &CloudKit, pass: &mut wgpu::RenderPass) {
        let (all, strips) = (self.dark.len() as u32, (self.knots.len() as u32).saturating_sub(1));
        if all + strips == 0 {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(&kit.sprites);
        pass.draw(0..6, 0..self.darks);
        pass.set_pipeline(&kit.strips);
        pass.draw(0..strips * 6, 0..1);
        pass.set_pipeline(&kit.sprites);
        pass.draw(0..6, self.darks..all);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shaders_are_sound() {
        let code = [super::COMMON, include_str!("../shaders/clouds.wgsl")];
        assert_eq!(crate::program::tests::sound("clouds", &code), None);
    }
}
