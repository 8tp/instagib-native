//! The row of the results: everyone on a block, on the map that was played
//! (`screens/results/row-stage.ts`). It is drawn over the finished world with the world's depth kept,
//! so that blocks come up out of its floor. Its lamps are its own, and so is its space: the floor
//! under the camera is in the middle of that, and the camera looks along -z.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};

use super::MomentsKit;
use crate::cloud::draw::{CloudKit, Clouds, Eye};
use crate::driver::GunNow;
use crate::extras::Extras;
use crate::figure::{Dress, Figure};
use crate::figures::{FigureBatch, FigureKit};
use crate::frame::{Frame, NEAR, axes, halves, looking, with};
use crate::guns::{GunBatch, GunKit};
use crate::make::{DEPTH, Kind, Manner, Pipe, Slot, buffer, group, layout, list, shader, target, uniform, write};
use crate::math::{Mat4, V3, cross, dot, unit};
use crate::paper::Bit;
use crate::robot::{bone, people};
use crate::scene::{COMMON, Renderer};

/// More never stand there.
pub const MOST_IN_ROW: usize = 8;
/// Each may stand on the colour of their team besides.
const MOST_BLOCKS: usize = MOST_IN_ROW * 2;
/// Pieces of paper in the air.
pub const MOST_FLAKES: usize = 260;
/// The most that a surface mirrors where somebody is this large: `large()` in `game/shine.ts`.
const MIRRORS: f32 = 0.7;
/// Only a hint of it on the armour: `rowHost` in `game.ts`.
const GLOW: f32 = 0.1;
/// The box the main light casts shadows in: half as wide and as high, where it begins and ends, and
/// its texels.
const BOX: [f32; 4] = [6.5, 4.5, 1.0, 26.0];
const TEXELS: u32 = 2048;
/// What their shadows fall on: left, back, width and depth. And how dark they are.
const FLOOR: [f32; 4] = [-8.0, -13.0, 16.0, 9.0];
const DARK: f32 = 0.42;
/// Without shadows: the colour of the soft patch, how dark, how deep, and how far it reaches beyond.
const SOFT: [f32; 4] = [0.02, 0.01, 0.03, 0.6];
const SOFT_DEEP: f32 = 2.6;
const SOFT_OVER: f32 = 0.8;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Block {
    middle: [f32; 4],
    size: [f32; 4],
    color: [f32; 4],
}

impl Block {
    pub fn new(middle: V3, size: V3, color: V3) -> Block {
        Block { middle: with(middle, 1.0), size: with(size, 0.0), color: with(color, 1.0) }
    }
}

/// What the row stands in.
#[derive(Clone, Copy, Debug, Default)]
pub struct RowLight {
    /// Where the main one stands, as seen from what it shines on, and that.
    pub key_at: V3,
    pub key_to: V3,
    pub key: V3,
    /// The way to the one behind them.
    pub rim_way: V3,
    pub rim: V3,
    pub sky: V3,
    pub ground: V3,
    /// The least of the map's soft light.
    pub around: f32,
    /// Of the whole picture.
    pub exposure: f32,
    /// The colour of a shadow.
    pub ink: V3,
}

/// Told anew for each picture.
#[derive(Default)]
pub struct Row {
    /// Otherwise it is only made ready.
    pub seen: bool,
    pub people: Vec<Figure>,
    pub blocks: Vec<Block>,
    pub paper: Vec<Bit>,
    pub light: RowLight,
    /// How high our eye is over the floor.
    pub eye: f32,
    /// From the middle of the row: how far to its left and right ends, and how far away it is.
    pub ends: [f32; 2],
    pub far: f32,
}

impl Figure {
    /// It is a taunt with the gun in the hands.
    pub fn armed_for(taunt: u8) -> bool {
        people().clip(taunt).is_some_and(|c| c.gun)
    }

