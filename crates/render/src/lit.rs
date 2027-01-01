//! People who do not stand in the world but in a light of their own: the row of the results, whoever won,
//! the best three on their blocks.

use aim_gpu::Gpu;
use bytemuck::Zeroable;
use serde::Deserialize;

use crate::cloud::draw::{CloudKit, Clouds, Eye};
use crate::driver::GunNow;
use crate::extras::Extras;
use crate::figure::{Dress, Figure};
use crate::figures::{FigureBatch, FigureKit};
use crate::frame::{Frame, with};
use crate::guns::{GunBatch, GunKit};
use crate::make::{DEPTH, target, uniform};
use crate::math::{Mat4, V3, cross, dot, unit};
use crate::scene::{Frames, Renderer};
use crate::stock::Porter;

/// The box the main lamp casts shadows in, from where that stands: half as wide and as high, where it
/// begins and ends; and the texels across.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Throw {
    pub half: [f32; 2],
    pub from: f32,
    pub to: f32,
    pub texels: u32,
}

/// How one picture of them is seen and lit. Nobody has a shadow on them, as in the web game: shadows fall
/// on what they stand on.
pub(crate) struct Lit {
    numbers: wgpu::Buffer,
    /// For people.
    pub group: wgpu::BindGroup,
    shadow: Option<Shadow>,
}

struct Shadow {
    throw: Throw,
    map: wgpu::TextureView,
    /// What the shadow falls on, and how the lamp sees them.
    numbers: [wgpu::Buffer; 2],
    groups: [wgpu::BindGroup; 2],
}

/// Where no shadow falls.
pub(crate) fn nowhere() -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    m[3] = [-9.0, -9.0, 0.0, 1.0];
    m
}

impl Throw {
    /// How the lamp at `at` sees it. `share`: of the picture a half is, `flip`: -1 for rows that go down.
    fn seen(&self, at: V3, to_light: V3, share: f32, flip: f32, shift: f32) -> Mat4 {
        let right = unit(cross([0.0, 1.0, 0.0], to_light));
        let up = cross(to_light, right);
        let row = |axis: V3, k: f32, shift: f32| [axis[0] * k, axis[1] * k, axis[2] * k, shift - dot(axis, at) * k];
        let deep = -1.0 / (self.to - self.from);
        let rows = [
            row(right, share / self.half[0], shift),
            row(up, flip * share / self.half[1], shift),
            row(to_light, deep, self.from * deep),
            [0.0, 0.0, 0.0, 1.0],
        ];
        std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
    }
}

impl Lit {
    /// `throw`: on a slow machine nothing has a shadow.
    pub fn new(gpu: &Gpu, frames: &Frames, label: &str, throw: Option<Throw>) -> Lit {
        let numbers = uniform(gpu, label, &Frame::zeroed());
        let shadow = throw.map(|throw| {
            let map = target(gpu, label, (throw.texels, throw.texels), DEPTH, 1);
            let numbers = [(); 2].map(|_| uniform(gpu, label, &Frame::zeroed()));
            let groups = [(&numbers[0], &map), (&numbers[1], &frames.none)].map(|(n, map)| frames.bind(gpu, n, map));
            Shadow { throw, map, numbers, groups }
        });
        Lit { group: frames.bind(gpu, &numbers, &frames.none), numbers, shadow }
    }

    pub fn has_shadows(&self) -> bool {
        self.shadow.is_some()
    }

    /// For what they stand on.
    pub fn below(&self) -> &wgpu::BindGroup {
        self.shadow.as_ref().map_or(&self.group, |s| &s.groups[0])
    }

