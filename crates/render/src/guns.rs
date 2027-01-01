//! All guns. The standard one is one mesh whatever its finish; those of a shape of their own are
//! fetched when somebody has one, and until then their owner holds the standard one in its colours.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Gun, Pack, Part, Rgb};
use serde::Deserialize;

use crate::driver::GunNow;
use crate::extras::{ExtraKit, Mount};
use crate::looks::{self, FinishHead, Reader, Squeezed};
use crate::make::{Kind, Manner, Pipe, Setting, Slot, Ways, both, buffer, group, layout, list, write};
use crate::math::{Mat4, mul};
use crate::program::{Effect, Mesh, Numbers, Plain, Program};
use crate::scene::COMMON;
use crate::squeezed::{Corner, unpacked};
use crate::stock::{Porter, Shelf};

const GUNS: &str = include_str!("shaders/guns.wgsl");
const SKIN: &str = include_str!("shaders/made/gun_skin.wgsl");
const PLAIN: &str = include_str!("shaders/gun.wgsl");
const CUSTOM: &str = include_str!("shaders/custom.wgsl");
const FAR: &str = include_str!("shaders/made/gun_far.wgsl");

const PLAIN_CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 10 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32],
};
const CUSTOM_CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 13 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4],
};

/// `Finish` in guns.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FinishNumbers {
    colors: [[f32; 4]; 9],
    surfaces: [[f32; 4]; 9],
    edge: [f32; 4],
    accent: [f32; 4],
    accent_hot: [f32; 4],
    patterns: [[f32; 4]; 2],
    stains: [[f32; 4]; 2],
    paints: [[f32; 4]; 3],
}

fn with(c: Rgb, w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

impl FinishNumbers {
    fn new(f: &FinishHead) -> FinishNumbers {
        let plain = |c: Rgb| with(c, 0.0);
        FinishNumbers {
            colors: std::array::from_fn(|i| plain(f.colors[i])),
            surfaces: std::array::from_fn(|i| [f.surfaces[i][0], f.surfaces[i][1], 0.0, 0.0]),
            edge: with(f.edge, f.stain_keep),
            accent: with(f.accent, f.pattern),
            accent_hot: with(f.accent_hot, f.coil_white),
            patterns: [f.pattern_a, f.pattern_b].map(plain),
            stains: f.stains.map(plain),
            paints: f.paints.map(plain),
        }
    }
}

#[derive(Debug, Deserialize)]
struct Piece {
    mesh: Plain,
    effect: usize,
    place: [f32; 16],
}

#[derive(Debug, Deserialize)]
struct Detail {
    body: Squeezed,
    pieces: Vec<Piece>,
    /// Where a counter goes on it, if not where the standard gun has it.
    mount: Option<Mount>,
}

#[derive(Debug, Deserialize)]
struct ModelHead {
    hooks: String,
    both: bool,
    high: Detail,
    low: Detail,
    far: Squeezed,
    effects: Vec<Effect>,
}

/// The numbers that the effects around a custom gun ask for.
#[derive(Clone, Copy, Debug)]
pub enum Feed {
    Model,
    Time,
    Charge,
    Fire,
    Shot,
    Streak,
    Phase,
    Calm,
    Density,
    Pixels,
    Accent,
    Hot,
    Paint(usize),
    MeshToGun,
    Tip,
}

fn feed(name: &str) -> Option<Feed> {
    Some(match name {
        "model" => Feed::Model,
        "uTime" => Feed::Time,
        "uCharge" => Feed::Charge,
        "uFire" => Feed::Fire,
        "uShot" => Feed::Shot,
        "uStreak" => Feed::Streak,
        "uPhase" => Feed::Phase,
        "uCalm" => Feed::Calm,
        "uDensity" => Feed::Density,
        "uPx" => Feed::Pixels,
        "uA" => Feed::Accent,
        "uB" => Feed::Hot,
        "uC" => Feed::Paint(0),
        "uM" => Feed::Paint(1),
        "uL" => Feed::Paint(2),
        "uMeshToGun" => Feed::MeshToGun,
        "uTip" => Feed::Tip,
        _ => return None,
    })
}

struct Shown {
    mesh: Mesh,
    effect: usize,
    place: Mat4,
    /// The muzzle as the mesh sees it.
    tip: [f32; 3],
}

/// A gun with a shape of its own.
struct Model {
    near: Mesh,
    low: Mesh,
    far: Mesh,
    solid: Ways,
    effects: Vec<Program<Feed>>,
    near_pieces: Vec<Shown>,
    low_pieces: Vec<Shown>,
    mount: Option<Mount>,
}

/// How close somebody looks at a gun.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Closeness {
    /// In our hands, or alone on a page.
    Near,
    /// In the hands of a robot on a page.
    Low,
}

