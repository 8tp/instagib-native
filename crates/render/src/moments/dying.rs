//! Robots to whom a finisher does more than tear them apart.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Character, Pack};

use crate::figure::{Dress, Pose, Wreck};
use crate::figures::{Body, CORNER, Person, from_file};
use crate::looks;
use crate::make::{Kind, Pipe, Slot, buffer, group, layout, list, shader, write};
use crate::math::V3;
use crate::scene::COMMON;
use crate::stock::{Porter, Shelf};

/// At once. More than four in one place are not seen apart.
const MOST: usize = 8;
/// Slices of one robot.
pub const BANDS: usize = 8;
/// Classic comes with every match.
const OTHERS: [&str; 3] = ["chunk", "dart", "crumb"];

/// What is done to a robot besides falling apart, now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fate {
    /// Seconds since the hit.
    pub since: f32,
    pub calm: bool,
    /// Above this height nothing glows half a second later.
    pub knee: f32,
    /// The light from within is another colour in every part, and this strong.
    pub rainbow: f32,
    /// The glow along whatever eats it.
    pub edge: V3,
    /// 0 to 1: burnt black.
    pub ash: f32,
    /// What colour of glass it is, and how much of it is.
    pub crystal: V3,
    pub frozen: f32,
    /// Lightning that crawls over it; above 1 the lines are wider.
    pub arc: V3,
    pub arcs: f32,
    /// The direction it dissolves from, and how little of that is chance.
    pub way: [f32; 4],
    /// 0 to 1: gone.
    pub gone: f32,
    /// How high it is charred, in metres from its feet.
    pub charred: Option<f32>,
    /// It is cut into slices this high, which are this far out of their way, 0 to 1.
    pub slices: Option<[f32; 2]>,
    /// Along here they slide.
    pub aside: V3,
    /// When each of them is gone, and how far it goes.
    pub bands: [[f32; 2]; BANDS],
    pub shadow: bool,
}

impl Default for Fate {
    fn default() -> Fate {
        Fate {
            since: 0.0,
            calm: false,
            knee: -1e4,
            rainbow: 0.0,
            edge: [0.0; 3],
            ash: 0.0,
            crystal: [0.0; 3],
            frozen: 0.0,
            arc: [0.0; 3],
            arcs: 0.0,
            way: [0.0; 4],
            gone: 0.0,
            charred: None,
            slices: None,
            aside: [0.0; 3],
            bands: [[9.0, 0.0]; BANDS],
            shadow: true,
        }
    }
}

/// Somebody who is dying, as they are now.
#[derive(Clone, Copy, Debug)]
pub struct Dying {
    pub body: Wreck,
    pub fate: Fate,
}

/// `Dying` in dying.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Numbers([[f32; 4]; 7 + BANDS]);