    /// Before each picture. `lamp`: where the main one stands that the frame says the way to.
    pub fn tell(&self, gpu: &Gpu, frame: &Frame, lamp: V3) {
        let tell = |to, frame: &Frame| gpu.queue.write_buffer(to, 0, bytemuck::bytes_of(frame));
        tell(&self.numbers, &Frame { shadow: nowhere(), ..*frame });
        let Some(Shadow { throw, numbers, .. }) = &self.shadow else { return };
        let [x, y, z, _] = frame.sun_dir;
        let way = [x, y, z];
        tell(&numbers[0], &Frame { shadow: throw.seen(lamp, way, 0.5, -1.0, 0.5), ..*frame });
        tell(&numbers[1], &Frame { view_proj: throw.seen(lamp, way, 1.0, 1.0, 0.0), ..*frame });
    }

    /// What stands in the lamp's way, if that matters.
    pub fn shade(&self, encoder: &mut wgpu::CommandEncoder, draw: impl FnOnce(&mut wgpu::RenderPass)) {
        let Some(Shadow { map, groups, .. }) = &self.shadow else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("their shadow"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: map,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &groups[1], &[]);
        draw(&mut pass);
    }
}

/// Somebody with everything they wear and hold, as often as there is room for.
pub(crate) struct Crew {
    people: FigureBatch,
    guns: GunBatch,
    lights: Extras,
    clouds: Clouds,
    most: usize,
}

/// What they are drawn with.
pub(crate) type Kits<'a> = (&'a FigureKit, &'a GunKit, &'a CloudKit);

impl Crew {
    pub fn new(gpu: &Gpu, r: &Renderer, most: usize) -> Crew {
        Crew {
            people: r.figures.batch(gpu, most),
            guns: r.guns.batch(gpu, most),
            lights: Extras::new(gpu, &r.guns, most),
            clouds: r.cloud_kit.batch(gpu, most),
            most,
        }
    }

    /// Told anew for each picture. `lens`: how it is seen, if that is known yet.
    pub fn gather<'a>(
        &mut self,
        gpu: &Gpu,
        (figures, guns, porter): (&mut FigureKit, &mut GunKit, &Porter),
        who: impl Iterator<Item = &'a Figure>,
        lens: Option<&Eye>,
        (time, calm): (f32, bool),
    ) {
        self.people.clear();
        self.guns.clear();
        self.lights.clear();
        self.clouds.clear();
        for f in who.take(self.most) {
            self.people.add(gpu, figures, porter, f, true);
            if let Some(eye) = lens {
                self.clouds.add(f, eye);
            }
            let Some(place) = f.gun else { continue };
            let Dress { gun, rail, .. } = f.dress();
            let shape = guns.shape(gpu, porter, gun.finish);
            let now = GunNow::theirs(place, gun, *rail, f.since_shot, time, calm);
            self.lights.theirs(&now, gun);
            self.guns.add(shape, now);
        }
        self.people.write(gpu);
        self.clouds.write(gpu);
        self.lights.write(gpu);
        self.guns.sort();
        self.guns.write(gpu);
    }

    pub fn shade(&self, (figures, guns, _): Kits, pass: &mut wgpu::RenderPass) {
        self.people.draw(figures, pass, true);
        self.guns.draw(guns, pass, true);
    }

    pub fn draw(&self, (figures, guns, clouds): Kits, pass: &mut wgpu::RenderPass) {
        self.people.draw(figures, pass, false);
        self.guns.draw(guns, pass, false);
        self.lights.draw(guns, pass);
        self.clouds.draw(clouds, pass);
    }
}

/// `to` seen through this frame is moved by so much of half the picture, to the right and up.
pub(crate) fn moved(frame: &mut Frame, [right, up]: [f32; 2]) {
    for column in &mut frame.view_proj {
        column[0] += right * column[3];
        column[1] += up * column[3];
    }
    for column in &mut frame.proj {
        column[0] += right * column[3];
        column[1] += up * column[3];
    }
}

/// The way from a place to a lamp, and a number that goes with it.
pub(crate) fn lamp_way(from: V3, lamp: V3, more: f32) -> [f32; 4] {
    with(unit(std::array::from_fn(|i| lamp[i] - from[i])), more)
}