struct Corners {
    layout: wgpu::BindGroupLayout,
    frame: wgpu::BindGroupLayout,
    numbers: wgpu::BindGroupLayout,
    samples: u32,
    setting: Setting,
}

/// What guns are drawn with.
pub struct GunKit {
    corners: std::sync::Arc<Corners>,
    finishes: wgpu::Buffer,
    near: Ways,
    far: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    flare: wgpu::RenderPipeline,
    claw: wgpu::RenderPipeline,
    custom_far: wgpu::RenderPipeline,
    custom_shadow: wgpu::RenderPipeline,
    high: Mesh,
    low: Mesh,
    models: Shelf<Model>,
    pub extras: ExtraKit,
}

/// The guns of one picture, grouped by their shape.
pub struct GunBatch {
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    now: Vec<(Option<usize>, GunNow)>,
    told: Vec<GunNow>,
}

fn plain_mesh(gpu: &Gpu, gun: &Pack<Gun>, part: Part, label: &str) -> Mesh {
    let (corners, indices) = crate::squeezed::welded::<10>(gun.floats(part));
    Mesh::new(gpu, label, corners.as_flattened(), &indices)
}

impl GunKit {
    pub fn new(
        gpu: &Gpu,
        frame: &wgpu::BindGroupLayout,
        samples: u32,
        fine: bool,
        gun: &Pack<Gun>,
        setting: Setting,
    ) -> GunKit {
        let guns = layout(gpu, "guns", &[Slot::Storage, Slot::Storage]);
        let all = looks::all();
        let finishes: Vec<FinishNumbers> = all.finishes.iter().map(FinishNumbers::new).collect();
        let code = setting.shader(gpu, "gun", &[COMMON, GUNS, SKIN, PLAIN]);
        let (constants, groups) = (&[("FINE", f64::from(u8::from(fine)))], &[frame, &guns]);
        let pipe = |label, entries, vertex, kind, samples| Pipe {
            gpu,
            label,
            groups,
            shader: &code,
            entries,
            vertex,
            kind,
            samples,
            constants,
        };
        let corner = Some(PLAIN_CORNER);
        let far = setting.shader(gpu, "far guns", &[COMMON, GUNS, CUSTOM, FAR]);
        let custom = |label, entries, kind, samples| {
            let (vertex, groups) = (Some(CUSTOM_CORNER), &[frame, &guns]);
            Pipe { gpu, label, groups, shader: &far, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let open = Kind::Own(Manner { cull: None, ..Kind::Solid.manner() });
        let (near, ((far, extras), custom_far)) = both(
            || pipe("gun near", ["vertex", "near"], corner.clone(), setting.solid(), samples).both(),
            || {
                let far = || pipe("gun far", ["vertex", "far"], corner.clone(), setting.solid(), samples).build();
                let extras = || ExtraKit::new(gpu, &[frame, &guns], samples, GUNS, setting);
                both(|| (far(), extras()), || custom("custom gun far", ["vertex", "fragment"], open, samples))
            },
        );
        GunKit {
            finishes: buffer(gpu, "finishes", wgpu::BufferUsages::STORAGE, &finishes),
            near,
            far,
            shadow: pipe("gun shadow", ["shadow", ""], corner, Kind::Shadow, 1).build(),
            flare: pipe("flare", ["flare_vertex", "flare_fragment"], None, Kind::Flare, samples).build(),
            claw: pipe("claw", ["claw_vertex", "claw_fragment"], None, Kind::Glow, samples).build(),
            custom_far,
            custom_shadow: custom("custom gun shadow", ["shadow", ""], Kind::Shadow, 1),
            high: plain_mesh(gpu, gun, gun.head.high.vertices, "high gun"),
            low: plain_mesh(gpu, gun, gun.head.low.vertices, "low gun"),
            models: Shelf::new(all.models.len()),
            extras,
            corners: std::sync::Arc::new(Corners {
                layout: guns,
                frame: frame.clone(),
                numbers: Numbers::layout(gpu),
                samples,
                setting,
            }),
        }
    }

    pub fn batch(&self, gpu: &Gpu, most: usize) -> GunBatch {
        let numbers = list::<GunNow>(gpu, "guns", most);
        GunBatch {
            group: group(gpu, "guns", self.layout(), &self.told(&numbers)),
            numbers,
            now: Vec::with_capacity(most),
            told: Vec::with_capacity(most),
        }
    }

    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.corners.layout
    }

    /// What the shaders of guns read.
    pub fn told<'a>(&'a self, guns: &'a wgpu::Buffer) -> [wgpu::BindingResource<'a>; 2] {
        [guns.as_entire_binding(), self.finishes.as_entire_binding()]
    }

