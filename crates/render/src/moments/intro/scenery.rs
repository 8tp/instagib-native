//! What stands, flies and glows around the robot in an intro: on the card, and told anew for each picture.

use std::ops::Range;

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Pack, Rgb};

use super::flow::{Bit, Pieces, Quad, Smoke};
use super::script::{Head, Painted, Script, Shape, Thing, What};
use crate::frame::{Frame, with};
use crate::make::{
    Blend, DEPTH, Kind, LIGHT, Manner, Picture, Pipe, Slot, buffer, group, layout, list, picture, shader, target,
    uniform, write,
};
use crate::math::{STILL, V3, dot, minus, rows, set};
use crate::scene::COMMON;

pub const TEXT: &str = include_str!("../shaders/intro_set.wgsl");
/// How many of a light's sides the web's three shapes of it are.
const DOTS: [&str; 3] = ["soft", "disc", "star"];

const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 8 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
};

/// `Piece` in intro_set.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Piece {
    place: [[f32; 4]; 3],
    color: [f32; 4],
    made: [f32; 4],
    glow: [f32; 4],
    wet: [f32; 4],
    more: [[f32; 4]; 6],
}

/// Solid, seen from both sides, one that lets light through, one that only adds some.
struct Four([wgpu::RenderPipeline; 4]);

impl Four {
    fn of(&self, thing: &Thing) -> &wgpu::RenderPipeline {
        let m = &thing.made;
        &self.0[match (m.adds, m.clear, m.both) {
            (true, ..) => 3,
            (_, true, _) => 2,
            (.., true) => 1,
            _ => 0,
        }]
    }
}

/// What they are all drawn with.
pub struct Pipes {
    parts: wgpu::BindGroupLayout,
    mirror: wgpu::BindGroupLayout,
    painted: wgpu::BindGroupLayout,
    piece: Four,
    bit: Four,
    piece_shadow: wgpu::RenderPipeline,
    bit_shadow: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    shaft: wgpu::RenderPipeline,
    ring: wgpu::RenderPipeline,
    column: wgpu::RenderPipeline,
    dot: wgpu::RenderPipeline,
    smoke: wgpu::RenderPipeline,
    hills: wgpu::TextureView,
    repeats: wgpu::Sampler,
    fine: wgpu::Sampler,
    /// Where there is no picture, and where nothing is mirrored.
    blank: wgpu::BindGroup,
    pub dull: wgpu::BindGroup,
}

#[derive(Debug, serde::Deserialize)]
pub struct Hills {
    size: u32,
    pixels: ig_pack::Part,
}

