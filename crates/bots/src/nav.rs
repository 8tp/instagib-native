//! `src/game/bot-nav.ts`: where one can stand on a map and how one gets from there to the next spot.
//! [`Nav::new`] makes it from the boxes (`build.rs`); this is what it is and what one asks it.

use ig_sim::constants::AIR_JUMPS;
use ig_sim::maths::{hypot, max};
use ig_sim::{Arena, Vec3};

use crate::index::BoxIndex;
use crate::{EYE, HEIGHT, RADIUS};

/// How one gets along a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Kind {
    Walk,
    Jump,
    /// With the jump in the air on top.
    Double,
    Boost,
    Drop,
    /// Through a door that lets one out elsewhere.
    Door,
}

/// What going that way costs on top of its length, in metres, by [`Kind`].
pub(crate) const PENALTY: [f64; 6] = [0.0, 0.8, 2.0, 4.0, 0.4, 0.0];
/// Metres of ground a cell of the grid over the nodes covers.
pub(crate) const CELL: f64 = 2.0;
/// A body a hand lower than it is: what has to fit everywhere.
pub(crate) const STAND: f64 = HEIGHT - 0.05;
pub(crate) const EYE_UP: f64 = EYE;
const _: () = assert!(AIR_JUMPS == 1, "a double jump is one jump in the air");

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub to: u32,
    pub kind: Kind,
    pub cost: f64,
}

/// A spot to stand on.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub at: Vec3,
    /// One gets there from the spawns and back again, so nobody is stranded there.
    pub core: bool,
    /// The share of the map it sees, 0 to 1, from a few looks.
    pub vis: f64,
}

/// A way through a door: from a node to a node, and the spot in the doorway to walk at.
#[derive(Clone, Copy, Debug)]
pub struct DoorLink {
    pub from: u32,
    pub to: u32,
    pub aim: Vec3,
}

/// Nothing in it changes once it is made, and it is `Send` and `Sync`: make it on another thread, and
/// let every bot of the match look at the one.
#[derive(Clone, Debug)]
pub struct Nav {
    pub index: BoxIndex,
    pub nodes: Vec<Node>,
    /// The nodes of the core, and the same ones with the best ground first: a wide view, and high up.
    pub core: Vec<u32>,
    pub power: Vec<u32>,
    /// The node at each spawn of the map, if one is near.
    pub spawn_nodes: Vec<Option<u32>>,
    pub doors: Vec<DoorLink>,
    pub(crate) first: Vec<u32>,
    pub(crate) links: Vec<Link>,
    pub(crate) grid: Grid,
}

const _: fn() = || {
    fn shared<T: Send + Sync>() {}
    shared::<Nav>();
};

impl Nav {
    pub fn links(&self, node: u32) -> &[Link] {
        &self.links[self.first[node as usize] as usize..self.first[node as usize + 1] as usize]
    }

    pub fn at(&self, node: u32) -> Vec3 {
        self.nodes[node as usize].at
    }

    pub fn kind(&self, from: u32, to: u32) -> Kind {
        self.links(from).iter().find(|l| l.to == to).map_or(Kind::Walk, |l| l.kind)
    }

    /// The node a body at `p` stands on or beside, within `reach`. One above its feet costs dearly:
    /// nobody stands on a ledge over their head.
    pub fn nearest(&self, p: Vec3, reach: f64, core_only: bool) -> Option<u32> {
        self.grid.nearest(&self.nodes, p, reach, core_only)
    }

    /// Every node within `r` on the level, into `out`.
    pub fn near(&self, x: f64, z: f64, r: f64, out: &mut Vec<u32>) {
        out.clear();
        self.grid.around(x, z, r, |i| {
            let [nx, _, nz] = self.at(i);
            if (nx - x) * (nx - x) + (nz - z) * (nz - z) <= r * r {
                out.push(i);
            }
        });
    }