    /// What the standard gun is drawn with from near.
    pub fn metal(&self) -> &Ways {
        &self.near
    }

    /// Where a counter goes on a gun of its own shape.
    pub fn mount(&self, shape: usize) -> Option<Mount> {
        self.models.get(shape).and_then(|m| m.mount)
    }

    /// For the effects around guns.
    pub fn numbers(&self, gpu: &Gpu, most: usize) -> Numbers {
        Numbers::new(gpu, &self.corners.numbers, most)
    }

    pub fn numbers_layout(&self) -> &wgpu::BindGroupLayout {
        &self.corners.numbers
    }

    /// Takes in what was fetched. True when nothing more is on its way.
    pub fn sort(&mut self) -> bool {
        self.models.sort()
    }

    pub fn settled(&self) -> bool {
        self.models.settled()
    }

    /// The shape a finish has now: its own once that is here.
    pub fn shape(&mut self, gpu: &Gpu, porter: &Porter, finish: u16) -> Option<usize> {
        let which = looks::all().model(finish)?;
        if self.models.get(which).is_some() {
            return Some(which);
        }
        let (gpu, corners, read) = (gpu.clone(), self.corners.clone(), looks::reader()?);
        self.models.want(which, porter, move || model(&gpu, &corners, which, read));
        None
    }
}

fn model(gpu: &Gpu, corners: &Corners, which: usize, read: Reader) -> Result<Model, String> {
    let pack = looks::pack::<ModelHead>(read, &format!("looks/gun.{}.pack", looks::all().models[which]))?;
    let h = &pack.head;
    let mesh = |m: &Squeezed| {
        let (corners, indices) = unpacked(&pack, m);
        let flat = corners.iter().flat_map(|c: &Corner| {
            let [r, g, b, zone, rough, metal, glow, _] = c.row;
            let ([x, y, z], [nx, ny, nz]) = (c.at, c.normal);
            [x, y, z, nx, ny, nz, r, g, b, rough, metal, glow, zone]
        });
        Mesh::new(gpu, "custom gun", &flat.collect::<Vec<f32>>(), &indices)
    };
    let pieces = |d: &Detail| {
        let shown = |p: &Piece| {
            let place: Mat4 = std::array::from_fn(|c| std::array::from_fn(|r| p.place[c * 4 + r]));
            Shown {
                mesh: Mesh::plain(gpu, &pack, &p.mesh),
                effect: p.effect,
                tip: back_through(&place, [0.0, 0.03, -0.9]),
                place,
            }
        };
        d.pieces.iter().map(shown).collect()
    };
    let code = corners.setting.shader(gpu, "custom gun", &[COMMON, GUNS, CUSTOM, &h.hooks]);
    let cull = if h.both || corners.setting.both_sides { None } else { Some(wgpu::Face::Back) };
    let solid = Pipe {
        gpu,
        label: "custom gun",
        groups: &[&corners.frame, &corners.layout],
        shader: &code,
        entries: ["vertex", "fragment"],
        vertex: Some(CUSTOM_CORNER),
        kind: Kind::Own(Manner { cull, ..Kind::Solid.manner() }),
        samples: corners.samples,
        constants: &[],
    };
    let groups = [&corners.frame, &corners.numbers];
    Ok(Model {
        near: mesh(&h.high.body),
        low: mesh(&h.low.body),
        far: mesh(&h.far),
        solid: solid.both(),
        effects: h.effects.iter().map(|e| Program::new(gpu, groups, corners.samples, e, feed)).collect(),
        near_pieces: pieces(&h.high),
        low_pieces: pieces(&h.low),
        mount: h.high.mount,
    })
}

