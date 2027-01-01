//! Hands with fingers, drawn: our own arms on the gun, and the hands of robots that are shown large.
//! They are made of what the robots are made of.

use aim_gpu::Gpu;

use crate::figures::{Body, CORNER, Person, from_file};
use crate::looks;
use crate::make::{Kind, Pipe, Setting, Ways, group, list, write};
use crate::math::from_rows;
use crate::robot::{ARM, Arms, BODIES};
use crate::stock::{Porter, Shelf};

const NAMES: [&str; BODIES] = ["classic", "chunk", "dart", "crumb"];

pub(crate) struct ArmKit {
    layout: wgpu::BindGroupLayout,
    /// Half a metre from our eye, where much of what makes a robot stand out would blind us.
    own: Ways,
    others: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    shapes: Shelf<Body>,
}

const BONES: (&str, f64) = ("BONES", (2 * ARM) as f64);
const WHOLE: [&str; 2] = ["body_vertex", "body_fragment"];

impl ArmKit {
    /// What our own are drawn with. `code` and the second group are those of the robots.
    pub fn own(gpu: &Gpu, code: &wgpu::ShaderModule, groups: [&wgpu::BindGroupLayout; 2], samples: u32) -> Ways {
        let (groups, constants) = (&groups, &[BONES, ("OWN", 1.0)]);
        let (vertex, kind) = (Some(CORNER), Kind::Solid);
        Pipe { gpu, label: "arms", groups, shader: code, entries: WHOLE, vertex, kind, samples, constants }.both()
    }

    /// With those in `own`.
    pub fn new(
        gpu: &Gpu,
        code: &wgpu::ShaderModule,
        groups: [&wgpu::BindGroupLayout; 2],
        samples: u32,
        (setting, own): (Setting, Ways),
    ) -> ArmKit {
        let pipe = |label, entries, kind, samples| {
            let (groups, vertex, constants) = (&groups, Some(CORNER), &[BONES, ("OWN", 0.0)]);
            Pipe { gpu, label, groups, shader: code, entries, vertex, kind, samples, constants }.build()
        };
        ArmKit {
            layout: groups[1].clone(),
            own,
            others: pipe("hands", WHOLE, setting.solid(), samples),
            shadow: pipe("hands shadow", ["body_shadow", ""], Kind::Shadow, 1),
            shapes: Shelf::new(BODIES),
        }
    }

    /// True when nothing more is on its way.
    pub fn sort(&mut self) -> bool {
        self.shapes.sort()
    }

    pub fn settled(&self) -> bool {
        self.shapes.settled()
    }

    /// Whether the arms of this robot are here; they are asked for if not.
    pub fn ready(&mut self, gpu: &Gpu, porter: &Porter, body: u8) -> bool {
        let which = usize::from(body).min(BODIES - 1);
        if self.shapes.get(which).is_some() {
            return true;
        }
        if let Some(read) = looks::reader() {
            let gpu = gpu.clone();
            let name = format!("looks/hands.{}.pack", NAMES[which]);
            self.shapes.want(which, porter, move || from_file(&gpu, &name, read));
        }
        false
    }
}

/// The arms in one picture.
pub(crate) struct ArmBatch {
    people: wgpu::Buffer,
    bones: wgpu::Buffer,
    group: wgpu::BindGroup,
    most: usize,
    bodies: Vec<u8>,
    told: Vec<Person>,
    poses: Vec<Arms>,
}

impl ArmBatch {
    pub fn new(gpu: &Gpu, kit: &ArmKit, most: usize) -> ArmBatch {
        let people = list::<Person>(gpu, "arms", most);
        let bones = list::<Arms>(gpu, "arm bones", most);
        ArmBatch {
            group: group(gpu, "arms", &kit.layout, &[people.as_entire_binding(), bones.as_entire_binding()]),
            people,
            bones,
            most,
            bodies: Vec::with_capacity(most),
            told: Vec::with_capacity(most),
            poses: Vec::with_capacity(most),
        }
    }

    pub fn clear(&mut self) {
        self.bodies.clear();
        self.told.clear();
        self.poses.clear();
    }

    pub fn add(&mut self, body: u8, who: Person, arms: &Arms) {
        if self.bodies.len() < self.most {
            self.bodies.push(body);
            self.told.push(who);
            self.poses.push(*arms);
        }
    }

    pub fn write(&self, gpu: &Gpu) {
        write(gpu, &self.people, &self.told);
        write(gpu, &self.bones, self.poses.as_flattened());
    }

    /// `own`: they are ours.
    pub fn draw(&self, kit: &ArmKit, pass: &mut wgpu::RenderPass, own: bool, shadow: bool) {
        let Some(first) = self.poses.first() else { return };
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_pipeline(match (own, shadow) {
            (true, _) => kit.own.of(&from_rows(&first[..12])),
            (false, false) => &kit.others,
            (false, true) => &kit.shadow,
        });
        for (i, body) in self.bodies.iter().enumerate() {
            if let Some(shape) = kit.shapes.get(usize::from(*body).min(BODIES - 1)) {
                shape.draw(pass, i as u32..i as u32 + 1);
            }
        }
    }
}
