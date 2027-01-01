//! The signs of the training range, and what points the way there: painted once with the pages' own brush
//! onto a sheet, and put up in the world. `signs.ts`, `first-marks.ts` and `ghost.ts` of
//! `src/game/training`.

use std::collections::HashMap;

use aim_gpu::Gpu;
use aim_ui::prelude::*;
use aim_ui::{Options, Ui};
use ig_render::{Boards, Corner};
use ig_sim::Vec3;
use ig_training::keys::Keys;
use ig_training::range::Range;
use ig_training::range::seen::{Arrow, Ring, SPIRIT, Spirit, Told};
use ig_training::tables::{Painted, Shape, Step};

use crate::show::linear;

/// Pixels of one sign, how many stand beside each other on the sheet, and how many such rows there are.
/// Below them is a strip for the board of the first minute.
const CELL: u32 = 256;
const ACROSS: u32 = 6;
const ROWS: u32 = 3;
/// Each has so much of its own ground around it: in the small sizes a pixel is as wide as many here.
const EDGE: u32 = 16;
const STEP: u32 = CELL + 2 * EDGE;
const SHEET: [u32; 2] = [STEP * ACROSS, STEP * (ROWS + 1)];
/// Each half as large as the one before, or they would flicker from afar.
const SIZES: u32 = 6;
/// A little inside of each picture, so that its neighbour never shows at the edge.
const INSIDE: f64 = 0.97;

struct Sheet {
    ui: Ui,
    brush: aim_ui::Renderer,
    sizes: Vec<wgpu::TextureView>,
    /// For whoever reads it, as sRGB.
    view: wgpu::TextureView,
}

#[derive(Default)]
pub struct Signs {
    sheet: Option<Sheet>,
    /// What is on it, in the order it came there, by where it lies in memory: each picture of a sign is one and
    /// the same as long as it looks the same.
    on: Vec<&'static Painted>,
    /// The board of the first minute, and which one it is.
    board: Option<((Step, usize, Keys), Told)>,
    /// The symbols, which the brush wants to keep.
    symbols: HashMap<String, Icon>,
    solid: Vec<Corner>,
    veil: Vec<Corner>,
}

impl Sheet {
    fn new(gpu: &Gpu) -> Sheet {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("signs"),
            size: wgpu::Extent3d { width: SHEET[0], height: SHEET[1], depth_or_array_layers: 1 },
            mip_level_count: SIZES,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
            texture_binding_view_dimension: None,
        });
        let one = |level| {
            let one = Some(1);
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: one,
                ..Default::default()
            })
        };
        Sheet {
            ui: Ui::new(Options { system_fonts: false }),
            brush: aim_ui::Renderer::new(&gpu.device, format),
            sizes: (0..SIZES).map(one).collect(),
            view: texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
                ..Default::default()
            }),
        }
    }

    /// `draw`: what is new, so many times as large. `whole`: it is all there is.
    fn paint(&mut self, gpu: &Gpu, whole: bool, draw: &dyn Fn(&mut Painter, f32)) {
        let load = if whole { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
        for (level, to) in (0..).zip(&self.sizes) {
            let [w, h] = SHEET.map(|v| v >> level);
            let k = 1.0 / (1 << level) as f32;
            self.ui.set_window(w, h, 1.0);
            self.ui.invalidate();
            // Twice: words are measured in the first and stand in the second.
            for _ in 0..2 {
                self.ui.frame(0.0, |ui| _ = ui.canvas(block().cover(), |p, _| draw(p, k)));
            }
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            self.brush.prepare(&gpu.device, &gpu.queue, &mut encoder, &mut self.ui);
            self.brush.render(&mut encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("signs"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            }));
            gpu.queue.submit([encoder.finish()]);
        }
    }
}

fn hex(color: &str) -> Color {
    Color::parse(color).unwrap_or(Color::WHITE)
}

/// Where the board of the first minute lies: in the row below all signs.
fn below() -> Vec2 {
    cell((ACROSS * ROWS) as usize)
}

/// Where the nth sign lies on the sheet, in pixels.
fn cell(nth: usize) -> Vec2 {
    let nth = nth as u32;
    vec2((nth % ACROSS * STEP + EDGE) as f32, (nth / ACROSS * STEP + EDGE) as f32)
}

impl Signs {
    /// Everything there is now. `eye`: for what fades beside us. Called in every frame of the range.
    pub fn see(&mut self, gpu: &Gpu, boards: &mut Boards, range: &Range, eye: Vec3, feet: Vec3) {
        self.pictures(gpu, boards, range);
        self.solid.clear();
        self.veil.clear();
        for (sign, painted) in range.signs() {
            let Some(nth) = self.on.iter().position(|p| std::ptr::eq(*p, painted)) else { continue };
            let size = f64::from(CELL);
            let at = Rect { w: size as f32, h: size as f32, ..Rect::ZERO }.translate(cell(nth));
            self.picture((sign.at, sign.yaw), [sign.size; 2], at, eye);
        }
        if let Some((_, told)) = &self.board {
            let [w, h] = told.painted.size.map(|v| v as f32);
            let (at, size) = ((told.at, told.yaw), [told.wide, told.high]);
            self.picture(at, size, rect(below().x, below().y, w, h), eye);
        }
        if let Some(arrow) = range.arrow() {
            self.arrow(&arrow);
        }
        if let Some(ring) = range.ring() {
            self.ring(&ring);
        }
        if let Some(spirit) = range.spirit(feet) {
            self.spirit(&spirit, eye);
        }
        boards.set(gpu, &self.solid, &self.veil);
    }

