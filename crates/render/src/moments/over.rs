//! What whoever got us leaves on our screen, for a second of the killcam, and the blink before we are
//! back. Every layer of it is a picture that the exporter has photographed in the web game, with the
//! places it has been at (`tools/export/partings.ts`). The pictures of a kind are fetched when somebody
//! who wears it is here; until then there is the red edge.

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::{Pack, Part};
use serde::Deserialize;

use super::Over;
use crate::looks::{self, Reader};
use crate::make::{Slot, group, layout, list, shader, write};
use crate::stock::{Porter, Shelf};

/// By the numbers of `PARTING_KINDS` in the web's `game/parting.ts`; the last is the red edge as it is
/// with calm effects.
const KINDS: [&str; 11] =
    ["red", "shattered", "splat", "frostbite", "signal", "denied", "bite", "ducks", "swallowed", "curtains", "calm"];
const RED: usize = 0;
pub(super) const SWALLOWED: usize = 8;
const CALM: usize = 10;
/// Layers at once, and the blink.
const MOST: usize = 17;
/// Numbers for one moment of a layer: a corner and two edges, each in widths and heights of the window
/// across and down, and how much of it there is.
const MOVE: usize = 13;
/// Bytes that are given to the graphics card at once. What comes in the middle of a match comes in
/// small bites.
const BITE: usize = 1 << 19;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mix {
    Over,
    Paint,
    Hard,
}

#[derive(Debug, Deserialize)]
struct LayerHead {
    name: String,
    size: [u32; 2],
    pixels: Part,
    steps: bool,
    mix: Mix,
    moves: Part,
}

#[derive(Debug, Deserialize)]
struct Head {
    seconds: f32,
    layers: Vec<LayerHead>,
}

struct Layer {
    art: wgpu::BindGroup,
    mix: Mix,
    /// It jumps from one place to the next.
    steps: bool,
    /// Only where the picture itself is not bent.
    flat: bool,
    moves: Vec<[f32; MOVE]>,
}

struct Kind {
    seconds: f32,
    layers: Vec<Layer>,
}

/// `Layer` in over.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Told {
    at: [f32; 4],
    down: [f32; 4],
    color: [f32; 4],
}

pub(super) struct OverKit {
    art: wgpu::BindGroupLayout,
    layers: wgpu::RenderPipeline,
    blink: wgpu::RenderPipeline,
    smooth: wgpu::Sampler,
    exact: wgpu::Sampler,
    list: wgpu::Buffer,
    group: wgpu::BindGroup,
    nothing: wgpu::BindGroup,
    kinds: Shelf<Kind>,
    /// Now: which kind, which of its layers, and the darkness after them.
    now: Option<usize>,
    drawn: Vec<usize>,
    dark: bool,
    told: Vec<Told>,
}

fn sampler(gpu: &Gpu, filter: wgpu::FilterMode) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("parting shots"),
        mag_filter: filter,
        min_filter: filter,
        ..Default::default()
    })
}