    /// How high the joint of their head is, and that of the hand that is higher.
    pub fn reach(&self) -> [f32; 2] {
        let high = |b: usize| {
            let (m, p) = (&self.bones[b * 12 + 4..][..4], people().rest[b]);
            m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3]
        };
        [high(bone::HEAD), high(bone::HAND[0]).max(high(bone::HAND[1]))]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Ground {
    ink: [f32; 4],
    part: [f32; 4],
}

/// How blocks, their floor and paper are drawn: the same for every row, and made before the first one is
/// wanted.
pub(crate) struct RowPipes {
    parts: wgpu::BindGroupLayout,
    block: wgpu::RenderPipeline,
    block_shadow: wgpu::RenderPipeline,
    /// With the shadows of the main light, and without.
    floors: [wgpu::RenderPipeline; 2],
    flake: wgpu::RenderPipeline,
}

impl RowPipes {
    fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> RowPipes {
        let parts = layout(gpu, "row", &[Slot::Storage, Slot::Storage, Slot::Uniform]);
        let code = shader(gpu, "row", &[COMMON, include_str!("shaders/row.wgsl")]);
        let pipe = |entries, kind, samples| {
            let groups = &[frame, &parts];
            Pipe { gpu, label: "row", groups, shader: &code, entries, vertex: None, kind, samples, constants: &[] }
                .build()
        };
        let flat = Kind::Own(Manner { cull: None, ..Kind::Solid.manner() });
        RowPipes {
            block: pipe(["block_vertex", "block_fragment"], Kind::Solid, samples),
            block_shadow: pipe(["block_shadow", ""], Kind::Shadow, 1),
            floors: ["floor_fragment", "soft_fragment"].map(|dark| pipe(["floor_vertex", dark], Kind::Mark, samples)),
            flake: pipe(["flake_vertex", "flake_fragment"], flat, samples),
            parts,
        }
    }
}

pub(crate) struct RowKit {
    numbers: wgpu::Buffer,
    sun_numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    sun_group: wgpu::BindGroup,
    shadow: Option<wgpu::TextureView>,
    parts: wgpu::BindGroup,
    blocks: wgpu::Buffer,
    flakes: wgpu::Buffer,
    ground: wgpu::Buffer,
    people: FigureBatch,
    guns: GunBatch,
    lights: Extras,
    clouds: Clouds,
    seen: bool,
    light: RowLight,
    eye: f32,
    /// As it was seen last: the camera stands still.
    lens: Option<Eye>,
    count: [u32; 2],
}

impl RowKit {
    fn new(gpu: &Gpu, r: &Renderer, pipes: &RowPipes) -> RowKit {
        let shadow = (r.quality().shadows > 0).then(|| target(gpu, "row shadow", (TEXELS, TEXELS), DEPTH, 1));
        let numbers = uniform(gpu, "row", &Frame::zeroed());
        let sun_numbers = uniform(gpu, "row sun", &Frame::zeroed());
        let blocks = list::<Block>(gpu, "row blocks", MOST_BLOCKS);
        let flakes = list::<Bit>(gpu, "row paper", MOST_FLAKES);
        let ground = buffer(gpu, "row floor", wgpu::BufferUsages::UNIFORM, &[Ground::zeroed()]);
        RowKit {
            group: r.frame.bind(gpu, &numbers, shadow.as_ref().unwrap_or(&r.frame.none)),
            sun_group: r.frame.bind(gpu, &sun_numbers, &r.frame.none),
            numbers,
            sun_numbers,
            parts: group(
                gpu,
                "row",
                &pipes.parts,
                &[blocks.as_entire_binding(), flakes.as_entire_binding(), ground.as_entire_binding()],
            ),
            shadow,
            blocks,
            flakes,
            ground,
            people: r.figures.batch(gpu, MOST_IN_ROW),
            guns: r.guns.batch(gpu, MOST_IN_ROW),
            lights: Extras::new(gpu, &r.guns, MOST_IN_ROW),
            clouds: r.cloud_kit.batch(gpu, MOST_IN_ROW),
            seen: false,
            light: RowLight::default(),
            eye: 0.0,
            lens: None,
            count: [0; 2],
        }
    }

