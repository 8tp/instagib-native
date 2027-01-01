//! What lies on the ground, and the big screen whose light falls on it. They share what the film shows
//! just now. Who stands in its light: [`super::shade`].

use aim_gpu::Gpu;
use bytemuck::{Pod, Zeroable};
use ig_pack::Pack;
use wgpu::BindingResource::{Sampler, TextureView};

use super::files::SceneryHead;
use super::pipe::Own;
use super::{Kit, TINTED};
use crate::frame::with;
use crate::make::{Blend, Kind, Manner, Picture, Pipe, Slot, buffer, group, layout, picture, shader, write};
use crate::scene::COMMON;

const FILM: &str = include_str!("shaders/film.wgsl");
/// As in the shader.
const ROWS: usize = 24;
/// A shadow lets this much of the film's light go missing.
const DARK: f32 = 0.88;

const MARK: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 6 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32],
};
const PUDDLE: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 7 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
};

/// `Film` in film.wgsl.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Numbers {
    rect: [f32; 4],
    plane: [f32; 4],
    top: [f32; 4],
    mid: [f32; 4],
    low: [f32; 4],
    neon: [f32; 4],
    beam: [f32; 4],
    rows: [[[f32; 4]; 2]; ROWS],
}

struct Part {
    pipe: wgpu::RenderPipeline,
    corners: Option<wgpu::Buffer>,
    count: u32,
}

impl Part {
    fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_pipeline(&self.pipe);
        if let Some(corners) = &self.corners {
            pass.set_vertex_buffer(0, corners.slice(..));
        }
        pass.draw(0..self.count, 0..1);
    }
}

pub struct Ground {
    numbers: wgpu::Buffer,
    told: Numbers,
    /// With the still on the screen, and with the film once a picture of it is there.
    still: wgpu::BindGroup,
    film: Option<(wgpu::Texture, wgpu::BindGroup)>,
    layout: wgpu::BindGroupLayout,
    marks_picture: wgpu::TextureView,
    fine: wgpu::Sampler,
    running: bool,
    screen: Part,
    marks: Part,
    light: Option<Part>,
    puddles: Part,
    beam: Part,
}

