//! `src/game/water/loops.ts`: the two endless loops the water is drawn from. How the surface ripples
//! (slope and height), and where it gathers the sunlight on the tiles. Both are sums of the same kind
//! of waves, tile in space and repeat in time, so the pool never visibly starts again.

use std::f32::consts::TAU;
use std::sync::OnceLock;

use ig_pack::{Net, Wave as Scale};

use crate::world::Detail;

/// The same row of numbers for the same seed.
pub(crate) struct Dice(pub u32);

impl Dice {
    /// 0 to 1, without the 1.
    pub fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }

    pub fn one(&mut self) -> f32 {
        self.roll() as f32
    }
}

struct Wave {
    along: [f32; 2],
    speed: f32,
    height: f32,
    from: f32,
}

pub struct Sheet {
    pub size: u32,
    pub frames: u32,
    /// Bytes a texel.
    pub deep: u32,
    pub pixels: Vec<u8>,
}

pub struct Loops {
    /// Slope in the first two channels, height in the third.
    pub waves: Sheet,
    /// The square root of the brightness, which is 1 on average.
    pub net: Sheet,
}

/// What a loop is made with: texels, frames, and how many waves of which sizes.
struct Recipe {
    size: usize,
    frames: usize,
    seed: u32,
    count: usize,
    sizes: [f64; 2],
    falloff: f64,
}

/// Those of the web game's graphics levels. The plain water is drawn from one picture of the light.
fn recipes(detail: Detail) -> ([Recipe; 2], usize) {
    let waves = |size, frames, count, most| Recipe { size, frames, seed: 7, count, sizes: [2.0, most], falloff: 1.55 };
    let net = |size, frames| Recipe { size, frames, seed: 23, count: 26, sizes: [1.6, 7.0], falloff: 1.35 };
    match detail {
        Detail::Rich => ([waves(128, 32, 34, 18.0), net(256, 32)], 320),
        Detail::Simple => ([waves(64, 20, 20, 11.0), net(128, 20)], 192),
        Detail::Plain => ([waves(64, 1, 20, 11.0), net(128, 1)], 192),
    }
}

/// Made once: the same ones serve every match on water.
pub fn loops(detail: Detail, wave: &Scale, net: &Net) -> &'static Loops {
    static MADE: [OnceLock<Loops>; 3] = [const { OnceLock::new() }; 3];
    MADE[detail as usize].get_or_init(|| make(detail, wave, net))
}

fn make(detail: Detail, wave: &Scale, net: &Net) -> Loops {
    let ([waves, light], rays) = recipes(detail);
    Loops { waves: ripples(&waves, wave), net: gathered(&light, rays, wave, net) }
}

/// Waves whose crests fit the tile and whose periods fit the loop.
fn set(r: &Recipe, scale: &Scale) -> Vec<Wave> {
    let mut dice = Dice(r.seed);
    let round = |v: f64| (v + 0.5).floor();
    let [least, most] = r.sizes;
    let mut all: Vec<Wave> = Vec::with_capacity(r.count);
    for _ in 0..r.count * 8 {
        if all.len() == r.count {
            break;
        }
        let n = least * (most / least).powf((all.len() as f64 + dice.roll()) / r.count as f64);
        let way = dice.roll() * std::f64::consts::TAU;
        let (kx, kz) = (round(way.cos() * n), round(way.sin() * n));
        let along = [kx as f32, kz as f32];
        let len = kx.hypot(kz);
        if len < least * 0.8 || all.iter().any(|w| w.along == along) {
            continue;
        }
        // Long ones are faster, as in real water, and all a little slower: a calm indoor pool.
        let tau = std::f64::consts::TAU;
        let speed = (9.8 * (tau * len / f64::from(scale.tile))).sqrt() * f64::from(scale.seconds) * 0.62 / tau;
        let height = len.powf(-r.falloff) * (0.7 + dice.roll() * 0.6);
        let from = dice.roll() * tau;
        all.push(Wave { along, speed: round(speed).max(1.0) as f32, height: height as f32, from: from as f32 });
    }
    all
}

/// Height, and slope along x and z, of all waves together, at a moment from 0 to 1.
struct Field {
    size: usize,
    height: Vec<f32>,
    slope: [Vec<f32>; 2],
}