    /// As many of them as there is room for.
    fn tell(&mut self, gpu: &Gpu, row: &Row) {
        let blocks = &row.blocks[..row.blocks.len().min(MOST_BLOCKS)];
        let paper = &row.paper[..row.paper.len().min(MOST_FLAKES)];
        write(gpu, &self.blocks, blocks);
        write(gpu, &self.flakes, paper);
        self.count = [blocks.len() as u32, paper.len() as u32];
        let ground = if self.shadow.is_some() {
            Ground { ink: with(row.light.ink, DARK), part: FLOOR }
        } else {
            let [left, right] = [row.ends[0] - SOFT_OVER, row.ends[1] + SOFT_OVER];
            Ground { ink: SOFT, part: [left, -row.far - SOFT_DEEP / 2.0, right - left, SOFT_DEEP] }
        };
        write(gpu, &self.ground, &[ground]);
        (self.seen, self.light, self.eye) = (row.seen, row.light, row.eye);
    }

    /// The row through the same lens as the world: `world` is how that is seen.
    fn frame(&self, world: &Frame) -> Frame {
        let (rows, aspect) = (world.up[3], world.sun_dir[3]);
        let half = world.right[3] * rows / 2.0;
        let way = axes(0.0, world.forward[1].asin());
        let [right, up, forward] = way;
        let eye = [0.0, self.eye, 0.0];
        let (view, proj) = halves(eye, way, half, aspect, NEAR);
        let l = &self.light;
        let key = unit(std::array::from_fn(|i| l.key_at[i] - l.key_to[i]));
        Frame {
            view_proj: looking(eye, way, half, aspect, NEAR),
            view,
            proj,
            shadow: self.shadow.as_ref().map_or(nowhere(), |_| boxed(l.key_at, key, 0.5, -1.0, 0.5)),
            eye: with(eye, world.eye[3]),
            right: with(right, world.right[3]),
            up: with(up, rows),
            forward: with(forward, world.forward[3]),
            sun_dir: with(key, aspect),
            sun: with(l.key, 1.0),
            fill_dir: with(unit(l.rim_way), 0.0),
            fill: with(l.rim, 1.0),
            hemi_sky: with(l.sky, 1.0),
            hemi_ground: with(l.ground, 1.0),
            range: [1e8, 2e8, l.exposure, world.range[3].max(l.around)],
            share: [1.0; 4],
            studio: world.studio,
            rim: [0.0, 0.0, 0.0, MIRRORS],
            ..Frame::zeroed()
        }
    }
}

/// Where no shadow falls.
fn nowhere() -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    m[3] = [-9.0, -9.0, 0.0, 1.0];
    m
}

/// How the main light sees the row. `share`: of the picture a half is, `flip`: -1 for rows that go down.
fn boxed(at: V3, to_light: V3, share: f32, flip: f32, shift: f32) -> Mat4 {
    let [wide, high, near, far] = BOX;
    let right = unit(cross([0.0, 1.0, 0.0], to_light));
    let up = cross(to_light, right);
    let row = |axis: V3, k: f32, shift: f32| [axis[0] * k, axis[1] * k, axis[2] * k, shift - dot(axis, at) * k];
    let deep = -1.0 / (far - near);
    let rows = [
        row(right, share / wide, shift),
        row(up, flip * share / high, shift),
        row(to_light, deep, near * deep),
        [0.0, 0.0, 0.0, 1.0],
    ];
    std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
}

impl Renderer {
    /// A row will be wanted soon: what it needs is made on a thread of its own.
    pub fn expect_row(&mut self, gpu: &Gpu) {
        let (gpu, frame, samples) = (gpu.clone(), self.frame.layout.clone(), self.quality().samples);
        let pipes = &mut self.moments.row_pipes;
        pipes.want(0, &self.porter, move || Ok(RowPipes::new(&gpu, &frame, samples)));
        pipes.sort();
    }