fn film_texture(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("film"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        // As in its file: the shader knows.
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn told(gpu: &Gpu, to: &wgpu::Texture, pixels: &[u8]) {
    let rows = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(to.width() * 4), rows_per_image: None };
    gpu.queue.write_texture(to.as_image_copy(), pixels, rows, to.size());
}

impl Ground {
    pub fn new(kit: &Kit, files: &Pack<SceneryHead>, shade: &wgpu::TextureView) -> Ground {
        use Slot::{Depth, Sampler as Smooth, Texture, Uniform};
        use wgpu::CompareFunction::GreaterEqual;
        let Kit { gpu, frame, samples, .. } = *kit;
        let head = &files.head;
        let layout = layout(gpu, "film", &[Uniform, Texture, Depth, Texture, Smooth]);
        let text = shader(gpu, "film", &[COMMON, FILM]);
        let groups = &[frame, &layout];
        let part = |label: &str, entries, vertex, kind, data: Option<&[f32]>, wide: usize| Part {
            pipe: Pipe { gpu, label, groups, shader: &text, entries, vertex, kind, samples, constants: &[] }.build(),
            corners: data.map(|d| buffer(gpu, label, wgpu::BufferUsages::VERTEX, d)),
            count: data.map_or(6, |d| (d.len() / wide) as u32),
        };
        let times = |label: &str, entries, vertex, data: &[f32], wide: usize| Part {
            pipe: Own { label, groups, shader: &text, entries, vertex, samples, lines: false }.build(gpu),
            corners: Some(buffer(gpu, label, wgpu::BufferUsages::VERTEX, data)),
            count: (data.len() / wide) as u32,
        };
        let wet = Manner { blend: Blend::Over, cull: None, writes_depth: false, compare: GreaterEqual, lies_on: false };
        let front = Manner { blend: Blend::Adds, cull: Some(wgpu::Face::Back), ..wet };
        let mut rows = [[[0.0; 4]; 2]; ROWS];
        rows.iter_mut().zip(&head.puddles.rows).for_each(|(to, row)| *to = *row);
        let count = if kit.rich { head.puddles.rows.len().min(ROWS) } else { 0 };
        let (screen, puddles) = (&head.screen, &head.puddles);
        let numbers = Numbers {
            rect: [screen.at[0], screen.at[1], screen.size[0] / 2.0, screen.size[1] / 2.0],
            plane: [screen.at[2], 0.0, 1.0, count as f32],
            top: with(puddles.top, 0.0),
            mid: with(puddles.mid, 0.0),
            low: with(puddles.low, 0.0),
            neon: with(puddles.neon, 0.0),
            beam: with(head.beam.color, head.beam.bright),
            rows,
        };
        let marks = &head.marks;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let pixels = files.bytes(marks.picture.pixels);
        let marks_picture = picture(gpu, "marks", Picture { size: marks.picture.size, format, mips: true, pixels });
        let fine = gpu.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("marks"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: if kit.rich { 8 } else { 2 },
            ..Default::default()
        });
        let buffer = crate::make::uniform(gpu, "film", &numbers);
        // Until the still is there the screen is dark.
        let blank = film_texture(gpu, [1, 1]);
        told(gpu, &blank, &[0, 0, 0, 255]);
        let (fine, marks_picture) = (fine, marks_picture);
        let still = bound(gpu, &layout, &buffer, &blank, shade, &marks_picture, &fine);
        Ground {
            screen: part("big screen", ["screen", "shown"], None, Kind::Solid, None, 1),
            marks: times("marks", ["mark", "worn"], MARK, files.floats(marks.vertices), 6),
            light: kit.rich.then(|| times("film light", ["thrown", "lights_up"], TINTED, files.floats(head.net), 6)),
            puddles: part(
                "puddles",
                ["puddle", "mirrors"],
                Some(PUDDLE),
                Kind::Own(wet),
                Some(files.floats(puddles.vertices)),
                7,
            ),
            beam: part(
                "beam",
                ["beam", "adds"],
                Some(TINTED),
                Kind::Own(front),
                Some(files.floats(head.beam.vertices)),
                6,
            ),
            numbers: buffer,
            told: numbers,
            still,
            film: None,
            layout,
            marks_picture,
            fine,
            running: false,
        }
    }

    /// The still that hangs there while no film runs.
    pub fn still(&mut self, gpu: &Gpu, shade: &wgpu::TextureView, size: [u32; 2], pixels: &[u8]) {
        let texture = film_texture(gpu, size);
        told(gpu, &texture, pixels);
        self.still = bound(gpu, &self.layout, &self.numbers, &texture, shade, &self.marks_picture, &self.fine);
    }

    /// The film's picture of now.
    pub fn film(&mut self, gpu: &Gpu, shade: &wgpu::TextureView, size: [u32; 2], pixels: &[u8]) {
        if self.film.as_ref().is_none_or(|(t, _)| [t.width(), t.height()] != size) {
            let texture = film_texture(gpu, size);
            let group = bound(gpu, &self.layout, &self.numbers, &texture, shade, &self.marks_picture, &self.fine);
            self.film = Some((texture, group));
        }
        if let Some((texture, _)) = &self.film {
            told(gpu, texture, pixels);
        }
    }

    /// `running`: the film, not the still. `shaded`: somebody is in its light.
    pub fn set(&mut self, gpu: &Gpu, games: bool, running: bool, shaded: bool) {
        self.running = running;
        let mut now = self.told;
        now.plane[1] = if shaded { DARK } else { 0.0 };
        now.plane[2] = f32::from(u8::from(games));
        if now != self.told {
            self.told = now;
            write(gpu, &self.numbers, &[now]);
        }
    }

    fn group(&self) -> &wgpu::BindGroup {
        self.film.as_ref().filter(|_| self.running).map_or(&self.still, |f| &f.1)
    }

    /// The screen, and what makes the ground another one. After everything solid that lies under it.
    pub fn draw(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(1, self.group(), &[]);
        self.screen.draw(pass);
        self.marks.draw(pass);
        if let Some(light) = self.light.as_ref().filter(|_| self.running) {
            light.draw(pass);
        }
        self.puddles.draw(pass);
    }

    pub fn draw_beam(&self, pass: &mut wgpu::RenderPass) {
        pass.set_bind_group(1, self.group(), &[]);
        self.beam.draw(pass);
    }
}

fn bound(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    numbers: &wgpu::Buffer,
    film: &wgpu::Texture,
    shade: &wgpu::TextureView,
    marks: &wgpu::TextureView,
    fine: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let film = film.create_view(&Default::default());
    let parts =
        [numbers.as_entire_binding(), TextureView(&film), TextureView(shade), TextureView(marks), Sampler(fine)];
    group(gpu, "film", layout, &parts)
}
