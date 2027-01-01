//! What a gun can have on it besides its finish: the counter of somebody's kills, a gold stud for
//! each mark where there are no coils to stain, and a string of lights.

use aim_gpu::Gpu;
use ig_pack::{Pack, Rgb};
use serde::Deserialize;

use crate::driver::GunNow;
use crate::guns::GunKit;
use crate::looks::GunLook;
use crate::make::{Kind, Pipe, Setting, Ways, group, list, write};
use crate::math::{Mat4, V3, mul, placed};
use crate::program::{Mesh, Plain};
use crate::scene::COMMON;

/// What the glass has room for.
const MOST_KILLS: u32 = 999_999;
/// A gun has no more than these.
const PER_GUN: usize = 4;
pub const TEXT: &str = include_str!("shaders/extras.wgsl");

/// Where the counter sits on a gun, as the web game has it.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Mount {
    position: V3,
    #[serde(default, rename = "rotationY")]
    turn: f32,
    scale: Option<f32>,
}

impl Mount {
    fn place(&self) -> Mat4 {
        placed(self.position, [0.0, self.turn, 0.0], self.scale.unwrap_or(1.0))
    }
}

#[derive(Debug, Deserialize)]
struct Gold {
    color: Rgb,
    rough: f32,
    metal: f32,
}

#[derive(Debug, Deserialize)]
struct Top {
    at: V3,
    roll: f32,
    scale: f32,
}

#[derive(Debug, Deserialize)]
struct Head {
    housing: Plain,
    housing_flat: Plain,
    glass: V3,
    mount: Mount,
    studs: Plain,
    stud: Gold,
    on_top: Top,
    lights: Plain,
}

/// What they are drawn with.
pub struct ExtraKit {
    head: Head,
    housing: Mesh,
    flat: Mesh,
    studs: Mesh,
    lights: Mesh,
    glass: Ways,
    gold: Ways,
    bulbs: Ways,
}

impl ExtraKit {
    /// `head`: the shaders every gun begins with.
    pub fn new(gpu: &Gpu, groups: &[&wgpu::BindGroupLayout], samples: u32, guns: &str, setting: Setting) -> ExtraKit {
        static FILE: &[u8] = include_bytes!("../../../assets/looks/extras.pack");
        // It is part of the program, and a test reads it.
        let pack = Pack::<Head>::read(FILE).expect("the exporter writes it");
        let code = setting.shader(gpu, "gun extras", &[COMMON, guns, TEXT]);
        let pipe = |label, entries, vertex| {
            Pipe { gpu, label, groups, shader: &code, entries, vertex, kind: Kind::Solid, samples, constants: &[] }
                .both()
        };
        let corner = |attributes, floats: u64| {
            Some(wgpu::VertexBufferLayout {
                array_stride: floats * 4,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })
        };
        let gold = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
        let bulbs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32];
        let mesh = |m| Mesh::plain(gpu, &pack, m);
        ExtraKit {
            housing: mesh(&pack.head.housing),
            flat: mesh(&pack.head.housing_flat),
            studs: mesh(&pack.head.studs),
            lights: mesh(&pack.head.lights),
            glass: pipe("counter", ["glass_vertex", "glass_fragment"], None),
            gold: pipe("studs", ["stud_vertex", "stud_fragment"], corner(&gold, 6)),
            bulbs: pipe("lights", ["bulb_vertex", "bulb_fragment"], corner(&bulbs, 10)),
            head: pack.head,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Housing,
    /// Without the hook that holds it on the standard gun.
    Flat,
    Glass,
    Studs(u8),
    Lights,
}

/// The number on the glass, which turns over when it grows.
#[derive(Clone, Copy, Debug, Default)]
struct Count {
    now: Option<u32>,
    before: Option<u32>,
    since: f32,
    /// Whose counter it is: another gun's does not turn to this one's number.
    finish: u16,
}

impl Count {
    fn show(&mut self, kills: Option<u32>, finish: u16, dt: f32) {
        let kills = kills.map(|k| k.min(MOST_KILLS));
        self.since += dt;
        if kills != self.now {
            self.before = self.now.filter(|was| finish == self.finish && kills.is_some_and(|k| k > *was));
            self.now = kills;
            self.since = 0.0;
        }
        self.finish = finish;
    }
}

/// Those on the guns of one picture.
pub struct Extras {
    numbers: wgpu::Buffer,
    group: wgpu::BindGroup,
    now: Vec<(Part, GunNow)>,
    told: Vec<GunNow>,
    most: usize,
    count: Count,
    last: f32,
}

impl Extras {
    /// For `guns` of them.
    pub fn new(gpu: &Gpu, kit: &GunKit, guns: usize) -> Extras {
        let most = guns * PER_GUN;
        let numbers = list::<GunNow>(gpu, "gun extras", most);
        let group = group(gpu, "gun extras", kit.layout(), &kit.told(&numbers));
        let (now, told) = (Vec::with_capacity(most), Vec::with_capacity(most));
        Extras { numbers, group, now, told, most, count: Count::default(), last: 0.0 }
    }