    /// Paints what is not on the sheet yet. All of it only when there is no more room, which is when somebody
    /// has gone through nearly everything the signs can say.
    fn pictures(&mut self, gpu: &Gpu, boards: &mut Boards, range: &Range) {
        let turn = range.board_turn();
        let turned = turn != self.board.as_ref().map(|b| b.0);
        if turned {
            self.board = turn.zip(range.board());
        }
        let mut new = self.on.len();
        for (_, painted) in range.signs() {
            if !self.on.iter().any(|on| std::ptr::eq(*on, painted)) {
                self.on.push(painted);
            }
        }
        let first = self.sheet.is_none();
        if !first && !turned && new == self.on.len() {
            return;
        }
        let whole = first || self.on.len() > (ACROSS * ROWS) as usize;
        if whole {
            new = 0;
            self.on.clear();
            for (_, painted) in range.signs() {
                if !self.on.iter().any(|on| std::ptr::eq(*on, painted)) {
                    self.on.push(painted);
                }
            }
        }
        let board = self.board.as_ref().map(|b| &b.1.painted).filter(|_| turned || whole);
        for painted in self.on[new..].iter().copied().chain(board) {
            for shape in &painted.shapes {
                if let Shape::Path { path, .. } = shape {
                    self.symbols.entry(path.clone()).or_insert_with(|| symbol(path));
                }
            }
        }
        let sheet = self.sheet.get_or_insert_with(|| Sheet::new(gpu));
        let (on, symbols) = (&self.on, &self.symbols);
        sheet.paint(gpu, whole, &|p, k| {
            for (nth, painted) in on.iter().enumerate().skip(new) {
                put(p, painted, (cell(nth), k), symbols);
            }
            if let Some(board) = board {
                put(p, board, (below(), k), symbols);
            }
        });
        if first {
            boards.sheet(gpu, &sheet.view);
        }
    }

    /// A flat picture, if we stand in front of it. At yaw 0 it faces south, +z.
    fn picture(&mut self, (at, yaw): (Vec3, f64), [wide, high]: [f64; 2], on: Rect, eye: Vec3) {
        let (sin, cos) = yaw.sin_cos();
        if (eye[0] - at[0]) * sin + (eye[2] - at[2]) * cos <= 0.0 {
            return;
        }
        let corner = |r: f64, u: f64| Corner {
            at: [at[0] + cos * r * wide, at[1] + u * high, at[2] - sin * r * wide].map(|v| v as f32),
            color: [1.0; 4],
            uv: [
                (f64::from(on.x) + (0.5 + r * INSIDE) * f64::from(on.w)) / f64::from(SHEET[0]),
                (f64::from(on.y) + (0.5 - u * INSIDE) * f64::from(on.h)) / f64::from(SHEET[1]),
            ]
            .map(|v| v as f32),
        };
        let [a, b, c, d] = [corner(-0.5, 0.5), corner(0.5, 0.5), corner(-0.5, -0.5), corner(0.5, -0.5)];
        self.solid.extend([a, c, b, c, d, b]);
    }

    /// A cone with four sides, its tip down.
    fn arrow(&mut self, a: &Arrow) {
        let color = plain(a.color, 1.0);
        let corner = |x: f64, y: f64, z: f64| Corner {
            at: [a.at[0] + x, a.at[1] + y, a.at[2] + z].map(|v| v as f32),
            color,
            uv: Corner::PLAIN,
        };
        let side = |i: u32| {
            let (sin, cos) = (a.turn + f64::from(i) * std::f64::consts::FRAC_PI_2).sin_cos();
            corner(sin * a.radius, a.height / 2.0, cos * a.radius)
        };
        let (tip, top) = (corner(0.0, -a.height / 2.0, 0.0), corner(0.0, a.height / 2.0, 0.0));
        for i in 0..4 {
            self.solid.extend([side(i), side(i + 1), tip, side(i), side(i + 1), top]);
        }
    }

    fn ring(&mut self, r: &Ring) {
        const PARTS: u32 = 32;
        let color = plain(r.color, 1.0);
        let corner = |i: u32, far: f64| {
            let (sin, cos) = (f64::from(i) / f64::from(PARTS) * std::f64::consts::TAU).sin_cos();
            let at = [r.at[0] + sin * far, r.at[1], r.at[2] + cos * far].map(|v| v as f32);
            Corner { at, color, uv: Corner::PLAIN }
        };
        for i in 0..PARTS {
            let [a, b, c, d] = [corner(i, r.inner), corner(i, r.outer), corner(i + 1, r.inner), corner(i + 1, r.outer)];
            self.solid.extend([a, b, c, b, d, c]);
        }
    }

