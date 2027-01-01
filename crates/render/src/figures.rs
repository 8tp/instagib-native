//! Everybody else: the four bodies, with what they wear.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Character, Pack};
use serde::Deserialize;

use crate::arms::{ArmBatch, ArmKit};
use crate::figure::{Dress, Figure, Pose, Wreck};
use crate::gear::wardrobe;
use crate::looks::{self, Reader, Squeezed};
use crate::make::{Ground, Kind, Pipe, Setting, Slot, both, buffer, group, layout, list, write};
use crate::math::Mat4;
use crate::outline::{self, Hull, LINE};
use crate::robot::bone;
use crate::scene::COMMON;
use crate::squeezed::unpacked;
use crate::stock::{Porter, Shelf};
use crate::things::Thing;
use crate::wear::{WearBatch, WearKit};

/// The server lets fewer into a room. Those who were just shot come on top.
pub const MOST: usize = 32;
/// Classic is there from the beginning; until one of the others is, it stands in for them.
const OTHERS: [&str; 3] = ["chunk", "dart", "crumb"];

/// `Person` in figures.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Person {
    color: [f32; 4],
    core: [f32; 4],
    slits: [f32; 4],
    rim: [f32; 4],
    fate: [f32; 4],
    dye: [f32; 4],
    finish: [f32; 4],
    dye_abc: [[f32; 4]; 3],
    press: [f32; 4],
}

pub(crate) const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 14 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Uint32],
};

#[derive(Debug, Deserialize)]
struct BodyHead {
    mesh: Squeezed,
}

/// Three corners a triangle, for its edges are drawn.
pub(crate) struct Body {
    corners: wgpu::Buffer,
    count: u32,
    /// Not of arms.
    hull: Option<Hull>,
}

/// What robots are drawn with.
pub struct FigureKit {
    layout: wgpu::BindGroupLayout,
    body: wgpu::RenderPipeline,
    /// Of somebody who was shot, in a match.
    wreck: wgpu::RenderPipeline,
    body_shadow: wgpu::RenderPipeline,
    line: wgpu::RenderPipeline,
    classic: Body,
    others: Shelf<Body>,
    pub(crate) arms: ArmKit,
    pub wear: WearKit,
}

/// The robots of one picture.
pub struct FigureBatch {
    people: wgpu::Buffer,
    bones: wgpu::Buffer,
    group: wgpu::BindGroup,
    most: usize,
    /// Which body each has, and whether there is no line around it; the same ones next to each other.
    now: Vec<(u8, bool, Person, usize)>,
    told: Vec<Person>,
    poses: Vec<Pose>,
    told_poses: Vec<Pose>,
    /// Of those who are shown large.
    hands: ArmBatch,
    worn: WearBatch,
}

fn with(c: [f32; 3], w: f32) -> [f32; 4] {
    [c[0], c[1], c[2], w]
}

/// Nothing of the head is that high.
const NO_HAT: [f32; 4] = [1e3, 0.0, 0.0, 1.0];

impl Person {
    fn new(d: &Dress, safe: bool, far: [f32; 3], fate: [f32; 4], hat: bool) -> Person {
        let p = &d.paint;
        let worn = d.gear[0].filter(|_| hat).and_then(|g| wardrobe().item(g.item));
        let [mode, speed, size] = p.pattern;
        Person {
            color: with(p.color, f32::from(u8::from(safe))),
            core: with(p.core, p.lift),
            slits: with(p.slits, 0.0),
            rim: with(p.rim, p.rim_strength),
            fate,
            dye: [mode, speed, size, d.spots],
            finish: [p.finish[0], p.finish[1], 0.0, 0.0],
            dye_abc: [with(p.a, far[0]), with(p.b, far[1]), with(p.c, far[2])],
            press: worn.and_then(|h| h.press(d.body)).unwrap_or(NO_HAT),
        }
    }

    /// Ourselves, as we see our own arms: the rim and the light that make a robot readable across the
    /// arena are far too much half a metre from the eye.
    pub fn ours(d: &Dress) -> Person {
        let mut person = Person::new(d, false, [0.0; 3], [0.0; 4], false);
        person.rim[3] *= 0.18;
        person.core[3] *= 0.15;
        person
    }
}

/// The body that is part of every match's own file.
fn classic(gpu: &Gpu, pack: &Pack<Character>) -> Body {
    let corners = pack.floats(pack.head.vertices).as_chunks::<17>().0;
    let flat = corners.iter().flat_map(|v| {
        let edges = (0..3).map(|k| if v[13 + k] > 0.5 { 32 << k } else { 0 }).sum::<u32>();
        let bits = v[16].round() as u32 | edges;
        v[..13].iter().map(|v| v.to_bits()).chain([bits])
    });
    body(gpu, &flat.collect::<Vec<u32>>(), true)
}

