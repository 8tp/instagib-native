//! The floor round a battle, in squares: where a robot can walk, and how it gets somewhere.

use std::collections::VecDeque;

use ig_sim::{Aabb, Vec3};

use crate::view::flat;

pub const LEVEL: f64 = 0.12;
const CELL: f64 = 0.4;
/// Squares each way: 24 m to every side.
const N: usize = 121;
const BODY: f64 = 0.36;
/// So far round the middle belongs to the two and their cases.
const KEEP: f64 = 2.9;
const NOWHERE: u32 = u32::MAX;

#[derive(Debug)]
pub struct Floor {
    mid: Vec3,
    open: Vec<bool>,
}

impl Floor {
    pub fn new(mid: Vec3, boxes: &[Aabb]) -> Floor {
        let mut new = Floor { mid, open: vec![false; N * N] };
        let y = mid[1];
        for b in boxes.iter().filter(|b| (b.max[1] - y).abs() <= LEVEL) {
            new.fill(b, 0.0, true);
        }
        for b in boxes.iter().filter(|b| b.max[1] > y + 0.3 && b.min[1] < y + 1.8) {
            new.fill(b, BODY, false);
        }
        for c in 0..N * N {
            new.open[c] &= flat(new.at(c), mid) >= KEEP;
        }
        new
    }

    fn corner(&self, axis: usize) -> f64 {
        self.mid[axis] - N as f64 * CELL / 2.0
    }

    fn fill(&mut self, b: &Aabb, by: f64, to: bool) {
        let span = |axis: usize| {
            let from = ((b.min[axis] - by - self.corner(axis)) / CELL - 0.5).ceil().max(0.0) as usize;
            let end = ((b.max[axis] + by - self.corner(axis)) / CELL - 0.5).floor().min(N as f64 - 1.0);
            from..(end + 1.0).max(0.0) as usize
        };
        let (xs, zs) = (span(0), span(2));
        for k in zs {
            for i in xs.clone() {
                self.open[k * N + i] = to;
            }
        }
    }

    fn at(&self, c: usize) -> Vec3 {
        let mid = |n: usize| (n as f64 + 0.5) * CELL;
        [self.corner(0) + mid(c % N), self.mid[1], self.corner(2) + mid(c / N)]
    }

    fn cell(&self, p: Vec3) -> Option<usize> {
        let [i, k] = [0, 2].map(|axis| ((p[axis] - self.corner(axis)) / CELL).floor());
        let inside = |n: f64| n >= 0.0 && n < N as f64;
        (inside(i) && inside(k)).then(|| k as usize * N + i as usize)
    }

    pub fn free(&self, p: Vec3) -> bool {
        self.cell(p).is_some_and(|c| self.open[c])
    }

    pub fn line(&self, a: Vec3, b: Vec3) -> bool {
        let n = (flat(a, b) / 0.15).ceil().max(1.0) as u32;
        (0..=n).all(|i| {
            let t = f64::from(i) / f64::from(n);
            self.free([a[0] + (b[0] - a[0]) * t, 0.0, a[2] + (b[2] - a[2]) * t])
        })
    }

    /// The nearest free place: whoever sits or leans is not on one.
    fn step(&self, p: Vec3) -> Option<usize> {
        let free = (0..N * N).filter(|c| self.open[*c]).map(|c| (c, flat(self.at(c), p)));
        free.filter(|(_, far)| *far < 1.6).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(c, _)| c)
    }

    /// From one place to another, without the start. None: there is no way.
    pub fn way(&self, from: Vec3, to: Vec3) -> Option<VecDeque<Vec3>> {
        if self.line(from, to) {
            return Some([to].into());
        }
        let on = |p: Vec3| if self.free(p) { self.cell(p) } else { self.step(p) };
        let (a, b) = (on(from)?, on(to)?);
        let next = self.back_from(b, a);
        if next[a] == NOWHERE {
            return None;
        }
        let mut steps = vec![self.at(a)];
        let mut c = a;
        while c != b {
            c = next[c] as usize;
            steps.push(self.at(c));
        }
        if self.free(to) {
            steps.push(to);
        }
        // Straight on, as far as one can see.
        let mut out = VecDeque::new();
        let mut here = from;
        if !self.free(from) {
            here = steps[0];
            out.push_back(here);
        }
        let mut i = 0;
        while i < steps.len() {
            let j = (i + 1..steps.len()).rev().find(|j| self.line(here, steps[*j])).unwrap_or(i);
            here = steps[j];
            out.push_back(here);
            i = j + 1;
        }
        if !self.free(to) {
            out.push_back(to);
        }
        Some(out)
    }

    /// For each square the next one on the way to `b`, as far as `a`.
    fn back_from(&self, b: usize, a: usize) -> Vec<u32> {
        const WAYS: [(isize, isize); 8] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        let mut next = vec![NOWHERE; N * N];
        next[b] = b as u32;
        let mut line = VecDeque::from([b]);
        while let Some(c) = line.pop_front() {
            if next[a] != NOWHERE {
                break;
            }
            let (i, k) = (c % N, c / N);
            for (di, dk) in WAYS {
                let (Some(x), Some(z)) = (i.checked_add_signed(di), k.checked_add_signed(dk)) else { continue };
                if x >= N || z >= N {
                    continue;
                }
                let o = z * N + x;
                // Not across a corner.
                let cuts = di != 0 && dk != 0 && !(self.open[k * N + x] && self.open[z * N + i]);
                if !self.open[o] || next[o] != NOWHERE || cuts {
                    continue;
                }
                next[o] = c as u32;
                line.push_back(o);
            }
        }
        next
    }
}
