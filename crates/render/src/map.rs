//! The walls and the sky of one map.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Face, Map, Mesh, Pack, Rgb, Sky};
use wgpu::BindingResource::TextureView;

use crate::make::{Kind, Picture, Pipe, Slot, buffer, group, layout, picture, shader, uniform};
use crate::scene::COMMON;
use crate::world::{Detail, Flat, FlatPipes, WallLook, Wet};

pub const WALLS: &str = concat!(include_str!("shaders/matt.wgsl"), include_str!("shaders/map.wgsl"));

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Material {
    color: [f32; 4],
    emissive: [f32; 4],
    numbers: [f32; 4],
    tiled: [f32; 4],
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Lit = 0,
    Paint = 1,
    Unlit = 2,
}

struct Part {
    look: Look,
    shadow: bool,
    /// What the settings may change, and where it is kept on the card.
    styled: Option<(Material, wgpu::Buffer)>,
    group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

/// What all maps share.
pub struct MapPipes {
    pub parts: wgpu::BindGroupLayout,
    /// By [`Look`].
    walls: [wgpu::RenderPipeline; 3],
    shadow: wgpu::RenderPipeline,
    sky_parts: wgpu::BindGroupLayout,
    skies: Vec<wgpu::RenderPipeline>,
    coarse: bool,
}

pub struct MapModel {
    parts: Vec<Part>,
    sky: wgpu::BindGroup,
    mode: usize,
    /// What is baked for its walls, for whatever else stands in the same light.
    pub light: wgpu::TextureView,
    /// The same map in flat colours, which lies ready.
    plain: Option<Plain>,
    /// What it is drawn with while it is the one to be seen.
    flat: Option<FlatPipes>,
}

struct Plain {
    model: Flat,
    group: wgpu::BindGroup,
    /// Signs that shine and say something.
    signs: Option<Part>,
    sky_numbers: wgpu::Buffer,
    sky: wgpu::BindGroup,
}

/// The sky of one colour, among those of sky.wgsl.
const ONE: usize = 4;

pub const VERTEX: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 13 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2, 4 => Float32x3],
};

