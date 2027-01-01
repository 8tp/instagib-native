//! Draws the pool: its surface, its spray and the lens over it, and hands the walls what they need to
//! be wet. What happens in it is in `pool.rs`.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::Rgb;
use wgpu::BindingResource::{self, TextureView};

use crate::make::{Kind, Pipe, Slot, both, buffer, group, layout, list, shader, uniform, write};
use crate::map::WALLS;
use crate::scene::COMMON;
use crate::world::Detail;
use crate::world::lamps::{block_at, buzz_at};
use crate::world::lens::DROPS;
use crate::world::loops::{Sheet, loops};
use crate::world::pool::{Pool, WET_ROWS};
use crate::world::splash::Spray;

/// More spray than this is never in the air.
const MOST: usize = 360;

/// `Water` in water.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers {
    area: [f32; 4],
    now: [f32; 4],
    phase: [f32; 4],
    lean: [f32; 4],
    haze: [f32; 4],
    hall: [f32; 4],
    roof: [f32; 4],
    glass: [f32; 4],
    loops: [f32; 4],
    scale: [f32; 4],
    foam: [f32; 4],
    room: [f32; 4],
    pit: [f32; 4],
    damp: [f32; 4],
    block: [f32; 4],
    buzz: [f32; 4],
    dim: [f32; 4],
    /// The colours of a flat building: ceiling and walls.
    flat: [[f32; 4]; 2],
}

pub const WATER: &str = include_str!("../shaders/water.wgsl");

/// Those of water.wgsl.
pub fn switches(detail: Detail, rooms: bool) -> [(&'static str, f64); 3] {
    let on = |on: bool| f64::from(u8::from(on));
    [("RICH", on(detail == Detail::Rich)), ("PLAIN", on(detail == Detail::Plain)), ("ROOMS", on(rooms))]
}

/// `Lens` in surface.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Drops {
    numbers: [f32; 4],
    drops: [[f32; 4]; DROPS],
}

/// What every pool of one kind of building is drawn with.
pub struct WaterKit {
    pub parts: wgpu::BindGroupLayout,
    own: wgpu::BindGroupLayout,
    /// Lit, painted and unlit walls.
    pub walls: [wgpu::RenderPipeline; 3],
    surface: wgpu::RenderPipeline,
    spray: wgpu::RenderPipeline,
    shafts: wgpu::RenderPipeline,
    drops: wgpu::RenderPipeline,
    looped: wgpu::Sampler,
}

impl WaterKit {
    pub fn new(
        gpu: &Gpu,
        [frame, wall]: [&wgpu::BindGroupLayout; 2],
        samples: u32,
        (detail, rooms): (Detail, bool),
    ) -> WaterKit {
        use Slot::{Layers, Sampler, Storage, Texture, Uniform};
        let parts = layout(gpu, "water", &[Uniform, Layers, Layers, Texture, Texture, Texture, Sampler]);
        let own = layout(gpu, "lens", &[Uniform, Storage]);
        let wet = [include_str!("../shaders/wet.wgsl"), include_str!("../shaders/pool.wgsl")];
        let walls = shader(gpu, "wet walls", &[COMMON, WALLS, WATER, wet[0], wet[1]]);
        let over = shader(gpu, "water", &[COMMON, WATER, include_str!("../shaders/surface.wgsl")]);
        let [rich, plain, rooms] = switches(detail, rooms);
        let step = f64::from(step(detail));
        let wet = |label, entry, kind| {
            let (groups, entries) = (&[frame, wall, &parts], ["vertex", entry]);
            let constants = &[rich, plain, rooms, ("CHEAP", plain.1)];
            Pipe {
                gpu,
                label,
                groups,
                shader: &walls,
                entries,
                vertex: Some(crate::map::VERTEX),
                kind,
                samples,
                constants,
            }
            .build()
        };
        let pipe = |label, entries, kind| {
            let (groups, constants) = (&[frame, &own, &parts], &[rich, plain, rooms, ("STEP", step)]);
            Pipe { gpu, label, groups, shader: &over, entries, vertex: None, kind, samples, constants }.build()
        };
        let (lit, [paint, unlit]) = both(
            || wet("wet wall", "lit_wet", Kind::Solid),
            || [wet("wet paint", "paint_wet", Kind::Decal), wet("wet fixture", "unlit_wet", Kind::Solid)],
        );
        WaterKit {
            walls: [lit, paint, unlit],
            surface: pipe("water", ["sheet", "surface_light"], Kind::Cover),
            spray: pipe("spray", ["spray", "spray_light"], Kind::Cover),
            shafts: pipe("shafts", ["whole", "shafts"], Kind::Glow),
            drops: pipe("drops", ["whole", "drops"], Kind::Cover),
            looped: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("water"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: match detail {
                    Detail::Plain => wgpu::MipmapFilterMode::Nearest,
                    _ => wgpu::MipmapFilterMode::Linear,
                },
                anisotropy_clamp: [8, 2, 1][detail as usize],
                ..Default::default()
            }),
            parts,
            own,
        }
    }
}