impl Field {
    fn new(size: usize) -> Field {
        let none = || vec![0.0; size * size];
        Field { size, height: none(), slope: [none(), none()] }
    }

    fn at(&mut self, set: &[Wave], t: f32) {
        let size = self.size;
        let [sx, sz] = &mut self.slope;
        for all in [&mut self.height, &mut *sx, &mut *sz] {
            all.fill(0.0);
        }
        let step = TAU / size as f32;
        let (mut cos, mut sin) = (vec![0.0f32; size], vec![0.0f32; size]);
        for w in set {
            for (x, (c, s)) in cos.iter_mut().zip(&mut sin).enumerate() {
                (*s, *c) = (w.along[0] * x as f32 * step).sin_cos();
            }
            let steep = w.along.map(|k| k * w.height);
            let rows = self.height.chunks_exact_mut(size).zip(sx.chunks_exact_mut(size)).zip(sz.chunks_exact_mut(size));
            for (z, ((height, sx), sz)) in rows.enumerate() {
                let (s0, c0) = (w.along[1] * z as f32 * step + w.from - w.speed * t * TAU).sin_cos();
                for x in 0..size {
                    let c = c0 * cos[x] - s0 * sin[x];
                    let s = s0 * cos[x] + c0 * sin[x];
                    height[x] += w.height * c;
                    sx[x] -= steep[0] * s;
                    sz[x] -= steep[1] * s;
                }
            }
        }
    }
}

/// How large they are on average.
fn rms(of: &[f32]) -> f32 {
    let sum: f64 = of.iter().map(|v| f64::from(*v) * f64::from(*v)).sum();
    let mean = (sum / of.len() as f64).sqrt() as f32;
    if mean > 0.0 { mean } else { 1.0 }
}

/// Calls `one` for every frame, on as many threads as there are.
fn frames(count: usize, pixels: &mut [u8], one: impl Fn(usize, &mut [u8]) + Sync) {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
    let each = pixels.len() / count;
    let share = count.div_ceil(threads);
    std::thread::scope(|s| {
        for (k, part) in pixels.chunks_mut(each * share).enumerate() {
            let one = &one;
            s.spawn(move || part.chunks_exact_mut(each).enumerate().for_each(|(i, p)| one(k * share + i, p)));
        }
    });
}

fn ripples(r: &Recipe, scale: &Scale) -> Sheet {
    let set = set(r, scale);
    let mut first = Field::new(r.size);
    first.at(&set, 0.0);
    // So that hardly any slope is steeper than a byte can say.
    let (steep, high) = (127.0 / (rms(&first.slope[0]) * 3.4), 127.0 / (rms(&first.height) * 3.2));
    let mut pixels = vec![255; r.size * r.size * 4 * r.frames];
    frames(r.frames, &mut pixels, |i, to| {
        let mut f = Field::new(r.size);
        f.at(&set, i as f32 / r.frames as f32);
        for (k, texel) in to.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            texel[0] = (127.5 + f.slope[0][k] * steep) as u8;
            texel[1] = (127.5 + f.slope[1][k] * steep) as u8;
            texel[2] = (127.5 + f.height[k] * high) as u8;
        }
    });
    Sheet { size: r.size as u32, frames: r.frames as u32, deep: 4, pixels }
}

