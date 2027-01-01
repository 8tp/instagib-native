//! Small pictures that a page shows like any other: one thing or somebody alone, or the best three on
//! their blocks, in the light of the web game's studio (`screens/stage/studio.ts`). Each is drawn off the
//! screen, with nothing behind it, and read back without anybody waiting for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;

use crate::cloud::draw::Eye;
use crate::figure::Figure;
use crate::frame::{Camera, on_page, with};
use crate::lit::{Crew, Lit, Throw};
use crate::looks;
use crate::make::{Kind, Picture, Pipe, Slot, group, layout, list, picture, shader, write};
use crate::math::V3;
use crate::moments::Block;
use crate::scene::{COMMON, Renderer};
use crate::sheet::{Sheet, over};
use crate::showcase::{Exhibit, Stands, Subject};
use crate::stock::Shelf;

/// No sRGB: what is drawn is encoded already.
const BYTES: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// On the podium.
const MOST_PEOPLE: usize = 3;

pub struct Still<'a> {
    /// In pixels.
    pub size: (u32, u32),
    pub camera: Camera,
    pub what: Posed<'a>,
    /// Seconds, for what moves by itself.
    pub time: f32,
}

#[derive(Clone, Copy)]
pub enum Posed<'a> {
    One(Subject<'a>),
    /// No more than three of anything.
    Podium {
        people: &'a [Figure],
        blocks: &'a [Block],
        numbers: &'a [Number],
    },
}

/// On a block: 1, 2 or 3.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Number {
    at: [f32; 4],
    ink: [f32; 4],
}

impl Number {
    /// `at`: its middle; it faces the camera. `size`: how wide and high.
    pub fn new(which: usize, at: V3, size: f32, ink: V3) -> Number {
        Number { at: with(at, size), ink: with(ink, which as f32 - 1.0) }
    }
}

/// A picture on its way back from the graphics card.
pub struct Taken {
    buffer: wgpu::Buffer,
    pub size: (u32, u32),
    state: Arc<AtomicU8>,
}

const COMING: u8 = 0;
const HERE: u8 = 1;
const LOST: u8 = 2;

impl Taken {
    /// It is here, or will never be: after the card was asked how far it is ([`wgpu::Device::poll`]).
    pub fn ready(&self) -> bool {
        self.state.load(Ordering::Acquire) != COMING
    }

    /// Its texels, straight alpha and encoded, from the upper left corner. None: the card has lost it.
    /// It takes a while, so it is for another thread.
    pub fn texels(self) -> Option<Vec<u8>> {
        if self.state.load(Ordering::Acquire) != HERE {
            return None;
        }
        let row = self.size.0 as usize * 4;
        let seen = self.buffer.slice(..).get_mapped_range().ok()?;
        let mut texels = Vec::with_capacity(row * self.size.1 as usize);
        seen.chunks(pitch(self.size.0) as usize).for_each(|line| texels.extend_from_slice(&line[..row]));
        Some(texels)
    }
}