/// Metres between two corners of the surface.
fn step(detail: Detail) -> f32 {
    if detail == Detail::Rich { 0.5 } else { 1.0 }
}

pub struct Water {
    pub pool: Pool,
    /// In flat colours: the light of the ceiling and of the walls.
    pub flat: Option<[Rgb; 2]>,
    rich: bool,
    numbers: wgpu::Buffer,
    ripples: wgpu::Texture,
    shore: wgpu::Texture,
    wet: wgpu::Texture,
    pub group: wgpu::BindGroup,
    lens: wgpu::Buffer,
    list: wgpu::Buffer,
    own: wgpu::BindGroup,
    corners: wgpu::Buffer,
    count: u32,
    sprays: Vec<Spray>,
    frames: [f32; 2],
    drips: bool,
}

impl Water {
    pub fn new(gpu: &Gpu, kit: &WaterKit, pool: Pool, detail: Detail) -> Water {
        let look = pool.look();
        let made = loops(detail, &look.wave, &look.net);
        let grid = pool.grid();
        let size = [grid.nx as u32, grid.nz as u32];
        let numbers = uniform(gpu, "water", &Numbers::zeroed());
        let (waves, net) = (layers(gpu, "ripples", &made.waves), layers(gpu, "light", &made.net));
        let ripples = plain(gpu, "pushed", size, wgpu::TextureFormat::Rgba8Unorm);
        let shore = plain(gpu, "shore", size, wgpu::TextureFormat::Rg8Unorm);
        let wet = plain(gpu, "wet", [WET_ROWS as u32, 1], wgpu::TextureFormat::R8Unorm);
        let see = |t: &wgpu::Texture| t.create_view(&Default::default());
        let bindings = [
            numbers.as_entire_binding(),
            TextureView(&waves),
            TextureView(&net),
            TextureView(&see(&ripples)),
            TextureView(&see(&shore)),
            TextureView(&see(&wet)),
            BindingResource::Sampler(&kit.looped),
        ];
        let lens = uniform(gpu, "lens", &Drops::zeroed());
        let list = list::<Spray>(gpu, "spray", MOST);
        let [x0, z0, x1, z1] = pool.area();
        let many = |a: f32, b: f32| ((b - a) / step(detail)).round() as u32;
        let (nx, nz) = (many(x0, x1), many(z0, z1));
        let corners: Vec<u32> = (0..nx * nz)
            .flat_map(|i| {
                let a = i / nx * (nx + 1) + i % nx;
                let b = a + nx + 1;
                [a, b, a + 1, a + 1, b, b + 1]
            })
            .collect();
        Water {
            flat: None,
            rich: detail == Detail::Rich,
            group: group(gpu, "water", &kit.parts, &bindings),
            own: group(gpu, "lens", &kit.own, &[lens.as_entire_binding(), list.as_entire_binding()]),
            numbers,
            ripples,
            shore,
            wet,
            lens,
            list,
            corners: buffer(gpu, "water", wgpu::BufferUsages::INDEX, &corners),
            count: corners.len() as u32,
            sprays: Vec::with_capacity(MOST),
            frames: [made.waves.frames as f32, made.net.frames as f32],
            drips: false,
            pool,
        }
    }

    /// Whether the building stands over it, with lamps that go out.
    pub fn rooms(&self) -> bool {
        self.pool.look().rooms.is_some()
    }

