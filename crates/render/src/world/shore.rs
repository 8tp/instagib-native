//! `src/game/water/shore.ts`: where the water meets the building at a height of it. For every cell the
//! way to the nearest wall that stands in the water, and how high the bottom is. All heights at which
//! that changes are known beforehand, so a rising tide has nothing left to work out.

use ig_pack::{Shore as Scale, WaterSpec};
use ig_sim::Aabb;

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub nx: usize,
    pub nz: usize,
    pub cell: f32,
    pub from: [f32; 2],
}

impl Grid {
    pub fn over(water: &WaterSpec, cell: f32) -> Grid {
        let [x0, z0, x1, z1] = water.area.map(|v| v as f32);
        let many = |a: f32, b: f32| ((b - a) / cell).round() as usize;
        Grid { nx: many(x0, x1), nz: many(z0, z1), cell, from: [x0, z0] }
    }
}

/// The outline of the water between two heights.
pub struct Shore {
    pub solid: Vec<bool>,
    /// Two bytes a cell: the way to a wall, and the height of the bottom.
    pub pixels: Vec<u8>,
}

pub struct Shores {
    /// Where one ends and the next begins: tops and undersides of what stands in the pool.
    heights: Vec<f32>,
    all: Vec<Shore>,
}

impl Shores {
    pub fn new(boxes: &[Aabb], water: &WaterSpec, grid: &Grid, scale: &Scale) -> Shores {
        let [x0, z0, x1, z1] = water.area;
        let (low, high) = (water.tide.low, water.tide.high);
        let inside = |b: &&Aabb| b.max[0] > x0 && b.min[0] < x1 && b.max[2] > z0 && b.min[2] < z1;
        let mut heights: Vec<f32> = boxes
            .iter()
            .filter(inside)
            .flat_map(|b| [b.min[1], b.max[1]])
            .filter(|y| *y > low - 0.5 && *y < high + 0.5)
            .map(|y| y as f32)
            .collect();
        heights.sort_by(f32::total_cmp);
        heights.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let levels = std::iter::once(low.min(heights.first().map_or(low, |h| f64::from(*h) - 0.01)));
        let levels: Vec<f64> = levels.chain(heights.iter().map(|h| f64::from(*h) + 0.001)).collect();
        // Box 1 is the ceiling.
        let near: Vec<&Aabb> = boxes
            .iter()
            .enumerate()
            .filter(|(i, b)| {
                let m = 3.0;
                *i != 1 && b.max[0] > x0 - m && b.min[0] < x1 + m && b.max[2] > z0 - m && b.min[2] < z1 + m
            })
            .map(|(_, b)| b)
            .collect();
        Shores { all: levels.iter().map(|l| shore(&near, grid, scale, *l)).collect(), heights }
    }

    /// Which one it is at this height of the water.
    pub fn index(&self, level: f32) -> usize {
        self.heights.iter().take_while(|h| **h <= level).count()
    }

    pub fn get(&self, index: usize) -> &Shore {
        &self.all[index]
    }
}

fn shore(boxes: &[&Aabb], g: &Grid, scale: &Scale, level: f64) -> Shore {
    let mut far = vec![scale.dist; g.nx * g.nz];
    let mut top = vec![0.0f32; g.nx * g.nz];
    for b in boxes {
        let wall = b.min[1] < level && b.max[1] > level;
        let floor = b.max[1] <= level;
        if !wall && !floor {
            continue;
        }
        let reach = if wall { scale.dist } else { 0.0 };
        // Of the cells whose middle it may reach.
        let span = |axis: usize, from: f32, n: usize| {
            let to = |v: f32| ((v - from) / g.cell - 0.5).clamp(0.0, n as f32);
            let (a, b) = (b.min[axis] as f32 - reach, b.max[axis] as f32 + reach);
            to(a).floor() as usize..((to(b).ceil() as usize) + 1).min(n)
        };
        for iz in span(2, g.from[1], g.nz) {
            let z = g.from[1] + (iz as f32 + 0.5) * g.cell;
            let dz = (b.min[2] as f32 - z).max(z - b.max[2] as f32);
            for ix in span(0, g.from[0], g.nx) {
                let x = g.from[0] + (ix as f32 + 0.5) * g.cell;
                let dx = (b.min[0] as f32 - x).max(x - b.max[0] as f32);
                let i = iz * g.nx + ix;
                if wall {
                    let way = if dx > 0.0 && dz > 0.0 { dx.hypot(dz) } else { dx.max(dz) };
                    far[i] = far[i].min(way);
                } else if dx < 0.0 && dz < 0.0 {
                    top[i] = top[i].max(b.max[1] as f32);
                }
            }
        }
    }
    let solid = far.iter().map(|d| *d <= 0.0).collect();
    let bytes = far.iter().zip(&top).flat_map(|(d, t)| [(d / scale.dist * 255.0) as u8, (t / scale.top * 255.0) as u8]);
    Shore { solid, pixels: bytes.collect() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_a_wall_until_the_water_covers_it() {
        let tide =
            ig_pack::Tide { low: 1.0, high: 3.0, high_hold: 1.0, drain: 1.0, low_hold: 1.0, rise: 1.0, warn: 0.0 };
        let water = WaterSpec { area: [0.0, 0.0, 8.0, 4.0], well: [0.0; 2], tide };
        let floor = Aabb::from_six([-9.0, -1.0, -9.0, 9.0, 0.0, 9.0]);
        let ceiling = Aabb::from_six([-9.0, 9.0, -9.0, 9.0, 10.0, 9.0]);
        let step = Aabb::from_six([4.0, 0.0, 0.0, 6.0, 2.0, 4.0]);
        let g = Grid::over(&water, 0.5);
        let s = Shores::new(&[floor, ceiling, step], &water, &g, &Scale { dist: 2.5, top: 7.0 });
        assert_eq!((g.nx, g.nz, s.all.len()), (16, 8, 2));
        let (low, high) = (s.get(s.index(1.0)), s.get(s.index(2.5)));
        // Cell 9 is in the step, cell 7 a quarter of a metre before it, cell 0 out of reach.
        assert!(low.solid[9] && !low.solid[7] && !high.solid[9]);
        assert_eq!((low.pixels[14], low.pixels[0]), ((0.25 / 2.5 * 255.0) as u8, 255));
        assert_eq!((high.pixels[18], high.pixels[19]), (255, (2.0 / 7.0 * 255.0) as u8));
    }
}