/// Where a point is for somebody in `place`, which turns, moves and scales evenly.
fn back_through(place: &Mat4, p: [f32; 3]) -> [f32; 3] {
    let off: [f32; 3] = std::array::from_fn(|i| p[i] - place[3][i]);
    std::array::from_fn(|c| {
        let axis = place[c];
        let long = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
        (axis[0] * off[0] + axis[1] * off[1] + axis[2] * off[2]) / long.max(1e-9)
    })
}

impl GunBatch {
    pub fn clear(&mut self) {
        self.now.clear();
    }

    pub fn add(&mut self, shape: Option<usize>, now: GunNow) {
        if self.now.len() < self.now.capacity() {
            self.now.push((shape, now));
        }
    }

    /// The same shapes next to each other: each is then drawn at one go.
    pub fn sort(&mut self) {
        self.now.sort_unstable_by_key(|g| g.0);
    }

    /// After the last one is in.
    pub fn write(&mut self, gpu: &Gpu) {
        self.told.clear();
        self.told.extend(self.now.iter().map(|g| g.1));
        write(gpu, &self.numbers, &self.told);
    }

    /// Those of each shape, one after the other.
    fn runs(&self) -> impl Iterator<Item = (Option<usize>, std::ops::Range<u32>)> {
        let mut at = 0;
        self.now.chunk_by(|a, b| a.0 == b.0).map(move |run| {
            let from = at;
            at += run.len() as u32;
            (run[0].0, from..at)
        })
    }

    /// In the hands of the others.
    pub fn draw(&self, kit: &GunKit, pass: &mut wgpu::RenderPass, shadow: bool) {
        if self.now.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        for (shape, who) in self.runs() {
            match shape.and_then(|s| kit.models.get(s)) {
                Some(model) => {
                    pass.set_pipeline(if shadow { &kit.custom_shadow } else { &kit.custom_far });
                    model.far.draw(pass, who);
                }
                None => {
                    pass.set_pipeline(if shadow { &kit.shadow } else { &kit.far });
                    kit.low.draw(pass, who);
                }
            }
        }
    }

    /// The flash at a muzzle in the hands of the others.
    pub fn draw_claws(&self, kit: &GunKit, pass: &mut wgpu::RenderPass) {
        if self.now.iter().any(|g| g.1.flare[2] > 0.0) {
            pass.set_pipeline(&kit.claw);
            pass.set_bind_group(1, &self.group, &[]);
            pass.draw(0..6, 0..self.now.len() as u32);
        }
    }

    /// One that is seen from near.
    pub fn draw_near(&self, kit: &GunKit, pass: &mut wgpu::RenderPass, which: u32, detail: Closeness) {
        let Some((shape, GunNow { place, .. })) = self.now.get(which as usize) else { return };
        pass.set_bind_group(1, &self.group, &[]);
        let who = which..which + 1;
        match shape.and_then(|s| kit.models.get(s)) {
            Some(model) => {
                pass.set_pipeline(model.solid.of(place));
                if detail == Closeness::Near { &model.near } else { &model.low }.draw(pass, who);
            }
            None => {
                // In somebody's hands its light is that of a gun in a match.
                let (program, mesh) =
                    if detail == Closeness::Near { (kit.near.of(place), &kit.high) } else { (&kit.far, &kit.low) };
                pass.set_pipeline(program);
                mesh.draw(pass, who);
            }
        }
    }

    /// The flare at our own muzzle.
    pub fn draw_flare(&self, kit: &GunKit, pass: &mut wgpu::RenderPass) {
        if self.now.first().is_some_and(|g| g.1.flare[0] > 0.0) {
            pass.set_pipeline(&kit.flare);
            pass.set_bind_group(1, &self.group, &[]);
            pass.draw(0..96, 0..1);
        }
    }
}