impl MapPipes {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, detail: impl Into<Detail>) -> MapPipes {
        use Slot::{Sampler, Texture, Uniform};
        let detail = detail.into();
        let cheap = [("CHEAP", f64::from(u8::from(detail == Detail::Plain)))];
        let parts = layout(gpu, "wall", &[Uniform, Texture, Texture, Texture, Texture, Sampler]);
        let walls = shader(gpu, "walls", &[COMMON, WALLS]);
        let wall = |label, entries, kind, samples| {
            let groups = &[frame, &parts];
            Pipe { gpu, label, groups, shader: &walls, entries, vertex: Some(VERTEX), kind, samples, constants: &cheap }
                .build()
        };
        let three = [
            wall("wall", ["vertex", "lit"], Kind::Solid, samples),
            wall("paint", ["vertex", "paint"], Kind::Decal, samples),
            wall("fixture", ["vertex", "unlit"], Kind::Solid, samples),
        ];
        let shadow = wall("wall shadow", ["shadow", ""], Kind::Shadow, 1);
        let sky_parts = layout(gpu, "sky", &[Uniform]);
        let sky = shader(gpu, "sky", &[COMMON, include_str!("shaders/sky.wgsl")]);
        let skies = (0..5)
            .map(|mode| {
                let entries = ["vertex", "fragment"];
                let constants = &[("MODE", f64::from(mode)), ("RICH", f64::from(u8::from(detail == Detail::Rich)))];
                let groups = &[frame, &sky_parts];
                let kind = Kind::Behind;
                Pipe { gpu, label: "sky", groups, shader: &sky, entries, vertex: None, kind, samples, constants }
                    .build()
            })
            .collect();
        MapPipes { parts, walls: three, shadow, sky_parts, skies, coarse: detail == Detail::Plain }
    }

    pub fn load(&self, gpu: &Gpu, map: &Pack<Map>) -> MapModel {
        let head = &map.head;
        let views: Vec<_> = head
            .textures
            .iter()
            .map(|t| {
                let format = if t.srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
                picture(gpu, "map", Picture { size: t.size, format, mips: t.mips, pixels: map.bytes(t.data) })
            })
            .collect();
        let plain = |pixel: [u8; 4]| {
            let format = wgpu::TextureFormat::Rgba8Unorm;
            picture(gpu, "plain", Picture { size: [1, 1], format, mips: false, pixels: &pixel })
        };
        let (white, level) = (plain([255; 4]), plain([128, 128, 255, 255]));
        let repeat = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("wall"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            // Without a graphics card each read of a picture is most of a wall.
            mipmap_filter: if self.coarse { wgpu::MipmapFilterMode::Nearest } else { wgpu::MipmapFilterMode::Linear },
            anisotropy_clamp: if self.coarse { 1 } else { head.anisotropy.clamp(1, 16) },
            ..Default::default()
        });
        let view = |index: Option<usize>, or| index.map_or(or, |i| &views[i]);
        // Of maps with water: how high the walls are tiled.
        let tiled = head.looks.water.as_ref().and_then(|w| w.tiled_to);
        let tiled = tiled.map_or([0.0; 4], |t| [t.color[0], t.color[1], t.color[2], t.y]);
        let part = |m: &Mesh| {
            let material = Material {
                color: [m.color[0], m.color[1], m.color[2], m.tile.map_or(0.0, |metres| 1.0 / metres)],
                emissive: [m.emissive[0], m.emissive[1], m.emissive[2], f32::from(u8::from(m.styled))],
                numbers: [m.normal_scale, m.ao, m.roughness, m.metalness],
                tiled: if m.name == "wall" { tiled } else { [0.0; 4] },
            };
            let numbers = uniform(gpu, &m.name, &material);
            let light = if m.lit { &views[head.lightmap.texture] } else { &white };
            let bindings = [
                numbers.as_entire_binding(),
                TextureView(view(m.albedo, &white)),
                TextureView(view(m.normal, &level)),
                TextureView(view(m.orm, &white)),
                TextureView(light),
                wgpu::BindingResource::Sampler(&repeat),
            ];
            let indices: &[u32] = bytemuck::cast_slice(map.bytes(m.indices));
            Part {
                look: match (m.unlit, m.paint) {
                    (true, _) => Look::Unlit,
                    (_, true) => Look::Paint,
                    _ => Look::Lit,
                },
                shadow: m.shadow,
                group: group(gpu, &m.name, &self.parts, &bindings),
                vertices: buffer(gpu, &m.name, wgpu::BufferUsages::VERTEX, map.floats(m.vertices)),
                indices: buffer(gpu, &m.name, wgpu::BufferUsages::INDEX, indices),
                count: indices.len() as u32,
                styled: m.styled.then_some((material, numbers)),
            }
        };
        let parts = head.meshes.iter().map(part).collect();
        let sky_of = |sky: &[[f32; 4]; 9]| {
            let numbers = uniform(gpu, "sky", sky);
            let group = group(gpu, "sky", &self.sky_parts, &[numbers.as_entire_binding()]);
            (numbers, group)
        };
        let plain = Flat::new(gpu, map).map(|model| {
            let bindings = [
                model.numbers(),
                TextureView(&white),
                TextureView(&level),
                TextureView(&white),
                TextureView(&views[head.lightmap.texture]),
                wgpu::BindingResource::Sampler(&repeat),
            ];
            let (sky_numbers, sky) = sky_of(&[[0.0; 4]; 9]);
            Plain {
                group: group(gpu, "flat", &self.parts, &bindings),
                signs: head.faces.as_ref().and_then(|f| f.fixtures.as_ref()).map(part),
                model,
                sky_numbers,
                sky,
            }
        });
        let (_, sky) = sky_of(&sky_numbers(&head.sky));
        let light = views[head.lightmap.texture].clone();
        MapModel { parts, sky, mode: (head.sky.mode as usize).min(self.skies.len() - 1), light, plain, flat: None }
    }

    /// `wet`: the walls of a map with water are drawn with other pipes, which know of it.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, map: &MapModel, wet: Option<Wet>) {
        if let Some(Wet { water, .. }) = wet {
            pass.set_bind_group(2, water, &[]);
        }
        let walls = wet.map_or(&self.walls, |w| w.walls);
        let sky = match map.flat() {
            Some((pipes, plain)) => {
                plain.model.draw(pipes, pass, &plain.group);
                if let Some(signs) = &plain.signs {
                    pass.set_pipeline(&walls[signs.look as usize]);
                    signs.draw(pass);
                }
                (ONE, &plain.sky)
            }
            None => {
                for look in [Look::Lit, Look::Unlit, Look::Paint] {
                    pass.set_pipeline(&walls[look as usize]);
                    map.parts.iter().filter(|p| p.look == look).for_each(|p| p.draw(pass));
                }
                (map.mode, &map.sky)
            }
        };
        pass.set_pipeline(&self.skies[sky.0]);
        pass.set_bind_group(1, sky.1, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass, map: &MapModel) {
        if let Some((pipes, plain)) = map.flat() {
            return plain.model.draw_shadow(pipes, pass, &plain.group);
        }
        pass.set_pipeline(&self.shadow);
        map.parts.iter().filter(|p| p.shadow).for_each(|p| p.draw(pass));
    }
}

impl MapModel {
    fn flat(&self) -> Option<(&FlatPipes, &Plain)> {
        self.flat.as_ref().zip(self.plain.as_ref())
    }

    /// Whether it can be drawn in flat colours: an older file may not say what its faces are.
    pub fn has_flat(&self) -> bool {
        self.plain.is_some()
    }

    /// Writes numbers and builds nothing. `pipes`: what flat walls are drawn with, if they are flat.
    pub fn dress(&mut self, gpu: &Gpu, look: &WallLook, pipes: Option<FlatPipes>) {
        match look {
            WallLook::Painted { tint, shine } => {
                for (material, numbers) in self.parts.iter().filter_map(|p| p.styled.as_ref()) {
                    let [r, g, b]: Rgb = *tint;
                    let color = [r, g, b, material.color[3]];
                    let emissive = [r * shine, g * shine, b * shine, 1.0];
                    let styled = Material { color, emissive, ..*material };
                    gpu.queue.write_buffer(numbers, 0, bytemuck::bytes_of(&styled));
                }
            }
            WallLook::Flat(flat) => {
                let Some(plain) = &self.plain else { return };
                plain.model.paint(gpu, flat);
                // The sky is what is over one.
                let [r, g, b] = flat.colors[usize::from(Face::CEILING)];
                let sky = [[r, g, b, 0.0]; 9];
                gpu.queue.write_buffer(&plain.sky_numbers, 0, bytemuck::bytes_of(&sky));
            }
        }
        self.flat = pipes;
    }
}

impl Part {
    fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
    }
}

fn sky_numbers(s: &Sky) -> [[f32; 4]; 9] {
    let with = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
    [
        with(s.top, 0.0),
        with(s.mid, 0.0),
        with(s.horizon, s.band),
        with(s.ground, 0.0),
        with(s.sun, s.sun_size),
        with(s.glow, s.sun_glow),
        with(s.nebula[0], s.stars),
        with(s.nebula[1], f32::from(u8::from(s.clouds))),
        with(s.nebula[2], 0.0),
    ]
}