/// An empty picture, as large.
fn canvas(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("parting shot"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Every byte was told as how much it differs from the one a pixel before.
fn whole(mut bytes: Vec<u8>) -> Vec<u8> {
    for i in 4..bytes.len() {
        bytes[i] = bytes[i].wrapping_add(bytes[i - 4]);
    }
    bytes
}

fn fetch(
    gpu: &Gpu,
    read: Reader,
    name: &str,
    (bound, smooth, exact): (&wgpu::BindGroupLayout, &wgpu::Sampler, &wgpu::Sampler),
) -> Result<Kind, String> {
    let pack = looks::pack::<Head>(read, &format!("moments/parting.{name}.pack"))?;
    Ok(Kind { seconds: pack.head.seconds, layers: layers(gpu, &pack, (bound, smooth, exact)) })
}

fn layers(
    gpu: &Gpu,
    pack: &Pack<Head>,
    (bound, smooth, exact): (&wgpu::BindGroupLayout, &wgpu::Sampler, &wgpu::Sampler),
) -> Vec<Layer> {
    let mut made: Vec<(*const u8, wgpu::TextureView)> = Vec::new();
    let mut all = Vec::with_capacity(pack.head.layers.len());
    for l in &pack.head.layers {
        // Several may show the same picture.
        let packed = pack.bytes(l.pixels);
        let known = made.iter().find(|m| m.0 == packed.as_ptr()).map(|m| m.1.clone());
        let view = known.unwrap_or_else(|| {
            let (texture, pixels) = (canvas(gpu, l.size), whole(packed.to_vec()));
            let (row, [width, height]) = (l.size[0] * 4, l.size);
            let rows = (BITE / row as usize).max(1);
            for (i, bite) in pixels.chunks(rows * row as usize).enumerate() {
                let mut to = texture.as_image_copy();
                to.origin.y = (i * rows) as u32;
                let lies = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
                let high = (bite.len() as u32 / row).min(height);
                gpu.queue.write_texture(
                    to,
                    bite,
                    lies,
                    wgpu::Extent3d { width, height: high, depth_or_array_layers: 1 },
                );
                gpu.queue.submit([]);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let view = texture.create_view(&Default::default());
            made.push((packed.as_ptr(), view.clone()));
            view
        });
        let sampler = if l.mix == Mix::Hard { exact } else { smooth };
        let parts = [wgpu::BindingResource::TextureView(&view), wgpu::BindingResource::Sampler(sampler)];
        all.push(Layer {
            art: group(gpu, "parting shot", bound, &parts),
            mix: l.mix,
            steps: l.steps,
            flat: l.name == "ks-swirl",
            moves: pack.floats(l.moves).as_chunks::<MOVE>().0.to_vec(),
        });
    }
    all
}

impl OverKit {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> OverKit {
        let art = layout(gpu, "parting shot", &[Slot::Texture, Slot::Sampler]);
        let told = layout(gpu, "parting shots", &[Slot::Storage]);
        let code = shader(gpu, "parting shots", &[include_str!("shaders/over.wgsl")]);
        let pipe = |entry| {
            let lies = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("parting shots"),
                bind_group_layouts: &[Some(&told), Some(&art)],
                immediate_size: 0,
            });
            gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&lies),
                vertex: wgpu::VertexState {
                    module: &code,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleStrip,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &code,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let list = list::<Told>(gpu, "parting shots", MOST);
        let (smooth, exact) = (sampler(gpu, wgpu::FilterMode::Linear), sampler(gpu, wgpu::FilterMode::Nearest));
        let empty = canvas(gpu, [1, 1]).create_view(&Default::default());
        let parts = [wgpu::BindingResource::TextureView(&empty), wgpu::BindingResource::Sampler(&smooth)];
        OverKit {
            group: group(gpu, "parting shots", &told, &[list.as_entire_binding()]),
            nothing: group(gpu, "no parting shot", &art, &parts),
            layers: pipe("fragment"),
            blink: pipe("blink"),
            smooth,
            exact,
            art,
            list,
            kinds: Shelf::new(KINDS.len()),
            now: None,
            drawn: Vec::with_capacity(MOST),
            dark: false,
            told: Vec::with_capacity(MOST),
        }
    }

    /// Who is here may leave these on our screen.
    pub fn want(&mut self, gpu: &Gpu, porter: &Porter, ready: u16) {
        let Some(read) = looks::reader() else { return };
        for (which, name) in KINDS.into_iter().enumerate() {
            let wanted = ready >> which & 1 == 1 || which == RED || which == CALM;
            if wanted && self.kinds.get(which).is_none() {
                let (gpu, art) = (gpu.clone(), self.art.clone());
                let (smooth, exact) = (self.smooth.clone(), self.exact.clone());
                self.kinds.want(which, porter, move || fetch(&gpu, read, name, (&art, &smooth, &exact)));
            }
        }
    }

    pub fn sort(&mut self) -> bool {
        self.kinds.sort()
    }

    pub fn set(&mut self, gpu: &Gpu, over: &Over) {
        (self.now, self.dark) = (None, false);
        self.drawn.clear();
        self.told.clear();
        if let Some((kind, sec)) = over.parting {
            let kind = if over.calm { CALM } else { usize::from(kind).min(CALM) };
            let which = if self.kinds.get(kind).is_some() { kind } else { RED };
            if let Some(k) = self.kinds.get(which).filter(|k| (0.0..k.seconds).contains(&sec)) {
                self.now = Some(which);
                for (i, l) in k.layers.iter().enumerate() {
                    if l.flat && !over.low || self.drawn.len() + 1 >= MOST {
                        continue;
                    }
                    let Some(m) = l.at(sec / k.seconds) else { continue };
                    if m[12] < 0.004 {
                        continue;
                    }
                    self.drawn.push(i);
                    self.told.push(l.told(&m, over));
                }
            }
        }
        if over.light < 0.995 {
            self.dark = true;
            let dark = 1.0 - over.light.max(0.0);
            self.told.push(Told { at: [0.0, 0.0, 1.0, 0.0], down: [0.0, 1.0, dark, 0.0], color: [0.0; 4] });
        }
        if !self.told.is_empty() {
            write(gpu, &self.list, &self.told);
        }
    }

    /// Over the picture as it goes to the screen.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, to: &wgpu::TextureView) {
        if self.told.is_empty() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("parting shot"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_bind_group(0, &self.group, &[]);
        if let Some(kind) = self.now.and_then(|k| self.kinds.get(k)) {
            pass.set_pipeline(&self.layers);
            for (n, i) in self.drawn.iter().enumerate() {
                pass.set_bind_group(1, &kind.layers[*i].art, &[]);
                pass.draw(0..4, n as u32..n as u32 + 1);
            }
        }
        if self.dark {
            pass.set_pipeline(&self.blink);
            pass.set_bind_group(1, &self.nothing, &[]);
            let last = self.told.len() as u32;
            pass.draw(0..4, last - 1..last);
        }
    }
}

impl Layer {
    /// Where it is, `k` of the way through.
    fn at(&self, k: f32) -> Option<[f32; MOVE]> {
        let last = self.moves.len().checked_sub(1)?;
        let at = k * last as f32;
        let (i, rest) = ((at as usize).min(last), at.fract());
        let (a, b) = (&self.moves[i], &self.moves[(i + 1).min(last)]);
        Some(if self.steps { *a } else { std::array::from_fn(|n| a[n] + (b[n] - a[n]) * rest) })
    }

    /// In shares of the window.
    fn told(&self, m: &[f32; MOVE], over: &Over) -> Told {
        let aspect = over.aspect.max(0.1);
        // Each number is so many widths and so many heights.
        let across = |i: usize| m[i] + m[i + 1] / aspect;
        let down = |i: usize| m[i] * aspect + m[i + 1];
        let how = match self.mix {
            Mix::Over => 0.0,
            Mix::Paint => 1.0,
            Mix::Hard if over.low => 0.0,
            Mix::Hard => 2.0,
        };
        let [r, g, b] = over.color;
        Told {
            at: [across(0), down(2), across(4), down(6)],
            down: [across(8), down(10), m[12], how],
            color: [r, g, b, 1.0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_there_and_is_over_within_a_second() {
        for name in KINDS {
            let file = format!("{}/../../assets/moments/parting.{name}.pack", env!("CARGO_MANIFEST_DIR"));
            let pack = Pack::<Head>::read(&std::fs::read(file).unwrap()).unwrap();
            assert!(!pack.head.layers.is_empty() && pack.head.layers.len() < MOST && pack.head.seconds < 1.0, "{name}");
            for l in &pack.head.layers {
                let moves = pack.floats(l.moves).as_chunks::<MOVE>().0;
                assert!(moves.iter().flatten().all(|v| v.is_finite()), "{name} {}", l.name);
                // Gone, or off the window; crumbs still fall when all of it is taken away.
                let last = moves[moves.len() - 1];
                let across = |i: usize| last[i] + last[i + 1] / 1.6;
                let down = |i: usize| last[i] * 1.6 + last[i + 1];
                let span = |at: f32, a: f32, b: f32| [at + a.min(0.0) + b.min(0.0), at + a.max(0.0) + b.max(0.0)];
                let wide = span(across(0), across(4), across(8));
                let high = span(down(2), down(6), down(10));
                let out = [wide, high].iter().any(|[from, to]| *to < 0.1 || *from > 0.9);
                let off = out || l.name.ends_with("bits");
                assert!(last[12] < 0.02 || off, "{name} {} stays: {last:?}", l.name);
                assert_eq!(pack.bytes(l.pixels).len(), (l.size[0] * l.size[1] * 4) as usize);
            }
        }
    }
}
