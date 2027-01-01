//! The street to try a controller on, out of photographs: a strip that goes all the way round, and eight
//! steps of a run in three colours. `src/screens/pad/flat-try.ts` of the web game, which draws it like this
//! over a match.

use aim_ui::prelude::*;
use ig_sim::constants::EYE_HEIGHT;

use super::tryout::{PLACE, Tryout};
use crate::kit;

const STREET: &str = "settings/street";
const RUN: &str = "settings/run";
/// Their sizes. They are asked for at half of that, which is about how large they are seen.
const HALF: f32 = 0.5;
const STRIP: (f32, f32) = (3072.0, 611.0);
const SHEET: (f32, f32) = (1120.0, 450.0);
/// A robot's box in the second one, its pixels for a metre, and metres for a whole step.
const BOX: (f32, f32) = (140.0, 150.0);
const METER: f32 = 150.0 / 2.1;
const STEPS: usize = 8;
const LONG: f32 = 2.52;
/// Metres: what is in the middle of that box.
const MIDDLE: f32 = 0.92;
const COLORS: [u32; 3] = [0xE3BD80, 0xC8674B, 0x5A86B0];
const SKY: Color = Color::hex(0x83719C);
const GROUND: Color = Color::hex(0x67586B);
/// Logical pixels of the picture that share a direction.
const SLICE: f32 = 3.0;

struct Bit {
    at: Vec2,
    way: Vec2,
    turn: f32,
    size: f32,
    color: Color,
}

#[derive(Default)]
pub struct Street {
    /// How far each of them ran, and where it was.
    ran: Vec<(f64, f64, f32)>,
    bits: Vec<Bit>,
    flash: f32,
    dice: u32,
    hits: Vec<Option<usize>>,
}

/// How a point of the street lands in the picture: to the right, down, and pixels for a metre there. Looking
/// up moves it all down, straight, as a lens would that shifts: what is in the middle is what is hit.
fn place(game: &Tryout, size: Vec2, zoom: f32, [x, y, z]: [f64; 3]) -> Option<(Vec2, f32)> {
    let (dx, dz) = (x - PLACE.eye.x, z - PLACE.eye.z);
    let (sin, cos) = game.yaw.sin_cos();
    let (right, ahead) = (dx * cos - dz * sin, -dx * sin - dz * cos);
    (ahead >= 0.3).then(|| {
        let up = game.pitch.tan() - (y - EYE_HEIGHT) / ahead;
        let at = vec2(size.x / 2.0 + (right / ahead) as f32 * zoom, size.y / 2.0 + up as f32 * zoom);
        (at, zoom / ahead as f32)
    })
}

impl Street {
    pub fn fired(&mut self, hit: Option<usize>) {
        self.flash = 1.0;
        self.hits.push(hit);
    }

    fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 8) as f32 / 16_777_216.0
    }

    /// `fov`: of the whole height, in degrees, wide and zoomed in.
    pub fn draw(&mut self, ui: &mut Ui, game: &Tryout, fov: [f64; 2], dt: f32) {
        let images = [STREET, RUN].map(|name| ui.res.images.get(name));
        let ready = images.map(|i| ui.res.images.state(i) == ImageState::Ready);
        ui.canvas(block().cover().inert(), |p, size| {
            let angle = (fov[0] + (fov[1] - fov[0]) * game.zoom).to_radians() / 2.0;
            let zoom = size.y / 2.0 / angle.tan() as f32;
            p.clipped(size.to_rect(), Corners::SQUARE, |p| {
                let level = size.y / 2.0 + game.pitch.tan() as f32 * zoom;
                p.fill(size.to_rect(), SKY);
                p.fill(rect(0.0, level, size.x, (size.y - level).max(0.0)), GROUND);
                if ready[0] {
                    round(p, images[0], size, zoom, level, game.yaw as f32);
                }
                self.robots(p, ready[1].then_some(images[1]), game, size, zoom);
                self.shots(p, game, size, zoom, dt);
            });
        });
    }

    fn robots(&mut self, p: &mut Painter, sheet: Option<aim_ui::draw::ImageId>, game: &Tryout, size: Vec2, zoom: f32) {
        self.ran.resize(game.targets.len(), (0.0, 0.0, 0.0));
        let mut all: Vec<(usize, Vec2, f32)> = Vec::with_capacity(game.targets.len());
        for (i, t) in game.targets.iter().enumerate() {
            let (x, z, far) = self.ran[i];
            self.ran[i] = (t.x, t.z, far + ((t.x - x).hypot(t.z - z) as f32) % LONG);
            if t.gone <= 0.0
                && let Some((at, meter)) = place(game, size, zoom, [t.x, f64::from(MIDDLE), t.z])
            {
                all.push((i, at, meter));
            }
        }
        // The far ones first.
        all.sort_by(|a, b| a.2.total_cmp(&b.2));
        for (i, at, m) in all {
            let (w, h) = (0.84 * m, 0.18 * m);
            let shade = rect(at.x - w / 2.0, at.y + MIDDLE * m - h / 2.0, w, h);
            p.shape(shade, Corners::round(h / 2.0), Color::hex(0x241630).alpha(0.4), None);
            let Some(sheet) = sheet else { continue };
            let step = (self.ran[i].2 / LONG * STEPS as f32) as usize % STEPS;
            let yaw = game.targets[i].yaw;
            // They run where they look: to the left it is the same picture from behind the mirror.
            let left = -yaw.sin() * game.yaw.cos() + yaw.cos() * game.yaw.sin() < 0.0;
            let k = m / METER;
            let k = k / HALF;
            let m = Affine::translate(at.x, at.y) * Affine::scale(if left { -k } else { k }, k);
            p.transformed(m, |p| {
                let (w, h) = (BOX.0 * HALF, BOX.1 * HALF);
                let cell = rect(-w / 2.0, -h / 2.0, w, h);
                p.clipped(cell.inset(0.5), Corners::SQUARE, |p| {
                    let (x, y) = (cell.x - step as f32 * w, cell.y - (i % 3) as f32 * h);
                    p.image(sheet, rect(x, y, SHEET.0 * HALF, SHEET.1 * HALF), Corners::SQUARE, 1.0);
                });
            });
        }
    }

    /// The beam from below the picture to its middle, and what flies off somebody who was hit.
    fn shots(&mut self, p: &mut Painter, game: &Tryout, size: Vec2, zoom: f32, dt: f32) {
        for hit in std::mem::take(&mut self.hits).into_iter().flatten() {
            let t = game.targets[hit];
            let Some((at, m)) = place(game, size, zoom, [t.x, 1.0, t.z]) else { continue };
            for i in 0..22 {
                let (way, pace) = (self.roll() * std::f32::consts::TAU, (1.0 + 3.0 * self.roll()) * m);
                let size = (0.06 + 0.1 * self.roll()) * m;
                let color = if i % 4 == 0 { kit::CREAM } else { Color::hex(COLORS[hit % 3]) };
                let way = vec2(way.cos() * pace, way.sin() * pace - 2.0 * m);
                self.bits.push(Bit { at, way, turn: i as f32, size, color });
            }
        }
        if self.flash > 0.0 {
            let strong = self.flash;
            let (from, to) = (vec2(size.x * 0.76, size.y * 1.02), vec2(size.x / 2.0, size.y / 2.0));
            let all = [(16.0, kit::YELLOW.alpha(0.35)), (6.0, Color::hex(0xFFD95C)), (2.5, Color::hex(0xFFFBE8))];
            for (wide, color) in all {
                p.line(from, to, wide * size.y * (0.4 + 0.6 * strong) / 400.0, color.fade(strong));
            }
            self.flash = (strong - dt * 4.0).max(0.0);
        }
        self.bits.retain(|b| b.size > 0.6 && b.at.y < size.y + 20.0);
        for b in &mut self.bits {
            b.way.y += size.y * 1.6 * dt;
            b.at += b.way * dt;
            b.size *= (-2.2 * dt).exp();
            b.turn += 6.0 * dt;
            let half = b.size / 2.0;
            p.transformed(Affine::translate(b.at.x, b.at.y) * Affine::rotate(b.turn), |p| {
                p.fill(rect(-half, -half, b.size, b.size), b.color);
            });
        }
    }

    /// Something still flies.
    pub fn moves(&self) -> bool {
        self.flash > 0.0 || !self.bits.is_empty()
    }
}

/// The strip that goes all the way round, as a lens sees it: in slices, each of them straight.
fn round(p: &mut Painter, strip: aim_ui::draw::ImageId, size: Vec2, zoom: f32, level: f32, yaw: f32) {
    // Its pixels for a radian, and for a height as far away as it is high.
    let a = STRIP.0 / std::f32::consts::TAU;
    let middle = size.x / 2.0;
    let way = |x: f32| ((x - middle) / zoom).atan();
    let count = (size.x / SLICE).ceil() as usize;
    for i in 0..count {
        let (x0, x1) = (i as f32 * SLICE, ((i + 1) as f32 * SLICE).min(size.x));
        let (w0, w1) = (way(x0), way(x1));
        // Where this slice begins in the strip, and how much wider and higher it is drawn.
        let from = ((w0 - yaw) * a).rem_euclid(STRIP.0);
        let wide = (w1 - w0) * a;
        let sx = (x1 - x0) / wide.max(0.01);
        let sy = zoom / a * 1.0f32.hypot(((x0 + x1) / 2.0 - middle) / zoom);
        let top = level - STRIP.1 / 2.0 * sy;
        let foot = top + STRIP.1 * sy;
        let mut part = |y0: f32, y1: f32, sy: f32, top: f32| {
            if y1 <= y0 {
                return;
            }
            p.clipped(rect(x0, y0, x1 - x0 + 0.5, y1 - y0), Corners::SQUARE, |p| {
                let mut draw = |from: f32| {
                    let m = Affine::translate(x0 - from * sx, top) * Affine::scale(sx / HALF, sy / HALF);
                    let all = rect(0.0, 0.0, STRIP.0 * HALF, STRIP.1 * HALF);
                    p.transformed(m, |p| p.image(strip, all, Corners::SQUARE, 1.0));
                };
                draw(from);
                // Once round it begins anew.
                if from + wide > STRIP.0 {
                    draw(from - STRIP.0);
                }
            });
        };
        part(top.max(0.0), foot.min(size.y), sy, top);
        // Higher or lower than it was photographed there is more of that sky and more of that street: its
        // first and its last line, drawn out.
        const OUT: f32 = 2000.0;
        part(0.0, (top + 1.0).min(size.y), OUT, top + 1.0 - OUT);
        part((foot - 1.0).max(0.0), size.y, OUT, foot - 1.0 - (STRIP.1 - 1.0) * OUT);
    }
}