    /// The row that is seen over the world from now on, or none. The camera is to stand on its spot. True
    /// when all they wear is here.
    pub fn line_up(&mut self, gpu: &Gpu, row: Option<&Row>, time: f32) -> bool {
        let Some(row) = row else {
            self.moments.row = None;
            return true;
        };
        self.expect_row(gpu);
        let Some(pipes) = self.moments.row_pipes.get(0) else { return false };
        let mut kit = self.moments.row.take().unwrap_or_else(|| Box::new(RowKit::new(gpu, self, pipes)));
        let mut all_here = self.guns.sort() & self.figures.sort();
        kit.tell(gpu, row);
        kit.people.clear();
        kit.guns.clear();
        kit.lights.clear();
        kit.clouds.clear();
        for f in row.people.iter().take(MOST_IN_ROW) {
            kit.people.add(gpu, &mut self.figures, &self.porter, f, true);
            if let Some(eye) = &kit.lens {
                kit.clouds.add(f, eye);
            }
            let Some(place) = f.gun else { continue };
            let Dress { gun, rail, .. } = f.dress();
            let shape = self.guns.shape(gpu, &self.porter, gun.finish);
            let now = GunNow::theirs(place, gun, *rail, f.since_shot, time, false);
            kit.lights.theirs(&now, gun);
            kit.guns.add(shape, now);
        }
        kit.people.write(gpu);
        kit.clouds.write(gpu);
        kit.lights.write(gpu);
        kit.guns.sort();
        kit.guns.write(gpu);
        all_here &= self.guns.sort() & self.figures.sort();
        self.moments.row = Some(kit);
        all_here
    }
}

/// What the picture of the world asks.
impl MomentsKit {
    /// How light the picture is, and how much of its glow there is: the row has its own.
    pub(crate) fn exposed(&self, exposure: f32, glow: f32) -> (f32, f32) {
        self.row.as_ref().filter(|r| r.seen).map_or((exposure, glow), |r| (r.light.exposure, glow * GLOW))
    }

    fn seen_row(&self) -> Option<(&RowKit, &RowPipes)> {
        self.row.as_deref().filter(|r| r.seen).zip(self.row_pipes.get(0))
    }

    /// Before the picture, which is seen like this.
    pub(crate) fn light_row(&mut self, gpu: &Gpu, world: &Frame) {
        let Some(kit) = &mut self.row else { return };
        let frame = kit.frame(world);
        gpu.queue.write_buffer(&kit.numbers, 0, bytemuck::bytes_of(&frame));
        if kit.shadow.is_some() {
            let way = unit(std::array::from_fn(|i| kit.light.key_at[i] - kit.light.key_to[i]));
            let sun = Frame { view_proj: boxed(kit.light.key_at, way, 1.0, 1.0, 0.0), ..frame };
            gpu.queue.write_buffer(&kit.sun_numbers, 0, bytemuck::bytes_of(&sun));
        }
        kit.lens = Some(Eye::of(&frame));
    }

    pub(crate) fn shade_row(&self, encoder: &mut wgpu::CommandEncoder, figures: &FigureKit, guns: &GunKit) {
        let Some((kit, pipes)) = self.seen_row() else { return };
        let Some(map) = &kit.shadow else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("row shadow"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: map,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &kit.sun_group, &[]);
        pass.set_bind_group(1, &kit.parts, &[]);
        pass.set_pipeline(&pipes.block_shadow);
        pass.draw(0..36, 0..kit.count[0]);
        kit.people.draw(figures, &mut pass, true);
        kit.guns.draw(guns, &mut pass, true);
    }

    /// Over all of the world, in its own depth.
    pub(crate) fn draw_row(
        &self,
        pass: &mut wgpu::RenderPass,
        (figures, guns, clouds): (&FigureKit, &GunKit, &CloudKit),
    ) {
        let Some((kit, pipes)) = self.seen_row() else { return };
        pass.set_bind_group(0, &kit.group, &[]);
        pass.set_bind_group(1, &kit.parts, &[]);
        pass.set_pipeline(&pipes.floors[usize::from(kit.shadow.is_none())]);
        pass.draw(0..6, 0..1);
        pass.set_pipeline(&pipes.block);
        pass.draw(0..36, 0..kit.count[0]);
        if kit.count[1] > 0 {
            pass.set_pipeline(&pipes.flake);
            pass.draw(0..6, 0..kit.count[1]);
        }
        kit.people.draw(figures, pass, false);
        kit.guns.draw(guns, pass, false);
        kit.lights.draw(guns, pass);
        kit.clouds.draw(clouds, pass);
    }
}
