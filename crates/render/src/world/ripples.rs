//! `src/game/water/ripples.ts`: what bodies, shots and the pumps do to the surface. They push a field
//! of heights, which runs outward, bounces off the walls and dies away. Only for the eye: nobody's
//! movement or aim knows of it.

use crate::world::shore::Grid;

/// What the largest byte means: slope, and metres.
pub const SLOPE: f32 = 0.7;
pub const HEIGHT: f32 = 0.35;

const SPEED: f32 = 2.6;
/// A second.
const DAMP: f32 = 0.85;
const FOAM_FADE: f32 = 0.55;
/// Seconds after the last push until the pool is flat again.
const LIVE: f32 = 7.0;

pub struct Ripples {
    grid: Grid,
    dt: f32,
    /// All with a dry row around them, so that every cell has four neighbours.
    height: Vec<f32>,
    speed: Vec<f32>,
    foam: Vec<f32>,
    /// 1 where there is water.
    open: Vec<f32>,
    /// Slope in the first two channels, height, foam.
    pub pixels: Vec<u8>,
    left: f32,
    live: f32,
    pub changed: bool,
}

impl Ripples {
    pub fn new(grid: Grid, dt: f32) -> Ripples {
        let none = || vec![0.0; (grid.nx + 2) * (grid.nz + 2)];
        Ripples {
            dt,
            height: none(),
            speed: none(),
            foam: none(),
            open: none(),
            pixels: [127, 127, 127, 0].repeat(grid.nx * grid.nz),
            left: 0.0,
            live: 0.0,
            changed: true,
            grid,
        }
    }

    fn row(&self, z: usize) -> usize {
        (z + 1) * (self.grid.nx + 2) + 1
    }

    /// Where walls stand in the water now.
    pub fn walls(&mut self, solid: &[bool]) {
        let nx = self.grid.nx;
        for (z, walls) in solid.chunks_exact(nx).enumerate() {
            let row = self.row(z);
            for (x, wall) in walls.iter().enumerate() {
                let i = row + x;
                self.open[i] = f32::from(u8::from(!wall));
                if *wall {
                    (self.height[i], self.speed[i], self.foam[i]) = (0.0, 0.0, 0.0);
                }
            }
        }
    }

    /// Pushes a disc of the surface, `kick` metres a second in its middle (below 0 is down), and
    /// leaves foam of 0 to 1 behind.
    pub fn push(&mut self, [x, z]: [f32; 2], radius: f32, kick: f32, foam: f32) {
        let g = &self.grid;
        let (cx, cz) = ((x - g.from[0]) / g.cell - 0.5, (z - g.from[1]) / g.cell - 0.5);
        let r = (radius / g.cell).max(1.0);
        let span =
            |c: f32, n: usize| (c - r).ceil().max(0.0) as usize..((c + r).floor() + 1.0).clamp(0.0, n as f32) as usize;
        for iz in span(cz, g.nz) {
            let row = self.row(iz);
            for ix in span(cx, self.grid.nx) {
                let i = row + ix;
                let q = 1.0 - ((ix as f32 - cx).powi(2) + (iz as f32 - cz).powi(2)) / (r * r);
                if q > 0.0 && self.open[i] > 0.0 {
                    self.speed[i] += kick * q * q;
                    self.foam[i] = (self.foam[i] + foam * q).min(1.0);
                }
            }
        }
        self.live = LIVE;
    }

    pub fn step(&mut self, dt: f32) {
        self.left = (self.left + dt).min(self.dt * 3.0);
        let mut ran = false;
        while self.left >= self.dt {
            self.left -= self.dt;
            if self.live > 0.0 {
                self.live -= self.dt;
                self.tick();
                ran = true;
            }
        }
        if ran {
            self.draw();
        }
    }

    fn tick(&mut self) {
        if self.live <= 0.0 {
            for all in [&mut self.height, &mut self.speed, &mut self.foam] {
                all.fill(0.0);
            }
            return;
        }
        let (nx, wide) = (self.grid.nx, self.grid.nx + 2);
        let k = SPEED * SPEED / (self.grid.cell * self.grid.cell) * self.dt;
        let (damp, fade) = ((-DAMP * self.dt).exp(), (-FOAM_FADE * self.dt).exp());
        for z in 0..self.grid.nz {
            let row = self.row(z);
            let at = |from: usize| (&self.height[from..from + nx], &self.open[from..from + nx]);
            let (here, left, right, up, down) = (at(row), at(row - 1), at(row + 1), at(row - wide), at(row + wide));
            for (x, v) in self.speed[row..row + nx].iter_mut().enumerate() {
                let c = here.0[x];
                let from = |n: (&[f32], &[f32])| n.1[x] * (n.0[x] - c);
                *v = (*v + (from(left) + from(right) + from(up) + from(down)) * k) * damp * here.1[x];
            }
        }
        for (h, v) in self.height.iter_mut().zip(&self.speed) {
            *h = (*h + v * self.dt) * 0.9992;
        }
        self.foam.iter_mut().for_each(|f| *f *= fade);
    }

    fn draw(&mut self) {
        let (nx, wide) = (self.grid.nx, self.grid.nx + 2);
        let (steep, high) = (127.0 / SLOPE / (2.0 * self.grid.cell), 127.0 / HEIGHT);
        for z in 0..self.grid.nz {
            let row = self.row(z);
            let at = |from: usize| (&self.height[from..from + nx], &self.open[from..from + nx]);
            let (left, right, up, down) = (at(row - 1), at(row + 1), at(row - wide), at(row + wide));
            let (here, foam) = (&self.height[row..row + nx], &self.foam[row..row + nx]);
            let to = &mut self.pixels[z * nx * 4..(z + 1) * nx * 4];
            for (x, texel) in to.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let c = here[x];
                let from = |n: (&[f32], &[f32])| n.1[x] * (n.0[x] - c);
                texel[0] = (127.5 + (from(right) - from(left)) * steep) as u8;
                texel[1] = (127.5 + (from(down) - from(up)) * steep) as u8;
                texel[2] = (127.5 + c * high) as u8;
                texel[3] = (foam[x] * 255.0) as u8;
            }
        }
        self.changed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_push_runs_out_to_the_wall_and_not_through_it_and_ends() {
        let grid = Grid { nx: 40, nz: 24, cell: 0.25, from: [-5.0, -3.0] };
        let mut r = Ripples::new(grid, 1.0 / 60.0);
        // A wall across the pool at x = 2.5 to 3.
        let solid: Vec<bool> = (0..40 * 24).map(|i| (30..32).contains(&(i % 40))).collect();
        r.walls(&solid);
        r.push([0.0, 0.0], 0.8, -6.0, 0.5);
        let at = |r: &Ripples, x: f32| r.pixels[(12 * 40 + ((x + 5.0) / 0.25) as usize) * 4 + 2];
        for _ in 0..40 {
            r.step(1.0 / 60.0);
        }
        let moved = (-20..10).filter(|i| at(&r, *i as f32 * 0.25).abs_diff(127) > 2).count();
        assert!(moved > 8, "only {moved} cells moved");
        for _ in 0..60 {
            r.step(1.0 / 60.0);
        }
        assert!((13..20).all(|i| at(&r, i as f32 * 0.25) == 127), "it went through the wall");
        // The same whatever the frame rate, and flat in the end.
        for _ in 0..(8.0 * 240.0) as usize {
            r.step(1.0 / 240.0);
        }
        assert!(r.pixels.as_chunks::<4>().0.iter().all(|p| *p == [127, 127, 127, 0]));
    }
}
