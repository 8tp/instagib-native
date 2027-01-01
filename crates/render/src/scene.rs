//! The whole picture.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Character, Env, Gun, Light, Map, Pack, Shading};
use wgpu::BindingResource::{Sampler, TextureView};

use crate::figures::{Figure, Figures, Wreck};
use crate::held::{Hands, HeldGun};
use crate::make::{DEPTH, LIGHT, Slot, group, layout, target, uniform};
use crate::map::{MapModel, MapPipes};
use crate::math::{Mat4, V3, cross, dot, unit};
use crate::paper::{Paper, Papers};
use crate::post::{Post, PostTargets};
use crate::rails::{Beam, Rails};

pub const COMMON: &str = include_str!("shaders/common.wgsl");

/// Our gun has the nearest tenth of the depth to itself, so it never sticks in a wall.
const HANDS_FROM: f32 = 0.9;
const NEAR: f32 = 0.05;
const NEAR_HANDS: f32 = 0.01;
/// How far up its own direction the sun stands, and how far ahead of us its box is.
const SUN_FAR: f32 = 80.0;
const SUN_AHEAD: f32 = 10.0;

#[derive(Clone, Copy, Debug)]
pub struct View {
    pub eye: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    /// Up and down, in radians.
    pub fov: f32,
}

/// A light for the players alone, where they are to be looked at.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub at: [f32; 3],
    pub to: [f32; 3],
    pub color: [f32; 3],
    /// From its middle to its edge, in radians.
    pub angle: f32,
}

pub struct Scene<'a> {
    pub view: View,
    /// Seconds, for what moves by itself.
    pub time: f32,
    pub people: &'a [Figure],
    pub hands: Option<Hands>,
    pub beams: &'a [Beam],
    /// Those who were just shot.
    pub wrecks: &'a [Wreck],
    pub paper: &'a Paper,
    pub lamp: Option<Lamp>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    pub samples: u32,
    /// Texels across the sun's box, 0 for none.
    pub shadows: u32,
    pub glow: bool,
    pub corners: bool,
    /// No flashes, nothing that flickers.
    pub calm: bool,
}

impl Quality {
    pub const HIGH: Quality = Quality { samples: 4, shadows: 4096, glow: true, corners: true, calm: false };
    pub const LOW: Quality = Quality { samples: 1, shadows: 1024, glow: false, corners: false, calm: false };
}

pub struct Assets {
    pub env: Pack<Env>,
    pub body: Pack<Character>,
    pub gun: Pack<Gun>,
}

/// `Frame` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Frame {
    view_proj: Mat4,
    shadow: Mat4,
    eye: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    forward: [f32; 4],
    sun_dir: [f32; 4],
    sun: [f32; 4],
    fill_dir: [f32; 4],
    fill: [f32; 4],
    hemi_sky: [f32; 4],
    hemi_ground: [f32; 4],
    fog: [f32; 4],
    range: [f32; 4],
    share: [f32; 4],
    grade: [f32; 4],
    lamp_at: [f32; 4],
    lamp_way: [f32; 4],
    lamp: [f32; 4],
    studio: [[f32; 4]; 9],
    pulse_at: [[f32; 4]; 2],
    pulse: [[f32; 4]; 2],
}

struct Loaded {
    model: MapModel,
    light: Light,
    shading: Shading,
    lightmap: f32,
}

struct Screen {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    post: PostTargets,
}

pub struct Renderer {
    quality: Quality,
    numbers: wgpu::Buffer,
    sun_numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    sun_group: wgpu::BindGroup,
    shadow_map: wgpu::TextureView,
    studio: [f32; 9],
    walls: MapPipes,
    figures: Figures,
    held: HeldGun,
    rails: Rails,
    paper: Papers,
    post: Post,
    map: Option<Loaded>,
    screen: Option<Screen>,
    count: u32,
}

