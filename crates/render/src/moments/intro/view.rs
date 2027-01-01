//! Where an intro is seen from, and the numbers that each look at it needs: the picture itself, what the
//! floor mirrors, the shadows of its main light, and the photos that are taken on the way.

use aim_gpu::Gpu;
use bytemuck::Zeroable;

use super::scenery::{Canvas, Scenery};
use crate::frame::{Frame, NEAR, halves, looking, with};
use crate::make::{DEPTH, group, target, uniform};
use crate::math::{Mat4, V3, cross, minus, unit};
use crate::scene::Renderer;

/// The main light stands so far from the middle, and its shadows have so many points.
const LAMP: f32 = 12.0;
const TEXELS: u32 = 2048;

/// The numbers of each view of it, and where its shadows go.
pub struct Views {
    pub main: (wgpu::Buffer, wgpu::BindGroup),
    pub under: (wgpu::Buffer, wgpu::BindGroup),
    pub sun: (wgpu::Buffer, wgpu::BindGroup),
    pub photos: Vec<wgpu::BindGroup>,
    pub photo: Vec<Canvas>,
    pub shadow: wgpu::TextureView,
}

impl Views {
    pub fn new(gpu: &Gpu, r: &Renderer, scenery: &Scenery, samples: u32, low: bool) -> Views {
        let shadow = if low { r.frame.none.clone() } else { target(gpu, "intro shadow", (TEXELS, TEXELS), DEPTH, 1) };
        let room = room(gpu, scenery);
        let sampler = |compare| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("intro"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                compare,
                ..Default::default()
            })
        };
        let (smooth, edge) = (sampler(None), sampler(Some(wgpu::CompareFunction::LessEqual)));
        let bind = |numbers: &wgpu::Buffer, shadow: &wgpu::TextureView| {
            use wgpu::BindingResource::{Sampler, TextureView};
            let parts = [
                numbers.as_entire_binding(),
                TextureView(&room),
                Sampler(&smooth),
                TextureView(shadow),
                Sampler(&edge),
            ];
            group(gpu, "intro frame", &r.frame.layout, &parts)
        };
        let view = |shadow: &wgpu::TextureView| {
            let numbers = uniform(gpu, "intro frame", &Frame::zeroed());
            let group = bind(&numbers, shadow);
            (numbers, group)
        };
        Views {
            main: view(&shadow),
            under: view(&shadow),
            sun: view(&r.frame.none),
            photos: scenery.photos.iter().map(|p| bind(&p.numbers, &shadow)).collect(),
            photo: scenery.photos.iter().map(|p| Canvas::new(gpu, p.light.clone(), p.size, samples)).collect(),
            shadow,
        }
    }
}

/// What the armour mirrors, as [`crate::scene`] has the studio of a match: smaller and softer.
fn room(gpu: &Gpu, scenery: &Scenery) -> wgpu::TextureView {
    let levels = &scenery.room;
    let size = levels[0].0;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("intro room"),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: 6 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: crate::make::LIGHT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, (size, data)) in levels.iter().enumerate() {
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: level as u32, ..texture.as_image_copy() },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size * 8), rows_per_image: Some(*size) },
            wgpu::Extent3d { width: *size, height: *size, depth_or_array_layers: 6 },
        );
    }
    let cube = wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::Cube), ..Default::default() };
    texture.create_view(&cube)
}

/// Where it is seen from: right, up, forward, and half of what is seen up and down, one metre away.
pub struct Camera {
    pub eye: V3,
    pub axes: [V3; 3],
    pub half: f32,
    pub near: f32,
}

impl Camera {
    /// From one place at another, up and down so many degrees, and leaning on its side.
    pub fn at(eye: V3, look: V3, fov: f32, roll: f32) -> Camera {
        let forward = unit(minus(look, eye));
        let right = unit(cross(forward, [0.0, 1.0, 0.0]));
        let up = cross(right, forward);
        let (sin, cos) = roll.sin_cos();
        let now = [
            std::array::from_fn(|i| right[i] * cos + up[i] * sin),
            std::array::from_fn(|i| up[i] * cos - right[i] * sin),
            forward,
        ];
        Camera { eye, axes: now, half: (fov.to_radians() / 2.0).tan(), near: NEAR }
    }

    /// From below the floor, and the picture upside down, so that what is in front stays in front.
    pub fn under(&self) -> Camera {
        let [r, u, f] = self.axes;
        let axes = [[r[0], -r[1], r[2]], [-u[0], u[1], -u[2]], [f[0], -f[1], f[2]]];
        Camera { eye: [self.eye[0], -self.eye[1], self.eye[2]], axes, ..*self }
    }

    pub fn see(&self, frame: &Frame, size: (u32, u32)) -> Frame {
        let (wide, high) = (size.0 as f32, size.1 as f32);
        let (view, proj) = halves(self.eye, self.axes, self.half, wide / high, self.near);
        let [right, up, forward] = self.axes;
        Frame {
            view_proj: looking(self.eye, self.axes, self.half, wide / high, self.near),
            view,
            proj,
            eye: with(self.eye, frame.eye[3]),
            right: with(right, 2.0 * self.half / high),
            up: with(up, high),
            forward: with(forward, frame.forward[3]),
            sun_dir: [frame.sun_dir[0], frame.sun_dir[1], frame.sun_dir[2], wide / high],
            ..*frame
        }
    }
}

/// How the main light sees the stage. `uv`: for who looks a shadow up, else for who draws them.
pub fn boxed(way: V3, [left, right, top, bottom, near, far]: [f32; 6], uv: bool) -> Mat4 {
    let x = unit(cross([0.0, 1.0, 0.0], way));
    let y = cross(way, x);
    let row = |axis: V3, low: f32, high: f32, flip: f32| {
        let k = 2.0 / (high - low) * if uv { 0.5 * flip } else { 1.0 };
        let middle = (high + low) / 2.0;
        [axis[0] * k, axis[1] * k, axis[2] * k, if uv { 0.5 } else { 0.0 } - middle * k]
    };
    let deep = -1.0 / (far - near);
    let rows = [
        row(x, left, right, 1.0),
        row(y, bottom, top, -1.0),
        [way[0] * deep, way[1] * deep, way[2] * deep, (near - LAMP) * deep],
        [0.0, 0.0, 0.0, 1.0],
    ];
    std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
}