/// From one row to the next, as the card wants it.
fn pitch(wide: u32) -> u32 {
    (wide * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// What takes long to make, and is made on the thread that fetches.
struct Tools {
    layout: wgpu::BindGroupLayout,
    out: wgpu::RenderPipeline,
}

/// The same for the podium.
struct Blocks {
    parts: [wgpu::BindGroupLayout; 2],
    block: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    number: wgpu::RenderPipeline,
    shapes: wgpu::TextureView,
    /// Where its main lamp stands, and where that casts shadows.
    lamp: V3,
    throw: Throw,
}

struct Podium {
    lit: Lit,
    crew: Crew,
    blocks: wgpu::Buffer,
    numbers: wgpu::Buffer,
    groups: [wgpu::BindGroup; 2],
}

struct Paper {
    size: (u32, u32),
    sheet: Sheet,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

pub(crate) struct StillKit {
    tools: Shelf<Tools>,
    blocks: Shelf<Blocks>,
    stands: Stands,
    podium: Option<Box<Podium>>,
    /// As large as the last one was.
    paper: Option<Paper>,
}

impl Tools {
    fn new(gpu: &Gpu) -> Tools {
        let layout = layout(gpu, "still", &[Slot::Texture]);
        Tools { out: over(gpu, &layout, "still", BYTES, None), layout }
    }
}

impl Blocks {
    fn new(gpu: &Gpu, frame: &wgpu::BindGroupLayout, samples: u32) -> Result<Blocks, String> {
        #[derive(Deserialize)]
        struct Head {
            side: u32,
            alpha: ig_pack::Part,
            lamp: V3,
            throw: Throw,
        }
        let read = looks::reader().ok_or("looks: nobody said where the files are")?;
        let pack = looks::pack::<Head>(read, "looks/numbers.pack")?;
        let pixels: Vec<u8> = pack.bytes(pack.head.alpha).iter().flat_map(|a| [*a; 4]).collect();
        let size = [pack.head.side, pixels.len() as u32 / 4 / pack.head.side.max(1)];
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let shapes = picture(gpu, "numbers", Picture { size, format, mips: true, pixels: &pixels });

        let parts = [&[Slot::Storage][..], &[Slot::Storage, Slot::Texture]].map(|p| layout(gpu, "podium", p));
        let block = shader(gpu, "podium", &[COMMON, include_str!("moments/shaders/row.wgsl")]);
        let number = shader(gpu, "numbers", &[COMMON, include_str!("shaders/numbers.wgsl")]);
        let pipe = |shader, part: usize, entries, kind, samples| {
            let groups = &[frame, &parts[part]];
            Pipe { gpu, label: "podium", groups, shader, entries, vertex: None, kind, samples, constants: &[] }.build()
        };
        Ok(Blocks {
            block: pipe(&block, 0, ["block_vertex", "block_fragment"], Kind::Solid, samples),
            shadow: pipe(&block, 0, ["block_shadow", ""], Kind::Shadow, 1),
            number: pipe(&number, 1, ["vertex", "fragment"], Kind::Mark, samples),
            shapes,
            parts,
            lamp: pack.head.lamp,
            throw: pack.head.throw,
        })
    }
}

impl Podium {
    fn new(gpu: &Gpu, r: &Renderer, made: &Blocks) -> Podium {
        let blocks = list::<Block>(gpu, "podium", MOST_PEOPLE);
        let numbers = list::<Number>(gpu, "numbers", MOST_PEOPLE);
        let groups = [
            group(gpu, "podium", &made.parts[0], &[blocks.as_entire_binding()]),
            group(
                gpu,
                "numbers",
                &made.parts[1],
                &[numbers.as_entire_binding(), wgpu::BindingResource::TextureView(&made.shapes)],
            ),
        ];
        let lit = Lit::new(gpu, &r.frame, "podium", Some(made.throw));
        Podium { lit, crew: Crew::new(gpu, r, MOST_PEOPLE), blocks, numbers, groups }
    }
}

impl Paper {
    fn new(gpu: &Gpu, layout: &wgpu::BindGroupLayout, size: (u32, u32), samples: u32) -> Paper {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("still"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: BYTES,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        Paper { size, sheet: Sheet::new(gpu, layout, size, samples), texture, view }
    }

    /// Hands it in, and asks for it back.
    fn take(&self, gpu: &Gpu, mut encoder: wgpu::CommandEncoder) -> Taken {
        let (w, h) = self.size;
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("still"),
            size: u64::from(pitch(w)) * u64::from(h),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(pitch(w)), rows_per_image: None };
        let to = wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: rows };
        let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        encoder.copy_texture_to_buffer(self.texture.as_image_copy(), to, size);
        gpu.queue.submit([encoder.finish()]);
        let state = Arc::new(AtomicU8::new(COMING));
        let tell = state.clone();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |got| {
            tell.store(if got.is_ok() { HERE } else { LOST }, Ordering::Release);
        });
        Taken { buffer, size: self.size, state }
    }
}

impl Renderer {
    /// Draws one. None: something it takes is not here yet, and it is to be asked for again. Its commands
    /// are handed in at once, before those of the window are written: both use the same numbers.
    pub fn still(&mut self, gpu: &Gpu, still: &Still) -> Option<Taken> {
        let mut kit = self.stills.take().unwrap_or_else(|| {
            let stands = Stands::new(gpu, self, 1);
            Box::new(StillKit { tools: Shelf::new(1), blocks: Shelf::new(1), stands, podium: None, paper: None })
        });
        let taken = self.take_still(&mut kit, gpu, still);
        self.stills = Some(kit);
        taken
    }

    /// There will be no more of them for a while: gives back what is large.
    pub fn rest_stills(&mut self) {
        if let Some(kit) = &mut self.stills {
            (kit.podium, kit.paper) = (None, None);
        }
    }

    fn take_still(&mut self, kit: &mut StillKit, gpu: &Gpu, still: &Still) -> Option<Taken> {
        let samples = self.quality().samples;
        kit.tools.want(0, &self.porter, {
            let gpu = gpu.clone();
            move || Ok(Tools::new(&gpu))
        });
        kit.tools.sort();
        match &still.what {
            Posed::One(what) => {
                let (w, h) = still.size;
                let at = [0.0, 0.0, w as f32, h as f32];
                let shown = [Exhibit { at, within: at, camera: still.camera, what: *what }];
                let mut case = self.showcase.take();
                let mut hand = None;
                if let Some(case) = case.as_mut().filter(|_| matches!(what, Subject::Played(_))) {
                    self.want_hand(gpu, case);
                    case.hand.sort();
                    hand = case.hand.get_mut(0);
                }
                let here = self.place(
                    gpu,
                    &mut kit.stands,
                    hand.as_deref_mut().map(|h| &mut **h),
                    &shown,
                    (still.time, false),
                );
                let taken = kit.tools.get(0).filter(|_| here).map(|tools| {
                    let paper = fit(&mut kit.paper, gpu, tools, still.size, samples);
                    let mut encoder = gpu.device.create_command_encoder(&Default::default());
                    let mut pass = paper.sheet.begin(&mut encoder);
                    self.draw_placed(&mut pass, &kit.stands, (hand.as_deref().map(|h| &**h), None), &shown, still.size);
                    drop(pass);
                    finish(paper, gpu, tools, encoder)
                });
                self.showcase = case;
                taken
            }
            Posed::Podium { people, blocks, numbers } => {
                kit.blocks.want(0, &self.porter, {
                    let (gpu, frame) = (gpu.clone(), self.frame.layout.clone());
                    move || Blocks::new(&gpu, &frame, samples)
                });
                kit.blocks.sort();
                let made = kit.blocks.get(0)?;
                let podium = kit.podium.get_or_insert_with(|| Box::new(Podium::new(gpu, self, made)));
                let size = [still.size.0 as f32, still.size.1 as f32];
                let now = (still.time, false);
                let frame = on_page(&looks::all().studio, &still.camera, size, self.studio, now);
                podium.lit.tell(gpu, &frame, made.lamp);
                let count = [blocks.len().min(MOST_PEOPLE), numbers.len().min(MOST_PEOPLE)];
                write(gpu, &podium.blocks, &blocks[..count[0]]);
                write(gpu, &podium.numbers, &numbers[..count[1]]);
                let here = self.guns.sort() & self.figures.sort();
                let kits = (&mut self.figures, &mut self.guns, &self.porter);
                podium.crew.gather(gpu, kits, people.iter(), Some(&Eye::of(&frame)), now);
                let here = here && self.guns.settled() && self.figures.settled();
                let tools = kit.tools.get(0).filter(|_| here)?;

                let paper = fit(&mut kit.paper, gpu, tools, still.size, samples);
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                let kits = (&self.figures, &self.guns, &self.cloud_kit);
                let count = count.map(|n| n as u32);
                podium.lit.shade(&mut encoder, |pass| {
                    pass.set_bind_group(1, &podium.groups[0], &[]);
                    pass.set_pipeline(&made.shadow);
                    pass.draw(0..36, 0..count[0]);
                    podium.crew.shade(kits, pass);
                });
                let mut pass = paper.sheet.begin(&mut encoder);
                pass.set_bind_group(0, podium.lit.below(), &[]);
                for (pipe, group, corners, count) in
                    [(&made.block, &podium.groups[0], 36, count[0]), (&made.number, &podium.groups[1], 6, count[1])]
                {
                    pass.set_bind_group(1, group, &[]);
                    pass.set_pipeline(pipe);
                    pass.draw(0..corners, 0..count);
                }
                pass.set_bind_group(0, &podium.lit.group, &[]);
                podium.crew.draw(kits, &mut pass);
                drop(pass);
                Some(finish(paper, gpu, tools, encoder))
            }
        }
    }
}

fn fit<'a>(paper: &'a mut Option<Paper>, gpu: &Gpu, tools: &Tools, size: (u32, u32), samples: u32) -> &'a Paper {
    if paper.as_ref().is_some_and(|p| p.size != size) {
        *paper = None;
    }
    paper.get_or_insert_with(|| Paper::new(gpu, &tools.layout, size, samples))
}

/// What was drawn, as a picture of its own.
fn finish(paper: &Paper, gpu: &Gpu, tools: &Tools, mut encoder: wgpu::CommandEncoder) -> Taken {
    let (w, h) = paper.size;
    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
    paper.sheet.lay(&mut encoder, &paper.view, clear, &tools.out, [0, 0, w, h]);
    paper.take(gpu, encoder)
}