    pub fn clear(&mut self) {
        self.now.clear();
    }

    fn add(&mut self, part: Part, now: GunNow) {
        if self.now.len() < self.most {
            self.now.push((part, now));
        }
    }

    /// On a gun in the hands of somebody else: the rest is too small to be seen there.
    pub fn theirs(&mut self, gun: &GunNow, look: &GunLook) {
        if look.festive {
            self.add(Part::Lights, *gun);
        }
    }

    /// On one that is looked at from near. `still`: the digits don't turn over.
    pub fn near(&mut self, kit: &GunKit, shape: Option<usize>, gun: &GunNow, look: &GunLook, time: f32, still: bool) {
        self.theirs(gun, look);
        let head = &kit.extras.head;
        let own = shape.map(|s| kit.mount(s));
        let seat = mul(&gun.place, &own.flatten().unwrap_or(head.mount).place());
        // The streak's light doesn't run over them, and none of them is a coil.
        let mut on = GunNow { place: seat, sheen: [0.0; 4], moves: [0.0; 4], ..*gun };
        on.info[1] = 0.0;
        let dt = (time - self.last).clamp(0.0, 0.1);
        self.last = time;
        self.count.show(look.kills, look.finish, dt);
        if let Some(kills) = self.count.now {
            self.add(if own.flatten().is_some() { Part::Flat } else { Part::Housing }, on);
            let [out, high, long] = head.glass;
            let before = self.count.before.map_or(-1.0, |b| b as f32);
            let since = if self.count.before.is_some() { self.count.since } else { 99.0 };
            let state = [kills as f32, before, since, f32::from(u8::from(still))];
            self.add(Part::Glass, GunNow { moves: [out, high, long, 0.0], state, ..on });
        }
        if own.is_some() && look.marks > 0 {
            let place = match self.count.now {
                Some(_) => mul(&seat, &placed(head.on_top.at, [0.0, 0.0, head.on_top.roll], head.on_top.scale)),
                None => seat,
            };
            let Gold { color: [r, g, b], rough, metal } = head.stud;
            let (core, moves) = ([r, g, b, 0.0], [rough, metal, 0.0, 0.0]);
            self.add(Part::Studs(look.marks), GunNow { place, core, moves, ..on });
        }
    }

    /// After the last one is in.
    pub fn write(&mut self, gpu: &Gpu) {
        self.told.clear();
        self.told.extend(self.now.iter().map(|n| n.1));
        write(gpu, &self.numbers, &self.told);
    }

    pub fn draw(&self, kit: &GunKit, pass: &mut wgpu::RenderPass) {
        if self.now.is_empty() {
            return;
        }
        pass.set_bind_group(1, &self.group, &[]);
        let own = &kit.extras;
        for (i, (part, GunNow { place, .. })) in (0..).zip(&self.now) {
            let who = i..i + 1;
            match part {
                Part::Housing | Part::Flat => {
                    pass.set_pipeline(kit.metal().of(place));
                    if *part == Part::Flat { &own.flat } else { &own.housing }.draw(pass, who);
                }
                Part::Glass => {
                    pass.set_pipeline(own.glass.of(place));
                    pass.draw(0..6, who);
                }
                Part::Studs(n) => {
                    pass.set_pipeline(own.gold.of(place));
                    let all = u32::from(MOST_STUDS);
                    own.studs.draw_some(pass, own.studs.count / all * u32::from(*n).min(all), who);
                }
                Part::Lights => {
                    pass.set_pipeline(own.bulbs.of(place));
                    own.lights.draw(pass, who);
                }
            }
        }
    }
}

const MOST_STUDS: u8 = 4;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_kill_turns_the_digits() {
        let mut c = Count::default();
        c.show(Some(41), 3, 0.01);
        assert_eq!((c.now, c.before), (Some(41), None));
        c.show(Some(42), 3, 0.01);
        c.show(Some(42), 3, 0.01);
        assert_eq!((c.now, c.before), (Some(42), Some(41)));
        assert!((c.since - 0.01).abs() < 1e-6);
        c.show(Some(7), 3, 0.01);
        assert_eq!((c.now, c.before), (Some(7), None));
        c.show(Some(900), 4, 0.01);
        assert_eq!((c.now, c.before), (Some(900), None), "another gun");
        c.show(None, 4, 0.01);
        assert_eq!(c.now, None);
    }
}