impl Pipes {
    /// `text` makes the shaders of a match into those of an intro.
    pub fn new(
        gpu: &Gpu,
        frame: &wgpu::BindGroupLayout,
        samples: u32,
        text: fn(&str) -> String,
        hills: &Pack<Hills>,
    ) -> Pipes {
        use Slot::{Sampler, Storage, Texture};
        let parts = layout(gpu, "intro", &[Storage, Storage, Storage, Texture, Sampler]);
        let mirror = layout(gpu, "intro mirror", &[Texture]);
        let painted = layout(gpu, "intro picture", &[Texture, Sampler]);
        let code = shader(gpu, "intro", &[&text(COMMON), TEXT]);
        let pipe = |entries, corners: bool, kind, samples| {
            let groups = &[frame, &parts, &mirror, &painted];
            let vertex = corners.then_some(CORNER);
            Pipe { gpu, label: "intro", groups, shader: &code, entries, vertex, kind, samples, constants: &[] }.build()
        };
        let own = |blend, writes_depth| Kind::Own(Manner { blend, cull: None, writes_depth, ..Kind::Solid.manner() });
        let adds = own(Blend::Adds, false);
        let four = |vertex| {
            let front = |blend, writes_depth| Kind::Own(Manner { blend, writes_depth, ..Kind::Solid.manner() });
            let kinds =
                [Kind::Solid, own(Blend::Covers, true), front(Blend::OverAlpha, true), front(Blend::AddsAlpha, false)];
            Four(kinds.map(|kind| pipe([vertex, "piece_fragment"], true, kind, samples)))
        };
        let sky = Kind::Own(Manner {
            blend: Blend::Covers,
            cull: None,
            writes_depth: false,
            compare: wgpu::CompareFunction::Always,
            lies_on: false,
        });
        let sampler = |address, anisotropy_clamp| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("intro"),
                address_mode_u: address,
                address_mode_v: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp,
                ..Default::default()
            })
        };
        let fine = sampler(wgpu::AddressMode::ClampToEdge, 4);
        let dot = |pixels| {
            let format = wgpu::TextureFormat::Rgba8Unorm;
            picture(gpu, "intro", Picture { size: [1, 1], format, mips: false, pixels })
        };
        let (white, black) = (dot(&[255; 4]), dot(&[0, 0, 0, 255]));
        let size = [hills.head.size; 2];
        let (format, pixels) = (wgpu::TextureFormat::Rgba8Unorm, hills.bytes(hills.head.pixels));
        Pipes {
            piece: four("piece_vertex"),
            bit: four("bit_vertex"),
            piece_shadow: pipe(["piece_shadow", ""], true, Kind::Shadow, 1),
            bit_shadow: pipe(["bit_shadow", ""], true, Kind::Shadow, 1),
            sky: pipe(["sky_vertex", "sky_fragment"], false, sky, samples),
            shaft: pipe(["piece_vertex", "shaft_fragment"], true, adds, samples),
            ring: pipe(["piece_vertex", "ring_fragment"], true, adds, samples),
            column: pipe(["piece_vertex", "column_fragment"], true, Kind::Solid, samples),
            dot: pipe(["quad_vertex", "dot_fragment"], false, adds, samples),
            smoke: pipe(["quad_vertex", "smoke_fragment"], false, own(Blend::OverAlpha, false), samples),
            hills: picture(gpu, "hills", Picture { size, format, mips: true, pixels }),
            repeats: sampler(wgpu::AddressMode::Repeat, 1),
            blank: shown(gpu, &painted, &white, &fine),
            dull: group(gpu, "intro mirror", &mirror, &[wgpu::BindingResource::TextureView(&black)]),
            fine,
            parts,
            mirror,
            painted,
        }
    }

    /// For what the floor mirrors.
    pub fn mirrors(&self, gpu: &Gpu, what: &wgpu::TextureView) -> wgpu::BindGroup {
        group(gpu, "intro mirror", &self.mirror, &[wgpu::BindingResource::TextureView(what)])
    }
}

fn shown(gpu: &Gpu, layout: &wgpu::BindGroupLayout, what: &wgpu::TextureView, how: &wgpu::Sampler) -> wgpu::BindGroup {
    let parts = [wgpu::BindingResource::TextureView(what), wgpu::BindingResource::Sampler(how)];
    group(gpu, "intro picture", layout, &parts)
}

/// One the robot is taken with. It hangs somewhere from then on.
pub struct Photo {
    pub light: wgpu::TextureView,
    pub size: (u32, u32),
    group: wgpu::BindGroup,
    pub numbers: wgpu::Buffer,
    /// As [`super::script::Photo`] has them, and how many of them were taken.
    pub takes: Vec<[f32; 9]>,
    pub taken: usize,
}

/// One intro for one wearer, before it begins.
pub struct Scenery {
    pub script: Script,
    /// The colour of whoever wears it.
    own: Rgb,
    /// What their armour mirrors, smaller and softer: how large, and its points.
    pub room: Vec<(u32, Vec<u8>)>,
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// Where its indices are, and what is added to them.
    shapes: Vec<(Range<u32>, i32)>,
    pieces: wgpu::Buffer,
    bits: wgpu::Buffer,
    quads: wgpu::Buffer,
    group: wgpu::BindGroup,
    pictures: Vec<wgpu::BindGroup>,
    pub photos: Vec<Photo>,
    flying: Vec<Pieces>,
    smoke: Vec<Smoke>,
    /// How many were thrown, and how many puffs there were.
    thrown: [usize; 2],
    tints: Vec<Vec<Rgb>>,
    now: Vec<f32>,
    told: Vec<Piece>,
    told_bits: Vec<Bit>,
    told_quads: Vec<Quad>,
    /// Of each thing among the bits or the quads.
    spans: Vec<Range<u32>>,
    /// Far and near: what is solid, and what light comes through, from back to front.
    solid: [Vec<usize>; 2],
    clear: [Vec<usize>; 2],
}