fn with(v: [f32; 3], w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

/// Where a view looks: right, up, forward.
fn axes(yaw: f32, pitch: f32) -> [V3; 3] {
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    [[cy, 0.0, -sy], [sy * sp, cp, cy * sp], [-cp * sy, sp, -cp * cy]]
}

impl Renderer {
    /// `format` is what [`aim_gpu::Presenter::format`] says: bytes that are already encoded.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat, assets: &Assets, quality: Quality) -> Renderer {
        use Slot::{Comparison, Cube, Depth, Uniform};
        let samples = quality.samples;
        let frame = layout(gpu, "frame", &[Uniform, Cube, Slot::Sampler, Depth, Comparison]);
        let numbers = uniform(gpu, "frame", &Frame::zeroed());
        let sun_numbers = uniform(gpu, "sun", &Frame::zeroed());
        let smooth = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let edge = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let studio = studio(gpu, &assets.env);
        let shadow_map = target(gpu, "shadow", (quality.shadows, quality.shadows), DEPTH, 1);
        // While the sun draws into its map, nobody can read it.
        let none = target(gpu, "no shadow", (1, 1), DEPTH, 1);
        let bind = |numbers: &wgpu::Buffer, shadow| {
            let parts = [
                numbers.as_entire_binding(),
                TextureView(&studio),
                Sampler(&smooth),
                TextureView(shadow),
                Sampler(&edge),
            ];
            group(gpu, "frame", &frame, &parts)
        };
        Renderer {
            quality,
            group: bind(&numbers, &shadow_map),
            sun_group: bind(&sun_numbers, &none),
            numbers,
            sun_numbers,
            shadow_map,
            studio: assets.env.head.sh,
            walls: MapPipes::new(gpu, &frame, samples),
            figures: Figures::new(gpu, &frame, samples, &assets.body, &assets.gun),
            held: HeldGun::new(gpu, &frame, samples, &assets.gun),
            rails: Rails::new(gpu, &frame, samples),
            paper: Papers::new(gpu, &frame, samples),
            post: Post::new(gpu, format, samples),
            map: None,
            screen: None,
            count: 0,
        }
    }

    pub fn quality(&self) -> Quality {
        self.quality
    }

    pub fn load(&mut self, gpu: &Gpu, map: &Pack<Map>) {
        self.map = Some(Loaded {
            model: self.walls.load(gpu, map),
            light: map.head.light,
            shading: map.head.shading,
            lightmap: map.head.lightmap.scale,
        });
    }

    /// `to` takes encoded bytes: `Frame::encoded`.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        size: (u32, u32),
        scene: &Scene,
        timer: Option<&aim_gpu::GpuTimer>,
    ) {
        if self.screen.as_ref().is_none_or(|s| s.size != size) {
            let color = target(gpu, "light", size, LIGHT, self.quality.samples);
            let depth = target(gpu, "depth", size, DEPTH, self.quality.samples);
            let post = self.post.targets(gpu, size, &color);
            self.screen = Some(Screen { size, color, depth, post });
        }
        let (Some(screen), Some(map)) = (&self.screen, &self.map) else { return };
        self.count = self.count.wrapping_add(1);

        let v = &scene.view;
        let [right, up, forward] = axes(v.yaw, v.pitch);
        let half = (v.fov / 2.0).tan();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let world = looking(v.eye, [right, up, forward], half, aspect, NEAR);
        let (sun_view, shadow) = self.sun(&map.light, v.eye, forward);
        let (light, share) = (&map.light, &map.shading);
        let calm = f32::from(u8::from(self.quality.calm));
        let times = |c: [f32; 3], k: f32| with(c.map(|v| v * k), k);
        let lamp = scene.lamp.unwrap_or(Lamp { at: [0.0; 3], to: [0.0, -1.0, 0.0], color: [0.0; 3], angle: 1.0 });
        let lamp_way = unit(std::array::from_fn(|i| lamp.at[i] - lamp.to[i]));
        let frame = Frame {
            view_proj: world,
            shadow,
            eye: with(v.eye, scene.time),
            right: with(right, 2.0 * half / size.1.max(1) as f32),
            up: with(up, size.1 as f32),
            forward: with(forward, calm),
            sun_dir: with(light.sun.dir, aspect),
            sun: times(light.sun.color, light.sun.intensity),
            fill_dir: with(light.fill.dir, 0.0),
            fill: times(light.fill.color, light.fill.intensity),
            hemi_sky: times(light.hemi.sky, light.hemi.intensity),
            hemi_ground: times(light.hemi.ground, light.hemi.intensity),
            fog: with(light.fog.color, 0.0),
            range: [light.fog.near, light.fog.far, light.exposure, light.env],
            share: [share.sun, share.fill, share.hemi, share.ibl],
            grade: [share.saturation, share.chroma_cap, share.shadow_lift, map.lightmap],
            lamp_at: with(lamp.at, lamp.angle.cos()),
            // three.js calls the soft part of the edge the penumbra: seven tenths of the angle here.
            lamp_way: with(lamp_way, (lamp.angle * 0.3).cos()),
            lamp: with(lamp.color, f32::from(u8::from(scene.lamp.is_some()))),
            studio: self.studio.map(|v| [v, 0.0, 0.0, 0.0]),
            pulse_at: scene.paper.pulses.map(|p| with(p.at, p.reach)),
            pulse: scene.paper.pulses.map(|p| with(p.color, 0.0)),
        };
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&frame));
        gpu.queue.write_buffer(&self.sun_numbers, 0, bytemuck::bytes_of(&Frame { view_proj: sun_view, ..frame }));
        self.figures.set(gpu, scene.people, scene.wrecks);
        self.rails.set(gpu, scene.beams);
        self.paper.set(gpu, scene.paper);
        if let Some(hands) = &scene.hands {
            let eye = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]];
            self.held.set(gpu, hands, looking([0.0; 3], eye, half, aspect, NEAR_HANDS), scene.time, self.quality.calm);
        }
        self.post.set(gpu, light.exposure, self.quality.glow, self.quality.corners, self.count);

        if self.quality.shadows > 0 {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sun"),
                depth_stencil_attachment: Some(depth(&self.shadow_map, 1.0)),
                timestamp_writes: timer.map(|t| t.writes(true, false)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.sun_group, &[]);
            self.walls.draw_shadow(&mut pass, &map.model);
            self.figures.draw(&mut pass, true);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &screen.color,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(depth(&screen.depth, 0.0)),
                timestamp_writes: timer.map(|t| t.writes(self.quality.shadows == 0, true)),
                ..Default::default()
            });
            let [w, h] = [size.0 as f32, size.1 as f32];
            pass.set_bind_group(0, &self.group, &[]);
            if scene.hands.is_some() {
                pass.set_viewport(0.0, 0.0, w, h, HANDS_FROM, 1.0);
                self.held.draw(&mut pass);
            }
            pass.set_viewport(0.0, 0.0, w, h, 0.0, HANDS_FROM);
            self.walls.draw(&mut pass, &map.model);
            // What flies about never hides a player.
            self.paper.draw_solid(&mut pass);
            self.figures.draw(&mut pass, false);
            self.rails.draw(&mut pass);
            self.paper.draw_light(&mut pass);
            if scene.hands.is_some_and(|h| h.flare > 0.0) {
                self.held.draw_flare(&mut pass);
            }
        }
        self.post.draw(encoder, &screen.post, self.quality.glow, to);
    }

    /// The sun's view of the part of the map ahead of us, and how a spot of the world is found in
    /// it. It moves by whole texels, or its edges would crawl.
    fn sun(&self, light: &Light, eye: V3, forward: V3) -> (Mat4, Mat4) {
        let to_sun = unit(light.sun.dir);
        let right = unit(cross([0.0, 1.0, 0.0], to_sun));
        let up = cross(to_sun, right);
        let level = forward[0].hypot(forward[2]).max(1e-4);
        let mut middle = eye;
        middle[0] += forward[0] / level * SUN_AHEAD;
        middle[2] += forward[2] / level * SUN_AHEAD;
        let texel = light.shadow_box / self.quality.shadows.max(1) as f32;
        let snap = |axis: V3| (dot(middle, axis) / texel).round() * texel;
        let (u, v, w) = (snap(right), snap(up), dot(middle, to_sun));
        let k = 2.0 / light.shadow_box;
        let deep = 1.0 / (2.0 * SUN_FAR);
        // Rows: right, up, and away from the sun, 0 at the sun and 1 as far behind the middle.
        let rows = |k: f32, flip: f32, shift: f32| {
            [
                [right[0] * k, right[1] * k, right[2] * k, -u * k + shift],
                [up[0] * k * flip, up[1] * k * flip, up[2] * k * flip, -v * k * flip + shift],
                [-to_sun[0] * deep, -to_sun[1] * deep, -to_sun[2] * deep, (w + SUN_FAR) * deep],
                [0.0, 0.0, 0.0, 1.0],
            ]
        };
        let columns = |m: Mat4| std::array::from_fn(|c| std::array::from_fn(|r| m[r][c]));
        (columns(rows(k, 1.0, 0.0)), columns(rows(k / 2.0, -1.0, 0.5)))
    }
}