fn body(gpu: &Gpu, corners: &[u32], hull: bool) -> Body {
    Body {
        corners: buffer(gpu, "body", wgpu::BufferUsages::VERTEX, corners),
        count: (corners.len() / 14) as u32,
        hull: hull.then(|| Hull::new(gpu, corners)),
    }
}

impl Body {
    pub fn draw(&self, pass: &mut wgpu::RenderPass, who: std::ops::Range<u32>) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.draw(0..self.count, who);
    }
}

pub(crate) fn from_file(gpu: &Gpu, name: &str, read: Reader) -> Result<Body, String> {
    Ok(body(gpu, &corners(name, read)?, false))
}

/// Fourteen words each, as [`CORNER`] says.
fn corners(name: &str, read: Reader) -> Result<Vec<u32>, String> {
    let pack = looks::pack::<BodyHead>(read, name)?;
    let (corners, _) = unpacked(&pack, &pack.head.mesh);
    let flat = corners.iter().flat_map(|c| {
        let floats = c.at.into_iter().chain(c.normal).chain(c.row[..7].iter().copied());
        floats.map(f32::to_bits).chain([u32::from(c.bits)])
    });
    Ok(flat.collect())
}

impl FigureKit {
    pub fn new(
        gpu: &Gpu,
        frame: &wgpu::BindGroupLayout,
        samples: u32,
        pack: &Pack<Character>,
        setting: Setting,
    ) -> FigureKit {
        let parts = layout(gpu, "figures", &[Slot::Storage, Slot::Storage]);
        let text = [COMMON, include_str!("shaders/figures.wgsl"), include_str!("shaders/made/body_skin.wgsl")];
        let code = setting.shader(gpu, "figures", &text);
        let pipe = |label, entries, kind, samples| {
            let corner = if kind == LINE { outline::CORNER } else { CORNER };
            let (groups, vertex) = (&[frame, &parts], Some(corner));
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let whole = ["body_vertex", "body_fragment"];
        let groups = [frame, &parts];
        // Our own arms have a shader of their own; the other two share theirs.
        let (arms, [body, wreck]) = both(
            || ArmKit::own(gpu, &code, groups, samples),
            || [setting.solid(), Ground::Match.kind(setting.solid())].map(|kind| pipe("body", whole, kind, samples)),
        );
        FigureKit {
            body,
            wreck,
            body_shadow: pipe("body shadow", ["body_shadow", ""], Kind::Shadow, 1),
            line: pipe("line", ["line_vertex", "line_fragment"], LINE, samples),
            arms: ArmKit::new(gpu, &code, groups, samples, (setting, arms)),
            layout: parts,
            classic: classic(gpu, pack),
            others: Shelf::new(OTHERS.len()),
            wear: WearKit::new(gpu, frame, samples, setting),
        }
    }

    pub fn batch(&self, gpu: &Gpu, most: usize) -> FigureBatch {
        let people = list::<Person>(gpu, "people", most);
        let bones = list::<Pose>(gpu, "bones", most);
        FigureBatch {
            group: group(gpu, "figures", &self.layout, &[people.as_entire_binding(), bones.as_entire_binding()]),
            people,
            bones,
            most,
            now: Vec::with_capacity(most),
            told: Vec::with_capacity(most),
            poses: Vec::with_capacity(most),
            told_poses: Vec::with_capacity(most),
            hands: ArmBatch::new(gpu, &self.arms, most),
            worn: self.wear.batch(gpu, most),
        }
    }

    fn body(&self, which: u8) -> &Body {
        usize::from(which).checked_sub(1).and_then(|o| self.others.get(o)).unwrap_or(&self.classic)
    }

    /// Takes in what was fetched. True when nothing more is on its way.
    pub fn sort(&mut self) -> bool {
        self.others.sort() & self.arms.sort() & self.wear.sort()
    }

    pub fn settled(&self) -> bool {
        self.others.settled() && self.arms.settled() && self.wear.settled()
    }

    /// Asks for what somebody is to be drawn with.
    pub fn want(&mut self, gpu: &Gpu, porter: &Porter, dress: &Dress, close: bool) {
        self.shape(gpu, porter, dress.body);
        if close {
            self.arms.ready(gpu, porter, dress.body);
        }
        self.wear.want(gpu, porter, dress, close);
    }

    /// Asks for cups, signs and whatever else may be in somebody's hands.
    pub fn want_held(&mut self, gpu: &Gpu, porter: &Porter) {
        self.wear.prop(gpu, porter);
    }

    /// Every body there is, which are few: who comes in the middle of a match has theirs from the first picture.
    pub fn warm(&mut self, gpu: &Gpu, porter: &Porter) {
        (1..=OTHERS.len() as u8).for_each(|which| _ = self.shape(gpu, porter, which));
    }

    /// The body somebody has now: their own once it is here.
    fn shape(&mut self, gpu: &Gpu, porter: &Porter, which: u8) -> u8 {
        let Some(other) = usize::from(which).checked_sub(1).filter(|o| *o < OTHERS.len()) else { return 0 };
        if self.others.get(other).is_some() {
            return which;
        }
        if let Some(read) = looks::reader() {
            let gpu = gpu.clone();
            let name = format!("looks/body.{}.pack", OTHERS[other]);
            self.others.want(other, porter, move || Ok(body(&gpu, &corners(&name, read)?, true)));
        }
        0
    }
}

impl FigureBatch {
    pub fn clear(&mut self) {
        self.now.clear();
        self.poses.clear();
        self.hands.clear();
        self.worn.clear();
    }