/// What floats and glows around custom guns, in one picture.
pub struct Sparks {
    numbers: Numbers,
    /// Shape, which of its effects, where that is, and where its numbers are.
    now: Vec<(usize, Closeness, usize, Mat4, u32)>,
}

impl Sparks {
    pub fn new(gpu: &Gpu, kit: &GunKit, most: usize) -> Sparks {
        Sparks { numbers: kit.numbers(gpu, most), now: Vec::with_capacity(most) }
    }

    pub fn clear(&mut self) {
        self.numbers.clear();
        self.now.clear();
    }

    /// `pixels`: how many a metre covers one metre away.
    pub fn add(
        &mut self,
        kit: &GunKit,
        shape: Option<usize>,
        gun: &GunNow,
        detail: Closeness,
        pixels: f32,
        calm: bool,
    ) {
        let Some((shape, model)) = shape.and_then(|s| Some((s, kit.models.get(s)?))) else { return };
        let Some(finish) = looks::all().finishes.get(gun.info[2] as usize) else { return };
        for (i, piece) in model.pieces(detail).iter().enumerate() {
            let fill = |feed, to: &mut [f32]| {
                let mut one = |v: f32| to[0] = v;
                match feed {
                    Feed::Time => one(gun.pace[0]),
                    Feed::Phase => one(gun.pace[1]),
                    Feed::Density => one(gun.pace[2]),
                    Feed::Charge => one(gun.state[0]),
                    Feed::Fire => one(gun.state[1]),
                    Feed::Shot => one(gun.state[2]),
                    Feed::Streak => one(gun.state[3]),
                    Feed::Calm => one(f32::from(u8::from(calm))),
                    Feed::Pixels => one(pixels),
                    Feed::Accent => to[..3].copy_from_slice(&finish.accent),
                    Feed::Hot => to[..3].copy_from_slice(&finish.accent_hot),
                    Feed::Paint(i) => to[..3].copy_from_slice(&finish.paints[i]),
                    Feed::Tip => to[..3].copy_from_slice(&piece.tip),
                    Feed::MeshToGun => to[..16].copy_from_slice(piece.place.as_flattened()),
                    Feed::Model => to[..16].copy_from_slice(mul(&gun.place, &piece.place).as_flattened()),
                }
            };
            if let Some(at) = self.numbers.add(&model.effects[piece.effect], fill) {
                self.now.push((shape, detail, i, gun.place, at));
            }
        }
    }

    pub fn write(&self, gpu: &Gpu) {
        self.numbers.write(gpu);
    }

    /// The solid ones with the gun, the others when everything solid is there.
    pub fn draw(&self, kit: &GunKit, pass: &mut wgpu::RenderPass, solid: bool) {
        for &(shape, detail, i, ref place, at) in &self.now {
            let Some(model) = kit.models.get(shape) else { continue };
            let piece = &model.pieces(detail)[i];
            let program = &model.effects[piece.effect];
            if program.solid == solid {
                self.numbers.with_placed(pass, program, place, at);
                piece.mesh.draw(pass, 0..1);
            }
        }
    }
}

impl Model {
    fn pieces(&self, detail: Closeness) -> &[Shown] {
        if detail == Closeness::Near { &self.near_pieces } else { &self.low_pieces }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::tests::sound;

    fn read(name: &str) -> Result<Vec<u8>, String> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        std::fs::read(root.join(name)).map_err(|e| e.to_string())
    }

    #[test]
    fn every_shader_of_a_gun_is_one_the_card_takes() {
        let mut wrong = Vec::new();
        for name in &looks::all().models {
            let head = looks::pack::<ModelHead>(read, &format!("looks/gun.{name}.pack")).unwrap().head;
            wrong.extend(sound(name, &[COMMON, GUNS, CUSTOM, &head.hooks]));
            wrong.extend(head.effects.iter().filter_map(|e| sound(&e.name, &[COMMON, e.text()])));
        }
        wrong.extend(sound("extras", &[COMMON, GUNS, crate::extras::TEXT]));
        wrong.extend(looks::all().beams.iter().filter_map(|e| sound(&e.name, &[COMMON, e.text()])));
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