    /// Only the sides we see, or those behind would show through.
    fn spirit(&mut self, s: &Spirit, eye: Vec3) {
        let (sin, cos) = s.yaw.unwrap_or(0.0).sin_cos();
        let color = [1.0, 1.0, 1.0, s.alpha as f32];
        for (size, middle) in SPIRIT {
            let half = size.map(|v| v / 2.0);
            let place = |p: Vec3| -> Vec3 {
                [s.feet[0] + p[0] * cos + p[2] * sin, s.feet[1] + middle + p[1], s.feet[2] - p[0] * sin + p[2] * cos]
            };
            for axis in 0..3 {
                for side in [-1.0, 1.0] {
                    let at = |u: f64, v: f64| {
                        let mut p = [0.0; 3];
                        (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) =
                            (side * half[axis], u * half[(axis + 1) % 3], v * half[(axis + 2) % 3]);
                        place(p)
                    };
                    let (face, inside) = (at(0.0, 0.0), place([0.0; 3]));
                    let seen: f64 = (0..3).map(|i| (face[i] - inside[i]) * (eye[i] - face[i])).sum();
                    if seen <= 0.0 {
                        continue;
                    }
                    let corner = |u, v| Corner { at: at(u, v).map(|v| v as f32), color, uv: Corner::PLAIN };
                    let [a, b, c, d] = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0), corner(1.0, 1.0)];
                    self.veil.extend([a, b, c, b, d, c]);
                }
            }
        }
    }

    /// The range is left: nothing of it stands anywhere.
    pub fn clear(&mut self, gpu: &Gpu, boards: &mut Boards) {
        if !self.solid.is_empty() || !self.veil.is_empty() {
            self.solid.clear();
            self.veil.clear();
            boards.set(gpu, &[], &[]);
        }
    }

    /// Another graphics card: everything that lay on the old one is painted anew.
    pub fn forget(&mut self) {
        *self = Signs { symbols: std::mem::take(&mut self.symbols), ..Signs::default() };
    }
}

fn plain(color: &str, alpha: f32) -> [f32; 4] {
    let [r, g, b] = linear(color);
    [r, g, b, alpha]
}

/// Half of a symbol's box, in the units of its path.
const HALF: f32 = 512.0;

/// A path as a symbol of 1024 by 1024 of its units around 0, 0: the brush fills those by the even-odd rule.
/// There is a handful of them, and they are needed as long as the program runs.
fn symbol(path: &str) -> Icon {
    let svg = format!(
        r#"<svg viewBox="-512 -512 1024 1024" fill="currentColor"><path fill-rule="evenodd" d="{path}"/></svg>"#
    );
    let name = format!("sign {path}");
    Icon::new(name.leak(), svg.leak())
}

/// `at`: where it lies on the whole sheet, and how large that is now.
fn put(p: &mut Painter, painted: &Painted, (at, k): (Vec2, f32), symbols: &HashMap<String, Icon>) {
    let [w, h] = painted.size.map(|v| v as f32 * k);
    let all = rect(at.x * k, at.y * k, w, h);
    let edge = EDGE as f32 * k;
    p.fill(rect(all.x - edge, all.y - edge, all.w + 2.0 * edge, all.h + 2.0 * edge), hex(&painted.color));
    let spot = |[x, y]: [f64; 2]| vec2(all.x + x as f32 * k, all.y + y as f32 * k);
    for shape in &painted.shapes {
        match shape {
            Shape::Path { path, at, scale, color } => {
                let Some(icon) = symbols.get(path) else { continue };
                let (at, half) = (spot(*at), HALF * *scale as f32 * k);
                p.clipped(all, Corners::SQUARE, |p| {
                    p.icon(*icon, rect(at.x - half, at.y - half, 2.0 * half, 2.0 * half), hex(color));
                });
            }
            Shape::Words { words, at, size, color, weight, most } => {
                let mut style = crate::kit::words(*size as f32 * k).line_height(1.0);
                style.weight = *weight as f32;
                let mut id = p.res.text.shape(&[(words, style)]);
                let (wide, most) = (p.res.text.measure(id, f32::INFINITY, 1).x, *most as f32 * k);
                if most > 0.0 && wide > most {
                    style.size *= most / wide;
                    id = p.res.text.shape(&[(words, style)]);
                }
                let (at, size) = (spot(*at), p.res.text.measure(id, f32::INFINITY, 1));
                p.shaped_text(
                    id,
                    rect(at.x - size.x / 2.0, at.y - size.y / 2.0, size.x, size.y),
                    0.0,
                    1,
                    &[hex(color)],
                );
            }
        }
    }
}