/// Drops a grid of rays through the surface and counts where they land.
fn gathered(r: &Recipe, rays: usize, scale: &Scale, net: &Net) -> Sheet {
    let set = set(r, scale);
    let mut first = Field::new(rays);
    first.at(&set, 0.0);
    // Just so far that neighbours cross and draw the bright net.
    let bend = 0.034 / rms(&first.slope[0]);
    let size = r.size;
    let per = (size * size) as f32 / (rays * rays) as f32;
    let mut pixels = vec![0; size * size * r.frames];
    frames(r.frames, &mut pixels, |i, to| {
        let mut f = Field::new(rays);
        f.at(&set, i as f32 / r.frames as f32);
        let mut grid = vec![0.0f32; size * size];
        for (k, (sx, sz)) in f.slope[0].iter().zip(&f.slope[1]).enumerate() {
            let land =
                |from: usize, slope: f32| (from as f32 / rays as f32 + slope * bend).rem_euclid(1.0) * size as f32;
            let (px, pz) = (land(k % rays, *sx), land(k / rays, *sz));
            let (x, z) = (px as usize, pz as usize);
            let (fx, fz) = (px - x as f32, pz - z as f32);
            let (x0, x1) = (x % size, (x + 1) % size);
            let (z0, z1) = (z % size * size, (z + 1) % size * size);
            grid[z0 + x0] += (1.0 - fx) * (1.0 - fz) * per;
            grid[z0 + x1] += fx * (1.0 - fz) * per;
            grid[z1 + x0] += (1.0 - fx) * fz * per;
            grid[z1 + x1] += fx * fz * per;
        }
        // A light blur takes the grain of the rays out.
        for z in 0..size {
            let (row, up, down) = (z * size, (z + size - 1) % size * size, (z + 1) % size * size);
            for x in 0..size {
                let (l, r) = ((x + size - 1) % size, (x + 1) % size);
                let beside = grid[row + l] + grid[row + r] + grid[up + x] + grid[down + x];
                let across = grid[up + l] + grid[up + r] + grid[down + l] + grid[down + r];
                let v = grid[row + x] * 0.36 + beside * 0.11 + across * 0.05;
                to[row + x] = ((v / net.range).sqrt() * 255.0) as u8;
            }
        }
    });
    Sheet { size: size as u32, frames: r.frames as u32, deep: 1, pixels }
}

impl Sheet {
    /// One frame half as large, as a graphics card makes its smaller copies.
    pub fn halved(&self) -> Sheet {
        let (size, deep) = (self.size as usize, self.deep as usize);
        let half = size / 2;
        let mut pixels = Vec::with_capacity(self.pixels.len() / 4);
        for frame in self.pixels.chunks_exact(size * size * deep) {
            for z in 0..half {
                for x in 0..half {
                    for c in 0..deep {
                        let at = |dx, dz| u32::from(frame[((z * 2 + dz) * size + x * 2 + dx) * deep + c]);
                        pixels.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                    }
                }
            }
        }
        Sheet { size: half as u32, pixels, ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAVE: Scale = Scale { tile: 7.0, height: 0.05, slope: 0.4, seconds: 4.8 };
    const NET: Net = Net { tile: 4.6, range: 5.0 };

    #[test]
    fn the_loops_close_and_the_light_is_as_much_as_falls_in() {
        let made = make(Detail::Simple, &WAVE, &NET);
        for s in [&made.waves, &made.net] {
            assert_eq!(s.pixels.len() as u32, s.size * s.size * s.deep * s.frames);
        }
        // Brightness 1 on average, but for the few spots a byte cannot say: what one gains another lacks.
        let light = made.net.pixels.iter().map(|v| (f32::from(*v) / 255.0).powi(2) * NET.range);
        let mean = light.sum::<f32>() / made.net.pixels.len() as f32;
        assert!((0.9..1.0).contains(&mean), "{mean}");
        // The last frame is as near to the first as the first to the second.
        let each = made.waves.pixels.len() / made.waves.frames as usize;
        let frame = |i: usize| &made.waves.pixels[i * each..(i + 1) * each];
        let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
        let (round, on) = (far(frame(19), frame(0)), far(frame(0), frame(1)));
        assert!(round < on * 3 / 2, "{round} {on}");
    }

    /// The first texels of its own loops and the sum of them all, read from a page that made them.
    #[test]
    fn they_are_those_of_the_web_game() {
        let made = make(Detail::Simple, &WAVE, &NET);
        let waves = [175, 158, 152, 255, 148, 160, 160, 255, 133, 167, 163, 255, 133, 177, 164, 255];
        let net = [159, 167, 177, 201, 249, 255, 221, 188, 187, 190, 193, 196, 193, 170, 132, 108];
        for (ours, first, sum) in [(&made.waves, waves, 52_100_862.0), (&made.net, net, 32_274_514.0)] {
            let near = ours.pixels.iter().zip(first).all(|(a, b)| a.abs_diff(b) <= 1);
            assert!(near, "{:?} for {first:?}", &ours.pixels[..16]);
            let all = ours.pixels.iter().map(|v| f64::from(*v)).sum::<f64>();
            assert!((all / sum - 1.0).abs() < 1e-3, "{all} for {sum}");
        }
    }
}