    /// Whether a body at `a` can walk to `b` in a straight line: on one level, with room, and ground
    /// under every step.
    pub fn walkable(&self, a: Vec3, b: Vec3) -> bool {
        if (a[1] - b[1]).abs() > 0.08 {
            return false;
        }
        let len = hypot(b[0] - a[0], b[2] - a[2]);
        let n = max(1.0, (len / 0.5).ceil());
        let mut s = 1.0;
        while s <= n {
            let t = s / n;
            let (x, z) = (a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t);
            if !self.index.capsule_free(x, b[1] + 0.02, z, RADIUS * 0.9, STAND)
                || (self.index.ground_below(x, z, b[1] + 0.05, RADIUS * 0.5) - b[1]).abs() > 0.08
            {
                return false;
            }
            s += 1.0;
        }
        true
    }

    /// The web's `buildNav`, whole. It takes a few milliseconds on most maps (`lib.rs` says how many),
    /// so a map's is made while the map is loaded and not in a frame.
    pub fn new(arena: &Arena) -> Nav {
        crate::build::build(arena)
    }
}

/// The nodes by the ground they stand on. The web has a `Map` from a cell to a list; each list is in
/// the order of the nodes, and so is each cell here.
#[derive(Clone, Debug, Default)]
pub(crate) struct Grid {
    x0: i64,
    z0: i64,
    nx: i64,
    nz: i64,
    first: Vec<u32>,
    nodes: Vec<u32>,
}

pub(crate) fn cell(v: f64) -> i64 {
    (v / CELL).floor() as i64
}

impl Grid {
    pub fn new(nodes: &[Node]) -> Grid {
        let over = |a: usize| {
            let cells = || nodes.iter().map(|n| cell(n.at[a]));
            (cells().min().unwrap_or(0), cells().max().unwrap_or(0))
        };
        let ((x0, x1), (z0, z1)) = (over(0), over(2));
        let (nx, nz) = (x1 - x0 + 1, z1 - z0 + 1);
        let mut cells: Vec<Vec<u32>> = vec![Vec::new(); (nx * nz) as usize];
        for (i, n) in nodes.iter().enumerate() {
            cells[((cell(n.at[2]) - z0) * nx + cell(n.at[0]) - x0) as usize].push(i as u32);
        }
        let mut grid = Grid { x0, z0, nx, nz, first: vec![0], nodes: Vec::with_capacity(nodes.len()) };
        for list in cells {
            grid.nodes.extend(list);
            grid.first.push(grid.nodes.len() as u32);
        }
        grid
    }

    /// Every node in the cells around a point, row by row as the web goes through them: of two that are
    /// equally good the first one is taken.
    pub fn around(&self, x: f64, z: f64, r: f64, mut each: impl FnMut(u32)) {
        let span = (r / CELL).ceil() as i64;
        let (cx, cz) = (cell(x) - self.x0, cell(z) - self.z0);
        for z in (cz - span).max(0)..=(cz + span).min(self.nz - 1) {
            for x in (cx - span).max(0)..=(cx + span).min(self.nx - 1) {
                let at = (z * self.nx + x) as usize;
                self.nodes[self.first[at] as usize..self.first[at + 1] as usize].iter().for_each(|i| each(*i));
            }
        }
    }

    pub fn nearest(&self, nodes: &[Node], p: Vec3, reach: f64, core_only: bool) -> Option<u32> {
        let (mut best, mut least) = (None, f64::INFINITY);
        self.around(p[0], p[2], reach, |i| {
            let n = &nodes[i as usize];
            if core_only && !n.core {
                return;
            }
            let h2 = (n.at[0] - p[0]) * (n.at[0] - p[0]) + (n.at[2] - p[2]) * (n.at[2] - p[2]);
            if h2 > reach * reach {
                return;
            }
            let dy = n.at[1] - p[1];
            let mut s = h2 + dy * dy * 4.0;
            if dy > 0.8 {
                s += 60.0 + dy * 10.0;
            }
            if !n.core {
                s += 6.0;
            }
            if s < least {
                (best, least) = (Some(i), s);
            }
        });
        best
    }
}
