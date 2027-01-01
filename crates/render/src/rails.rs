//! Shots. All of a beam is made on the graphics card from a few numbers, so it costs nothing here:
//! the web game's own shaders (`fx/rail-looks.ts`), which have every cut in them.

use std::f32::consts::TAU;

use aim_gpu::Gpu;

use crate::looks::{self, Rail};
use crate::math::{V3, cross, unit};
use crate::program::{Mesh, Numbers, Program};

#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub age: f32,
    pub look: Rail,
    pub ours: bool,
    /// Seconds, see [`Beam::lasts`].
    pub life: f32,
    /// 0 to 1, a different one for each.
    pub seed: f32,
}

impl Beam {
    pub fn lasts(ours: bool, calm: bool) -> f32 {
        match (ours, calm) {
            (true, false) => 1.05,
            (true, true) => 0.68,
            (false, _) => 0.85,
        }
    }
}

const MOST: usize = 16;
/// Steps along the heart of a rail, and the most of what is wound around it.
const CORE: u32 = 44;
const CURL: u32 = 3200;
const STEP: f32 = 0.055;
const WOUND_FROM: f32 = 0.3;

#[derive(Clone, Copy, Debug)]
enum Feed {
    From,
    To,
    Age,
    Life,
    Ours,
    Bold,
    Wide,
    Gain,
    Rows,
    Calm,
    Cut,
    Seed,
    Core,
    Glow,
    Right,
    Up,
    Step,
    Phase,
}

fn feed(name: &str) -> Option<Feed> {
    Some(match name {
        "uStart" => Feed::From,
        "uEnd" => Feed::To,
        "uAge" => Feed::Age,
        "uLife" => Feed::Life,
        "uOwn" => Feed::Ours,
        "uBold" => Feed::Bold,
        "uWide" => Feed::Wide,
        "uGain" => Feed::Gain,
        "uViewH" => Feed::Rows,
        "uCalm" => Feed::Calm,
        "uMode" => Feed::Cut,
        "uSeed" => Feed::Seed,
        "uCore" => Feed::Core,
        "uGlow" | "uColor" => Feed::Glow,
        "uU" => Feed::Right,
        "uV" => Feed::Up,
        "uStep" => Feed::Step,
        "uPhase" => Feed::Phase,
        _ => return None,
    })
}

pub struct RailKit {
    /// The heart, and what is wound around it.
    programs: [Program<Feed>; 2],
    meshes: [Mesh; 2],
}

/// The beams of one picture.
pub struct Rails {
    numbers: Numbers,
    now: Vec<Drawn>,
}

struct Drawn {
    heart: Option<u32>,
    curl: Option<u32>,
    /// How many corners the strip round it has.
    long: u32,
}

/// A strip: `i` along it, and -1 or 1 across.
fn strip(gpu: &Gpu, label: &str, steps: u32, along: impl Fn(u32) -> f32) -> Mesh {
    let corners: Vec<[f32; 3]> = (0..=steps).flat_map(|i| [-1.0, 1.0].map(|side| [along(i), side, 0.0])).collect();
    let indices: Vec<u32> = (0..steps).flat_map(|i| [0, 1, 2, 2, 1, 3].map(|k| i * 2 + k)).collect();
    Mesh::new(gpu, label, corners.as_flattened(), &indices)
}

impl RailKit {
    pub fn new(gpu: &Gpu, groups: [&wgpu::BindGroupLayout; 2], samples: u32) -> RailKit {
        let beams = &looks::all().beams;
        let program = |i: usize| Program::new(gpu, groups, samples, &beams[i], feed);
        RailKit {
            programs: [program(0), program(1)],
            meshes: [
                strip(gpu, "rail", CORE, |i| (i as f32 / CORE as f32).powf(2.2)),
                strip(gpu, "rail curls", CURL, |i| i as f32),
            ],
        }
    }

    pub fn batch(&self, gpu: &Gpu, layout: &wgpu::BindGroupLayout) -> Rails {
        Rails { numbers: Numbers::new(gpu, layout, MOST * 2), now: Vec::with_capacity(MOST) }
    }
}

impl Rails {
    /// `rows` of the picture. `bold`: how wide and how bright we want ours; 1 is as it comes.
    pub fn set(&mut self, gpu: &Gpu, kit: &RailKit, beams: &[Beam], rows: f32, (calm, bold): (bool, [f32; 2])) {
        self.now.clear();
        self.numbers.clear();
        // The newest, when there are too many.
        for b in beams.iter().rev().take(MOST) {
            let way: V3 = std::array::from_fn(|i| b.to[i] - b.from[i]);
            let far = way.iter().map(|v| v * v).sum::<f32>().sqrt();
            if far < 1e-3 {
                continue;
            }
            let axis = unit(way);
            let right = if axis[1].abs() < 0.99 { unit(cross(axis, [0.0, 1.0, 0.0])) } else { [1.0, 0.0, 0.0] };
            let up = unit(cross(axis, right));
            let span = (far - WOUND_FROM).max(0.0);
            let step = STEP.max(span / CURL as f32);
            let flag = |on: bool| f32::from(u8::from(on));
            let fill = |feed, to: &mut [f32]| {
                let mut one = |v: f32| to[0] = v;
                match feed {
                    Feed::Age => one(b.age),
                    Feed::Life => one(b.life),
                    Feed::Ours => one(flag(b.ours)),
                    Feed::Bold => one(flag(b.ours && !calm)),
                    Feed::Wide => one(bold[0]),
                    Feed::Gain => one(bold[1]),
                    Feed::Rows => one(rows),
                    Feed::Calm => one(flag(calm)),
                    Feed::Cut => one(f32::from(b.look.cut)),
                    Feed::Seed => one(b.seed * TAU),
                    Feed::Phase => one((b.seed * 977.0).fract() * TAU),
                    Feed::Step => one(step),
                    Feed::From => to[..3].copy_from_slice(&b.from),
                    Feed::To => to[..3].copy_from_slice(&b.to),
                    Feed::Core => to[..3].copy_from_slice(&b.look.core),
                    Feed::Glow => to[..3].copy_from_slice(&b.look.glow),
                    Feed::Right => to[..3].copy_from_slice(&right),
                    Feed::Up => to[..3].copy_from_slice(&up),
                }
            };
            let heart = self.numbers.add(&kit.programs[0], fill);
            let curl = self.numbers.add(&kit.programs[1], fill);
            self.now.push(Drawn { heart, curl, long: ((span / step).ceil() as u32).min(CURL) * 6 });
        }
        self.numbers.write(gpu);
    }

    pub fn draw(&self, kit: &RailKit, pass: &mut wgpu::RenderPass) {
        for d in &self.now {
            if let Some(at) = d.curl.filter(|_| d.long > 0) {
                self.numbers.with(pass, &kit.programs[1], at);
                kit.meshes[1].draw_some(pass, d.long, 0..1);
            }
        }
        for d in &self.now {
            if let Some(at) = d.heart {
                self.numbers.with(pass, &kit.programs[0], at);
                kit.meshes[0].draw(pass, 0..1);
            }
        }
    }
}