/// What is on the stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    /// So far away that it is soft.
    Back = 0,
    Front = 1,
}

fn is_clear(t: &Thing) -> bool {
    t.made.clear || t.made.adds || matches!(t.kind, What::Smoke | What::Dots | What::Shaft | What::Ring)
}

/// The smallest step on the colour wheel for which there is a picture, and the one without a colour.
const HUES: usize = 6;
const GREY: f32 = 0.25;

/// The two colours of a picture that is painted for its wearer.
fn hued(hues: &[[Rgb; 2]; HUES + 1], [r, g, b]: Rgb) -> [Rgb; 2] {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let wide = most - least;
    let sum = most + least;
    let strong = if wide == 0.0 { 0.0 } else { wide / if sum <= 1.0 { sum } else { 2.0 - sum } };
    if strong < GREY {
        return hues[HUES];
    }
    let turn = if most == r {
        (g - b) / wide + if g < b { 6.0 } else { 0.0 }
    } else if most == g {
        (b - r) / wide + 2.0
    } else {
        (r - g) / wide + 4.0
    };
    let (i, k) = (turn as usize % HUES, turn.fract());
    std::array::from_fn(|c| crate::math::mixed(hues[i][c], hues[(i + 1) % HUES][c], k))
}

fn encoded(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn paint(gpu: &Gpu, pack: &Pack<Head>, p: &Painted, own: Rgb) -> wgpu::TextureView {
    let mut pixels = pack.bytes(p.pixels).to_vec();
    if let Some(hues) = &p.hues {
        let [ground, line] = hued(hues, own).map(|c| c.map(encoded));
        for px in pixels.as_chunks_mut::<4>().0 {
            let k = f32::from(px[0]) / 255.0;
            for c in 0..3 {
                px[c] = ((ground[c] + (line[c] - ground[c]) * k) * 255.0 + 0.5) as u8;
            }
        }
    }
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    picture(gpu, "intro", Picture { size: [p.w, p.h], format, mips: true, pixels: &pixels })
}

impl Scenery {
    pub fn new(gpu: &Gpu, pipes: &Pipes, pack: Pack<Head>, own: Rgb) -> Scenery {
        let h = &pack.head;
        let (mut corners, mut indices, mut shapes) = (Vec::<f32>::new(), Vec::<u32>::new(), Vec::new());
        for Shape { corners: c, indices: i } in &h.shapes {
            let (base, from) = ((corners.len() / 8) as i32, indices.len() as u32);
            corners.extend_from_slice(pack.floats(*c));
            indices.extend_from_slice(pack.words(*i));
            shapes.push((from..indices.len() as u32, base));
        }
        let pictures =
            h.pictures.iter().map(|p| shown(gpu, &pipes.painted, &paint(gpu, &pack, p, own), &pipes.fine)).collect();
        let photo = |p: &super::script::Photo| {
            let light = target(gpu, "photo", (p.w, p.h), LIGHT, 1);
            let group = shown(gpu, &pipes.painted, &light, &pipes.fine);
            let numbers = uniform(gpu, "photo", &Frame::zeroed());
            Photo { light, size: (p.w, p.h), group, numbers, takes: p.takes.clone(), taken: 0 }
        };
        let photos = h.photos.iter().map(photo).collect();
        let tints =
            h.things.iter().map(|t| t.tints.map_or_else(Vec::new, |p| pack.floats(p).as_chunks::<3>().0.to_vec()));
        let tints = tints.collect();

        let things = &h.things;
        let count = |kinds: &[What]| things.iter().filter(|t| kinds.contains(&t.kind)).map(|t| t.n).sum::<usize>();
        let most = [things.len(), count(&[What::Bits, What::Slabs]).max(1), count(&[What::Dots, What::Smoke]).max(1)];
        let mut flying: Vec<_> = things.iter().enumerate().filter_map(|(i, t)| Some((i, t, t.how?))).collect();
        flying.sort_by_key(|f| f.2.which);
        let flying = flying.iter().map(|(i, t, how)| Pieces::new(*how, *i, t.n)).collect();
        let mut smoke: Vec<_> = things.iter().enumerate().filter(|t| t.1.kind == What::Smoke).collect();
        smoke.sort_by_key(|s| s.1.made.which);
        let smoke = smoke.iter().map(|(i, t)| Smoke::new(*i, t.n)).collect();
        let of = |part: Part, clear: bool| -> Vec<usize> {
            let mut all: Vec<_> = (0..things.len())
                .filter(|i| things[*i].back == (part == Part::Back) && is_clear(&things[*i]) == clear)
                .collect();
            // The same pictures and pipelines next to each other.
            all.sort_by_key(|i| {
                (things[*i].order, things[*i].kind as u8, things[*i].made.both, things[*i].made.picture)
            });
            all
        };
        let [pieces, bits, quads] = [
            list::<Piece>(gpu, "intro pieces", most[0]),
            list::<Bit>(gpu, "intro bits", most[1]),
            list::<Quad>(gpu, "intro quads", most[2]),
        ];
        let parts = [
            pieces.as_entire_binding(),
            bits.as_entire_binding(),
            quads.as_entire_binding(),
            wgpu::BindingResource::TextureView(&pipes.hills),
            wgpu::BindingResource::Sampler(&pipes.repeats),
        ];
        Scenery {
            own,
            room: h.room.levels.iter().map(|l| (l.size, pack.bytes(l.data).to_vec())).collect(),
            corners: buffer(gpu, "intro corners", wgpu::BufferUsages::VERTEX, &corners),
            indices: buffer(gpu, "intro indices", wgpu::BufferUsages::INDEX, &indices),
            shapes,
            group: group(gpu, "intro", &pipes.parts, &parts),
            pieces,
            bits,
            quads,
            pictures,
            photos,
            flying,
            smoke,
            thrown: [0; 2],
            tints,
            told: Vec::with_capacity(most[0]),
            told_bits: Vec::with_capacity(most[1]),
            told_quads: Vec::with_capacity(most[2]),
            spans: vec![0..0; most[0]],
            solid: [of(Part::Back, false), of(Part::Front, false)],
            clear: [of(Part::Back, true), of(Part::Front, true)],
            now: Vec::new(),
            script: Script::new(pack),
        }
        .begun()
    }

    fn begun(mut self) -> Scenery {
        self.now = vec![0.0; self.script.channels()];
        self.script.at(0.0, self.own, &mut self.now);
        self
    }

    /// The channels now.
    pub fn now(&self) -> &[f32] {
        &self.now
    }

    /// It is over, and begins anew.
    pub fn rewind(&mut self) {
        self.thrown = [0; 2];
        for p in &mut self.flying {
            p.clear();
        }
        for s in &mut self.smoke {
            s.clear();
        }
        for p in &mut self.photos {
            p.taken = 0;
        }
        self.script.at(0.0, self.own, &mut self.now);
    }

    /// Everything as it is `dt` seconds later, at `t`. What flies goes on as fast as it did until now, and
    /// what is thrown at `t` flies from the next step on.
    pub fn step(&mut self, t: f32, dt: f32) {
        let dt = dt * self.now[self.script.head.r#where.rate];
        for p in &mut self.flying {
            p.step(dt);
        }
        for s in &mut self.smoke {
            s.step(dt);
        }
        self.script.at(t, self.own, &mut self.now);
        // (Seconds that were added up are a hair short of those that were written down.)
        let now = t + 1e-4;
        let rate = self.now[self.script.head.r#where.rate];
        let late = |from: f32| (t - from).max(0.0) * rate;
        let [thrown, puffs] = &mut self.thrown;
        while let Some(one) = self.script.thrown.get(*thrown).filter(|o| o.t <= now) {
            self.flying[one.which].throw(one, self.own, late(one.t));
            *thrown += 1;
        }
        while let Some(one) = self.script.puffs.get(*puffs).filter(|o| o.t <= now) {
            self.smoke[one.which].puff(one, late(one.t));
            *puffs += 1;
        }
    }

    /// How all of it is seen from `eye`, which looks along `way`.
    pub fn tell(&mut self, gpu: &Gpu, t: f32, eye: V3, way: V3) {
        let Scenery { script, now, told, told_bits, told_quads, spans, .. } = self;
        let things = &script.head.things;
        told.clear();
        told.extend(things.iter().map(|t| piece(t, now)));
        told_bits.clear();
        for p in &self.flying {
            let from = told_bits.len() as u32;
            p.show(eye, told_bits);
            spans[p.thing] = from..told_bits.len() as u32;
        }
        told_quads.clear();
        for s in &mut self.smoke {
            let from = told_quads.len() as u32;
            s.show(eye, told_quads);
            spans[s.thing] = from..told_quads.len() as u32;
            told[s.thing].more[4][0] = s.time;
        }
        for (i, thing) in things.iter().enumerate() {
            if let Some(lie) = &script.lies[i] {
                let from = told_bits.len() as u32;
                told_bits.extend(self.tints[i].iter().enumerate().map(|(n, tint)| {
                    let (at, turn) = lie.at(t, n);
                    Bit { rows: rows(&set(at, turn, 1.0)), color: with(*tint, i as f32) }
                }));
                spans[i] = from..told_bits.len() as u32;
            }
            if thing.kind == What::Dots {
                let from = told_quads.len() as u32;
                let shape = DOTS.iter().position(|d| *d == thing.shape).unwrap_or(0) as f32;
                let channels = &now[thing.extra as usize..][..thing.n * 10];
                told_quads.extend(channels.as_chunks::<10>().0.iter().map(|d| Quad {
                    at: [d[0], d[1], d[2], d[5]],
                    size: [d[3], d[4], shape, i as f32],
                    color: [d[6], d[7], d[8], d[9]],
                }));
                spans[i] = from..told_quads.len() as u32;
            }
        }
        write(gpu, &self.pieces, told);
        write(gpu, &self.bits, told_bits);
        write(gpu, &self.quads, told_quads);
        let deep = |i: usize| {
            let p = &told[i].place;
            dot(minus([p[0][3], p[1][3], p[2][3]], eye), way)
        };
        for list in &mut self.clear {
            list.sort_unstable_by(|a, b| things[*a].order.cmp(&things[*b].order).then(deep(*b).total_cmp(&deep(*a))));
        }
    }

    /// Before anything of it is drawn: the frame is bound already. `mirror` is what the floor shows.
    pub fn bind(&self, pass: &mut wgpu::RenderPass, pipes: &Pipes, mirror: &wgpu::BindGroup) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.set_bind_group(1, &self.group, &[]);
        pass.set_bind_group(2, mirror, &[]);
        pass.set_bind_group(3, &pipes.blank, &[]);
    }

    /// `clear`: what light comes through, else what is solid. `upside_down`: as the floor sees it.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, pipes: &Pipes, part: Part, clear: bool, upside_down: bool) {
        let list = if clear { &self.clear } else { &self.solid };
        for &i in &list[part as usize] {
            let thing = &self.script.head.things[i];
            if self.now[thing.seen] > 0.5 && !(upside_down && thing.hide) {
                self.one(pass, pipes, i, thing);
            }
        }
    }

    fn one(&self, pass: &mut wgpu::RenderPass, pipes: &Pipes, i: usize, thing: &Thing) {
        let (who, span) = (i as u32..i as u32 + 1, self.spans[i].clone());
        match thing.kind {
            What::Sky => {
                pass.set_pipeline(&pipes.sky);
                pass.draw(0..3, who);
            }
            What::Dots | What::Smoke => {
                pass.set_pipeline(if thing.kind == What::Dots { &pipes.dot } else { &pipes.smoke });
                pass.draw(0..6, span);
            }
            What::Shaft | What::Ring | What::Column => {
                pass.set_pipeline(match thing.kind {
                    What::Shaft => &pipes.shaft,
                    What::Ring => &pipes.ring,
                    _ => &pipes.column,
                });
                self.shape(pass, thing, who);
            }
            What::Mesh | What::Bits | What::Slabs => {
                let m = &thing.made;
                let picture = if m.photo >= 0 {
                    &self.photos[m.photo as usize].group
                } else if m.picture >= 0 {
                    &self.pictures[m.picture as usize]
                } else {
                    &pipes.blank
                };
                pass.set_bind_group(3, picture, &[]);
                let single = thing.kind == What::Mesh;
                pass.set_pipeline(if single { &pipes.piece } else { &pipes.bit }.of(thing));
                self.shape(pass, thing, if single { who } else { span });
            }
        }
    }

    fn shape(&self, pass: &mut wgpu::RenderPass, thing: &Thing, who: Range<u32>) {
        let (all, base) = &self.shapes[thing.geometry as usize];
        let from = all.start + thing.from;
        let to = if thing.count < 0 { all.end } else { from + thing.count as u32 };
        pass.draw_indexed(from..to, *base, who);
    }

    pub fn draw_shadow(&self, pass: &mut wgpu::RenderPass, pipes: &Pipes) {
        for (i, thing) in self.script.head.things.iter().enumerate() {
            if !thing.cast || thing.back || self.now[thing.seen] < 0.5 {
                continue;
            }
            if thing.kind == What::Mesh {
                pass.set_pipeline(&pipes.piece_shadow);
                self.shape(pass, thing, i as u32..i as u32 + 1);
            } else if matches!(thing.kind, What::Bits | What::Slabs) {
                pass.set_pipeline(&pipes.bit_shadow);
                self.shape(pass, thing, self.spans[i].clone());
            }
        }
    }
}

fn piece(t: &Thing, now: &[f32]) -> Piece {
    let m = &t.made;
    let three = |first: i32| if first < 0 { [1.0; 3] } else { [0, 1, 2].map(|i| now[first as usize + i]) };
    let row = |r: usize| std::array::from_fn(|c| now[t.at + r * 4 + c]);
    let yes = |b: bool| f32::from(u8::from(b));
    let extra = || now[t.extra.max(0) as usize];
    let [k, puddles, soft] = m.wet.unwrap_or_default();
    let mut more = [[0.0; 4]; 6];
    match t.kind {
        What::Sky => {
            more[0] = with(m.top, m.bend);
            more[1] = with(m.mid, m.size);
            more[2] = with(m.low_sky, 0.0);
            more[3] = with(m.sun, 0.0);
            more[4] = with(m.light, 0.0);
            more[5] = with(m.halo, 0.0);
        }
        What::Shaft => more[0] = [m.long, extra(), 0.0, 0.0],
        What::Ring => more[0][0] = extra(),
        What::Column => more[0] = with(three(t.extra), 0.0),
        What::Smoke => {
            more[0] = with(three(t.extra), m.thick);
            more[1] = with(three(t.extra + 3), m.soft);
            more[2] = with(m.la, m.tones);
            more[3] = with(m.lb, m.low);
        }
        _ => {
            let [from, to] = m.end.unwrap_or([1e4, 1e5]);
            more[0] = [from, to, 0.0, 0.0];
        }
    }
    Piece {
        place: if t.kind == What::Sky { rows(&set([0.0; 3], STILL, 1.0)) } else { [row(0), row(1), row(2)] },
        color: with(three(t.color), m.opacity),
        made: [m.rough, m.metal, yes(m.lit), yes(m.fog)],
        glow: with(m.glow, yes(t.receive)),
        wet: [k, puddles, soft, yes(m.photo >= 0 || m.picture >= 0)],
        more,
    }
}

/// A picture that is never kept: only its samples, while the card has them.
pub fn fleeting(gpu: &Gpu, size: (u32, u32), format: wgpu::TextureFormat, samples: u32) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("intro samples"),
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

/// What one pass is drawn on: with more than one sample a pixel, those go at its end.
pub struct Canvas {
    pub light: wgpu::TextureView,
    samples: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
}

impl Canvas {
    pub fn new(gpu: &Gpu, light: wgpu::TextureView, size: (u32, u32), samples: u32) -> Canvas {
        Canvas {
            light,
            samples: (samples > 1).then(|| fleeting(gpu, size, LIGHT, samples)),
            depth: fleeting(gpu, size, DEPTH, samples),
        }
    }

    pub fn begin<'a>(&self, encoder: &'a mut wgpu::CommandEncoder, clear: wgpu::Color) -> wgpu::RenderPass<'a> {
        let keep = if self.samples.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("intro"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: self.samples.as_ref().unwrap_or(&self.light),
                depth_slice: None,
                resolve_target: self.samples.as_ref().map(|_| &self.light),
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: keep },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        })
    }
}
