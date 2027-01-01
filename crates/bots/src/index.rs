//! The boxes of a map in a grid, so that a question about one spot looks at the handful near it. The
//! floor and the lid are not in it: they are the lowest and the highest a body can be.

use ig_sim::maths::hypot3;
use ig_sim::{Aabb, Arena, Vec3, ray_box};

/// Metres.
const CELL: f64 = 4.0;

#[derive(Clone, Debug)]
pub struct BoxIndex {
    pub floor_y: f64,
    pub ceil_y: f64,
    x0: f64,
    z0: f64,
    nx: i64,
    nz: i64,
    /// Where the boxes of each cell begin in `boxes`, and where the last ones end.
    first: Vec<u32>,
    /// Cell after cell, a box again in each one it reaches into. The web keeps numbers here and
    /// marks those it has already looked at; a second look at the same box only costs time, and none
    /// of the answers below depends on it.
    boxes: Vec<Aabb>,
}

impl BoxIndex {
    pub fn new(arena: &Arena) -> BoxIndex {
        let [x0, _, z0, x1, y1, z1] = arena.bounds;
        let cells = |from: f64, to: f64| (((to - from) / CELL).ceil() as i64).max(1);
        let mut index = BoxIndex {
            floor_y: arena.boxes.first().map_or(0.0, |b| b.max[1]),
            ceil_y: arena.boxes.get(1).map_or(y1, |b| b.min[1]),
            x0,
            z0,
            nx: cells(x0, x1),
            nz: cells(z0, z1),
            first: Vec::new(),
            boxes: Vec::new(),
        };
        let solid = arena.boxes.get(2..).unwrap_or_default();
        let mut cells: Vec<Vec<Aabb>> = vec![Vec::new(); (index.nx * index.nz) as usize];
        for b in solid {
            index.cells(b.min[0], b.min[2], b.max[0], b.max[2], |cell| {
                cells[cell].push(*b);
                false
            });
        }
        index.first.push(0);
        for cell in cells {
            index.boxes.extend(cell);
            index.first.push(index.boxes.len() as u32);
        }
        index
    }

    fn span(lo: f64, hi: f64, from: f64, n: i64) -> (i64, i64) {
        let cell = |v: f64| (((v - from) / CELL).floor() as i64).clamp(0, n - 1);
        (cell(lo), cell(hi))
    }

    /// Every cell a rectangle touches, until `found` says so.
    fn cells(&self, x0: f64, z0: f64, x1: f64, z1: f64, mut found: impl FnMut(usize) -> bool) -> bool {
        let (ax, bx) = BoxIndex::span(x0, x1, self.x0, self.nx);
        let (az, bz) = BoxIndex::span(z0, z1, self.z0, self.nz);
        (az..=bz).any(|cz| (ax..=bx).any(|cx| found((cz * self.nx + cx) as usize)))
    }

    fn of(&self, cell: usize) -> &[Aabb] {
        &self.boxes[self.first[cell] as usize..self.first[cell + 1] as usize]
    }

    /// Whether a body standing there touches nothing solid: its feet at `y`, `r` wide to each side
    /// and `h` high.
    pub fn capsule_free(&self, x: f64, y: f64, z: f64, r: f64, h: f64) -> bool {
        if y < self.floor_y - 1e-3 || y + h > self.ceil_y {
            return false;
        }
        let (x0, x1, z0, z1, y1) = (x - r, x + r, z - r, z + r, y + h);
        !self.cells(x0, z0, x1, z1, |cell| {
            self.of(cell).iter().any(|b| {
                x0 < b.max[0] && x1 > b.min[0] && z0 < b.max[2] && z1 > b.min[2] && y < b.max[1] && y1 > b.min[1]
            })
        })
    }

    /// The highest floor at or below `y` under a point, which may hang over the edge by `r`.
    pub fn ground_below(&self, x: f64, z: f64, y: f64, r: f64) -> f64 {
        let mut best = self.floor_y;
        self.cells(x - r, z - r, x + r, z + r, |cell| {
            for b in self.of(cell) {
                let beside = x + r < b.min[0] || x - r > b.max[0] || z + r < b.min[2] || z - r > b.max[2];
                if !beside && b.max[1] <= y + 0.02 && b.max[1] > best {
                    best = b.max[1];
                }
            }
            false
        });
        best
    }

    /// Nothing solid between two points. The last `end_pad` metres do not count, so that whoever
    /// stands against a wall is not hidden by it.
    pub fn segment_clear(&self, a: Vec3, b: Vec3, end_pad: f64) -> bool {
        let lo = self.floor_y - 1e-3;
        if a[1] < lo || b[1] < lo || a[1] > self.ceil_y || b[1] > self.ceil_y {
            return false;
        }
        let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let len = hypot3(dx, dy, dz);
        if len < 1e-4 {
            return true;
        }
        let dir = [dx / len, dy / len, dz / len];
        let limit = len - end_pad;
        // From cell to cell along the line. `tm`: how far along it the next border is, 0 to 1.
        let cell = |v: f64, from: f64| ((v - from) / CELL).floor() as i64;
        let (mut cx, mut cz) = (cell(a[0], self.x0), cell(a[2], self.z0));
        let (ex, ez) = (cell(b[0], self.x0), cell(b[2], self.z0));
        let (sx, sz) = (if dx > 0.0 { 1 } else { -1 }, if dz > 0.0 { 1 } else { -1 });
        let step = |d: f64| if d.abs() > 1e-9 { CELL / d.abs() } else { f64::INFINITY };
        let (tdx, tdz) = (step(dx), step(dz));
        let border = |c: i64, s: i64, d: f64, from: f64, at: f64| {
            if d.abs() > 1e-9 { ((c + i64::from(s > 0)) as f64 * CELL + from - at) / d } else { f64::INFINITY }
        };
        let (mut tmx, mut tmz) = (border(cx, sx, dx, self.x0, a[0]), border(cz, sz, dz, self.z0, a[2]));
        for _ in 0..4096 {
            if (0..self.nx).contains(&cx) && (0..self.nz).contains(&cz) {
                let here = self.of((cz * self.nx + cx) as usize);
                if here.iter().any(|b| ray_box(a, dir, b).is_some_and(|t| t < limit)) {
                    return false;
                }
            }
            if cx == ex && cz == ez {
                break;
            }
            if tmx < tmz {
                if tmx > 1.0 {
                    break;
                }
                cx += sx;
                tmx += tdx;
            } else {
                if tmz > 1.0 {
                    break;
                }
                cz += sz;
                tmz += tdz;
            }
        }
        true
    }
}