    /// Tells the card how things stand, for a picture so much wider than high.
    pub fn set(&mut self, gpu: &Gpu, match_ms: f64, calm: bool, aspect: f32) {
        let pool = &mut self.pool;
        let grid = pool.grid();
        if std::mem::take(&mut pool.ripples.changed) {
            fill(gpu, &self.ripples, &pool.ripples.pixels, grid.nx as u32 * 4);
        }
        if std::mem::take(&mut pool.shore_changed)
            && let Some(shore) = pool.shore()
        {
            fill(gpu, &self.shore, &shore.pixels, grid.nx as u32 * 2);
        }
        fill(gpu, &self.wet, &pool.wet, WET_ROWS as u32);
        pool.splashes.flying(&mut self.sprays);
        write(gpu, &self.list, &self.sprays);

        let look = pool.look();
        let round = (pool.seconds / look.wave.seconds).fract();
        let [waves, nets] = self.frames;
        let [low, high] = pool.band();
        let pair = |[a, b]: [f32; 2], c: f32, d: f32| [a, b, c, d];
        let roof = look.roof.as_ref();
        let mut numbers = Numbers {
            area: pool.area(),
            now: [pool.tide.level as f32, pool.seconds, f32::from(u8::from(pool.under)), pool.warn],
            phase: [round * waves, round * nets, waves, nets],
            lean: pair(look.sun, low, 1.0 / high),
            haze: [look.haze[0], look.haze[1], look.haze[2], pool.rush],
            hall: look.hall,
            roof: roof.map_or([0.0; 4], |r| [r.y, r.half, r.x, r.pane]),
            glass: [roof.and_then(|r| r.bays.last().copied()).unwrap_or(0.0), look.cover, look.mirror, 0.0],
            loops: [look.wave.tile, look.wave.slope, look.wave.height, look.net.tile],
            scale: [look.net.range, look.shore.dist, look.shore.top, 0.0],
            foam: pair(look.foam, 0.0, 0.0),
            dim: [1.0, 1.0, 0.0, 0.0],
            flat: self.flat.map_or([[0.0; 4]; 2], |c| c.map(|[r, g, b]| [r, g, b, 1.0])),
            ..Numbers::zeroed()
        };
        if let Some(r) = &look.rooms {
            let (block, bright) = block_at(match_ms, r.blocks.len(), calm);
            let three = |v: [f32; 3]| [v[0], v[1], v[2], 0.0];
            numbers.room = three(r.y);
            numbers.pit = r.pit;
            numbers.damp = three(r.damp);
            numbers.buzz = three(r.buzz);
            numbers.block = r.blocks.get(block).copied().unwrap_or_default();
            numbers.dim = [bright as f32, buzz_at(match_ms, calm) as f32, 0.0, 0.0];
        }
        gpu.queue.write_buffer(&self.numbers, 0, bytemuck::bytes_of(&numbers));
        let wet = pool.lens.wet(aspect);
        self.drips = wet.is_some();
        let lens = Drops { numbers: [pool.lens.shafts, aspect, 0.0, 0.0], drops: wet.unwrap_or_default() };
        gpu.queue.write_buffer(&self.lens, 0, bytemuck::bytes_of(&lens));
    }

    /// After everything solid, and before the rails: those shine as in air.
    pub fn draw(&self, kit: &WaterKit, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&kit.surface);
        pass.set_bind_group(1, &self.own, &[]);
        pass.set_bind_group(2, &self.group, &[]);
        pass.set_index_buffer(self.corners.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, 0..1);
        if !self.sprays.is_empty() {
            pass.set_pipeline(&kit.spray);
            pass.draw(0..6, 0..self.sprays.len() as u32);
        }
        if self.rich && self.pool.under && self.pool.lens.shafts > 0.02 {
            pass.set_pipeline(&kit.shafts);
            pass.draw(0..3, 0..1);
        }
    }

    /// Over everything but our own hands.
    pub fn draw_lens(&self, kit: &WaterKit, pass: &mut wgpu::RenderPass) {
        if self.drips {
            pass.set_pipeline(&kit.drops);
            pass.set_bind_group(1, &self.own, &[]);
            pass.set_bind_group(2, &self.group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

fn plain(gpu: &Gpu, label: &str, [width, height]: [u32; 2], format: wgpu::TextureFormat) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn fill(gpu: &Gpu, to: &wgpu::Texture, pixels: &[u8], row: u32) {
    let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
    gpu.queue.write_texture(to.as_image_copy(), pixels, rows, to.size());
}

/// All frames of a loop, with their smaller copies.
fn layers(gpu: &Gpu, label: &str, s: &Sheet) -> wgpu::TextureView {
    let levels = 32 - s.size.leading_zeros();
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: s.size, height: s.size, depth_or_array_layers: s.frames },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if s.deep == 4 { wgpu::TextureFormat::Rgba8Unorm } else { wgpu::TextureFormat::R8Unorm },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let put = |level: u32, s: &Sheet| {
        let to = wgpu::TexelCopyTextureInfo { mip_level: level, ..texture.as_image_copy() };
        let rows = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(s.size * s.deep),
            rows_per_image: Some(s.size),
        };
        let size = wgpu::Extent3d { width: s.size, height: s.size, depth_or_array_layers: s.frames };
        gpu.queue.write_texture(to, &s.pixels, rows, size);
    };
    put(0, s);
    let mut small = s.halved();
    for level in 1..levels {
        put(level, &small);
        small = small.halved();
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}