    /// `seen`: otherwise there is only what they wear.
    pub fn add(&mut self, gpu: &Gpu, kit: &mut FigureKit, porter: &Porter, f: &Figure, seen: bool) {
        if self.now.len() == self.most {
            return;
        }
        let dress = f.dress();
        if seen {
            let person = Person::new(dress, f.safe, f.far, [0.0; 4], f.hat_at.is_none());
            self.now.push((kit.shape(gpu, porter, dress.body), !f.outlined, person, self.poses.len()));
            let mut pose = f.bones;
            if let Some(hands) = f.hands.as_ref().filter(|_| kit.arms.ready(gpu, porter, dress.body)) {
                self.hands.add(dress.body, person, hands);
                // Nothing is left of the plain ones.
                for hand in bone::HAND {
                    pose[hand * 12..][..12].fill(0.0);
                }
            }
            self.poses.push(pose);
        }
        self.worn.dress(gpu, &mut kit.wear, porter, f);
    }

    /// Something nobody wears, in the same light.
    pub fn add_thing(&mut self, gpu: &Gpu, kit: &mut FigureKit, porter: &Porter, what: &Thing, at: &Mat4) {
        self.worn.thing(gpu, &mut kit.wear, porter, what, at);
    }

    pub fn add_wreck(&mut self, gpu: &Gpu, kit: &mut FigureKit, porter: &Porter, w: &Wreck) {
        if self.now.len() == self.most {
            return;
        }
        let person = Person::new(&w.dress, false, [0.0; 3], with(w.glow, w.burnt), false);
        self.now.push((kit.shape(gpu, porter, w.dress.body), true, person, self.poses.len()));
        self.poses.push(w.bones);
        self.worn.hat(gpu, &mut kit.wear, porter, w);
    }

    /// After the last one is in.
    pub fn write(&mut self, gpu: &Gpu) {
        self.now.sort_unstable_by_key(|n| (n.0, n.1));
        self.told.clear();
        self.told.extend(self.now.iter().map(|n| n.2));
        self.told_poses.clear();
        self.told_poses.extend(self.now.iter().map(|n| self.poses[n.3]));
        write(gpu, &self.people, &self.told);
        write(gpu, &self.bones, self.told_poses.as_flattened());
        self.hands.write(gpu);
        self.worn.write(gpu);
    }

    /// The lines around enemies, before anybody is drawn.
    pub fn draw_lines(&self, kit: &FigureKit, pass: &mut wgpu::RenderPass) {
        let mut at = 0;
        for run in self.now.chunk_by(|a, b| a.0 == b.0) {
            let (from, lined) = (at, run.iter().take_while(|n| !n.1).count() as u32);
            at += run.len() as u32;
            if let Some(hull) = kit.body(run[0].0).hull.as_ref().filter(|_| lined > 0) {
                pass.set_bind_group(1, &self.group, &[]);
                pass.set_pipeline(&kit.line);
                hull.draw(pass, from..from + lined);
            }
        }
        self.worn.draw_lines(&kit.wear, pass);
    }

    pub fn draw(&self, kit: &FigureKit, pass: &mut wgpu::RenderPass, shadow: bool) {
        self.bodies(kit, pass, if shadow { &kit.body_shadow } else { &kit.body });
        self.hands.draw(&kit.arms, pass, false, shadow);
        self.worn.draw(&kit.wear, pass, shadow);
    }

    /// Those who were shot, after everybody who lives: no opponent is ever hidden by them.
    pub fn draw_dead(&self, kit: &FigureKit, pass: &mut wgpu::RenderPass) {
        self.bodies(kit, pass, &kit.wreck);
        self.worn.draw_dead(&kit.wear, pass);
    }

    fn bodies(&self, kit: &FigureKit, pass: &mut wgpu::RenderPass, pipe: &wgpu::RenderPipeline) {
        let mut at = 0;
        if !self.now.is_empty() {
            pass.set_bind_group(1, &self.group, &[]);
            pass.set_pipeline(pipe);
        }
        for run in self.now.chunk_by(|a, b| a.0 == b.0) {
            let who = at..at + run.len() as u32;
            at = who.end;
            kit.body(run[0].0).draw(pass, who);
        }
    }
}