fn with(c: V3, w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

impl Numbers {
    fn new(f: &Fate) -> Numbers {
        let [high, out] = f.slices.unwrap_or_default();
        let mut all = [[0.0; 4]; 7 + BANDS];
        all[..7].copy_from_slice(&[
            [f.since, f32::from(u8::from(f.calm)), f.knee, f32::from(u8::from(f.rainbow > 0.0))],
            with(f.edge, f.ash),
            with(f.crystal, f.frozen),
            with(f.arc, f.arcs),
            f.way,
            [f.gone, f.charred.unwrap_or(-2.0), high, out],
            with(f.aside, f.rainbow),
        ]);
        for (to, [gone, far]) in all[7..].iter_mut().zip(f.bands) {
            *to = [gone, far, 0.0, 0.0];
        }
        Numbers(all)
    }
}

/// As the living have it, with the light from within that only a dying one has.
fn person(w: &Wreck) -> Person {
    let mut rows: [[f32; 4]; 11] = bytemuck::cast(Person::ours(&w.dress));
    // (That one is for our own arms, which are drawn darker.)
    rows[1][3] = w.dress.paint.lift;
    rows[3][3] = w.dress.paint.rim_strength;
    rows[4] = with(w.glow, w.burnt);
    bytemuck::cast(rows)
}

pub struct DyingKit {
    body: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    parts: wgpu::BindGroupLayout,
    group: wgpu::BindGroup,
    people: wgpu::Buffer,
    bones: wgpu::Buffer,
    fates: wgpu::Buffer,
    classic: (wgpu::Buffer, u32),
    others: Shelf<Body>,
    /// Which body each has, and whether it has a shadow.
    now: Vec<(u8, bool)>,
    told: Vec<Person>,
    poses: Vec<Pose>,
    told_fates: Vec<Numbers>,
}

/// The body that is part of every match's own file (`figures.rs` reads it the same way).
fn classic(pack: &Pack<Character>) -> Vec<u32> {
    let corners = pack.floats(pack.head.vertices).as_chunks::<17>().0;
    let flat = corners.iter().flat_map(|v| {
        let edges = (0..3).map(|k| if v[13 + k] > 0.5 { 32 << k } else { 0 }).sum::<u32>();
        let bits = v[16].round() as u32 | edges;
        v[..13].iter().map(|v| v.to_bits()).chain([bits])
    });
    flat.collect()
}

/// The shader of the living, whose last step is ours to call.
fn lit() -> String {
    let text = include_str!("../shaders/figures.wgsl");
    let from = "@fragment\nfn body_fragment(v: Out) -> @location(0) vec4f {";
    assert!(text.contains(from), "figures.wgsl has another body_fragment");
    text.replace(from, "fn body_lit(v: Out) -> vec4f {")
}

impl DyingKit {
    pub fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32, pack: &Pack<Character>) -> DyingKit {
        let parts = layout(gpu, "dying", &[Slot::Storage, Slot::Storage, Slot::Storage]);
        let text = [COMMON, &lit(), include_str!("made/dying_skin.wgsl"), include_str!("shaders/dying.wgsl")];
        let code = shader(gpu, "dying", &text);
        let pipe = |label, entries, kind, samples| {
            let (groups, vertex) = (&[frame, &parts], Some(CORNER));
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let corners = classic(pack);
        DyingKit::with(
            gpu,
            [
                pipe("dying", ["dying_vertex", "dying_fragment"], Kind::Solid, samples),
                pipe("dying shadow", ["dying_shadow", ""], Kind::Shadow, 1),
            ],
            parts,
            (buffer(gpu, "body", wgpu::BufferUsages::VERTEX, &corners), (corners.len() / 14) as u32),
        )
    }

    /// The same once more, for other people.
    pub fn again(&self, gpu: &Gpu) -> DyingKit {
        DyingKit::with(gpu, [self.body.clone(), self.shadow.clone()], self.parts.clone(), self.classic.clone())
    }

    fn with(
        gpu: &Gpu,
        [body, shadow]: [wgpu::RenderPipeline; 2],
        parts: wgpu::BindGroupLayout,
        classic: (wgpu::Buffer, u32),
    ) -> DyingKit {
        let people = list::<Person>(gpu, "dying people", MOST);
        let bones = list::<Pose>(gpu, "dying bones", MOST);
        let fates = list::<Numbers>(gpu, "fates", MOST);
        let all = [people.as_entire_binding(), bones.as_entire_binding(), fates.as_entire_binding()];
        DyingKit {
            body,
            shadow,
            group: group(gpu, "dying", &parts, &all),
            parts,
            people,
            bones,
            fates,
            classic,
            others: Shelf::new(OTHERS.len()),
            now: Vec::with_capacity(MOST),
            told: Vec::with_capacity(MOST),
            poses: Vec::with_capacity(MOST),
            told_fates: Vec::with_capacity(MOST),
        }
    }

    /// Somebody of this shape is here, and may be shot.
    pub fn want(&mut self, gpu: &Gpu, porter: &Porter, dress: &Dress) {
        let Some(other) = usize::from(dress.body).checked_sub(1).filter(|o| *o < OTHERS.len()) else { return };
        if self.others.get(other).is_none()
            && let Some(read) = looks::reader()
        {
            let gpu = gpu.clone();
            self.others
                .want(other, porter, move || from_file(&gpu, &format!("looks/body.{}.pack", OTHERS[other]), read));
        }
    }

    /// Takes in what was fetched. True when nothing more is on its way.
    pub fn sort(&mut self) -> bool {
        self.others.sort()
    }

    pub fn set(&mut self, gpu: &Gpu, all: &[Dying]) {
        self.now.clear();
        self.told.clear();
        self.poses.clear();
        self.told_fates.clear();
        // The last ones, for those are the ones to be seen.
        for d in &all[all.len().saturating_sub(MOST)..] {
            self.now.push((d.body.dress.body, d.fate.shadow));
            self.told.push(person(&d.body));
            self.poses.push(d.body.bones);
            self.told_fates.push(Numbers::new(&d.fate));
        }
        write(gpu, &self.people, &self.told);
        write(gpu, &self.bones, self.poses.as_flattened());
        write(gpu, &self.fates, &self.told_fates);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, shadow: bool) {
        if self.now.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(if shadow { &self.shadow } else { &self.body });
        for (i, (body, _)) in (0..).zip(&self.now).filter(|(_, n)| n.1 || !shadow) {
            match usize::from(*body).checked_sub(1).and_then(|o| self.others.get(o)) {
                Some(body) => body.draw(pass, i..i + 1),
                None => {
                    pass.set_vertex_buffer(0, self.classic.0.slice(..));
                    pass.draw(0..self.classic.1, i..i + 1);
                }
            }
        }
    }
}