fn depth(view: &wgpu::TextureView, far: f32) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment {
        view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(far),
            store: if far == 1.0 { wgpu::StoreOp::Store } else { wgpu::StoreOp::Discard },
        }),
        stencil_ops: None,
    }
}

/// From the world to the picture: near is 1 and infinity 0.
fn looking(eye: V3, [right, up, forward]: [V3; 3], half: f32, aspect: f32, near: f32) -> Mat4 {
    let row = |axis: V3, k: f32| [axis[0] * k, axis[1] * k, axis[2] * k, -dot(axis, eye) * k];
    let rows = [row(right, 1.0 / (half * aspect)), row(up, 1.0 / half), [0.0, 0.0, 0.0, near], row(forward, 1.0)];
    std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
}

fn studio(gpu: &Gpu, env: &Pack<Env>) -> wgpu::TextureView {
    let levels = &env.head.levels;
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("studio"),
        size: wgpu::Extent3d { width: levels[0].size, height: levels[0].size, depth_or_array_layers: 6 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (level, l) in (0..).zip(levels) {
        let to = wgpu::TexelCopyTextureInfo { mip_level: level, ..texture.as_image_copy() };
        let rows =
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(l.size * 2), rows_per_image: Some(l.size) };
        let size = wgpu::Extent3d { width: l.size, height: l.size, depth_or_array_layers: 6 };
        gpu.queue.write_texture(to, env.bytes(l.data), rows, size);
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(m: &Mat4, p: V3) -> [f32; 3] {
        let row = |r: usize| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
        [row(0) / row(3), row(1) / row(3), row(2) / row(3)]
    }

    #[test]
    fn the_crosshair_is_where_a_shot_goes() {
        let (eye, yaw, pitch) = ([1.0, 2.0, 3.0], 0.7f32, -0.3f32);
        let m = looking(eye, axes(yaw, pitch), 1.0, 16.0 / 9.0, NEAR);
        let dir = [-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()];
        let at = project(&m, std::array::from_fn(|i| eye[i] + dir[i] * 9.0));
        assert!(at[0].abs() < 1e-5 && at[1].abs() < 1e-5, "{at:?}");
        assert!((at[2] - NEAR / 9.0).abs() < 1e-6);
    }
}
