//! `buildNav` of `src/game/bot-nav.ts`: spots to stand on every two metres of floor and on every box
//! one can stand on, and the links between them by the rules of movement.

use ig_sim::doors::{DEPTH, Door, SILL, door_at};
use ig_sim::maths::{hypot, hypot3, max, min, round};
use ig_sim::{Aabb, Arena};

use crate::RADIUS;
use crate::index::BoxIndex;
use crate::nav::{CELL, DoorLink, EYE_UP, Grid, Kind, Link, Nav, Node, PENALTY, STAND};

// A little under what a body can do, so that bots make every link they plan: a jump rises 1.62 m,
// twice that with the one in the air, and a boost about 6.4 m and the one in the air.
const JUMP_RISE: f64 = 1.45;
const DOUBLE_RISE: f64 = 3.0;
const BOOST_RISE: f64 = 6.6;
const MAX_DROP: f64 = 16.0;
/// How far along the ground each kind of link goes, by [`Kind`].
const REACH: [f64; 6] = [2.95, 3.0, 3.4, 4.6, 3.0, 0.0];
/// Metres between two spots.
const SPACING: f64 = 2.0;
/// Where else to try when a spot is no good: a narrow way the lattice misses by a little.
const NUDGE: [[f64; 2]; 5] = [[0.0, 0.0], [0.6, 0.0], [-0.6, 0.0], [0.0, 0.6], [0.0, -0.6]];
/// How many looks say what a spot sees of the map.
const LOOKS: usize = 20;

struct Ground<'a> {
    arena: &'a Arena,
    index: BoxIndex,
    nodes: Vec<Node>,
    links: Vec<Vec<Link>>,
}

pub(crate) fn build(arena: &Arena) -> Nav {
    let mut g = Ground { arena, index: BoxIndex::new(arena), nodes: Vec::new(), links: Vec::new() };
    g.floor();
    g.tops();
    let doors = g.doors();
    let flights = g.flights();
    g.links = vec![Vec::new(); g.nodes.len()];
    for d in &doors {
        g.links[d.from as usize].push(Link { to: d.to, kind: Kind::Door, cost: 2.2 });
    }
    for [a, b] in flights {
        g.link(a, b, Kind::Walk);
        g.link(b, a, Kind::Walk);
    }
    let grid = Grid::new(&g.nodes);
    for a in 0..g.nodes.len() as u32 {
        g.reach(a, &grid);
    }

    let (mut first, mut links) = (vec![0], Vec::new());
    for of in &g.links {
        links.extend_from_slice(of);
        first.push(links.len() as u32);
    }
    let Ground { index, nodes, .. } = g;
    let mut nav =
        Nav { index, nodes, core: Vec::new(), power: Vec::new(), spawn_nodes: Vec::new(), doors, first, links, grid };
    // (Nothing is known of the core yet, which makes every node cost the same bit more.)
    nav.spawn_nodes = arena.spawns.iter().map(|s| nav.nearest(*s, 4.0, false)).collect();
    core(&mut nav);
    views(&mut nav);
    nav
}

impl Ground<'_> {
    fn add(&mut self, x: f64, y: f64, z: f64) -> u32 {
        self.nodes.push(Node { at: [x, y, z], core: false, vis: 0.0 });
        self.nodes.len() as u32 - 1
    }

    /// A node on the floor at height `top` near there, if a body fits. `on`: the box it has to be on.
    fn place(&mut self, x: f64, z: f64, top: f64, on: Option<&Aabb>) {
        for [ox, oz] in NUDGE {
            let (px, pz) = (x + ox, z + oz);
            if on.is_some_and(|b| px < b.min[0] || px > b.max[0] || pz < b.min[2] || pz > b.max[2]) {
                continue;
            }
            if self.index.capsule_free(px, top + 0.02, pz, RADIUS, STAND)
                && (self.index.ground_below(px, pz, top + 0.05, 0.0) - top).abs() <= 0.03
                // Nobody stands in a doorway that lets one out elsewhere.
                && door_at(&self.arena.ways, [px, top + 0.05, pz]).is_none()
            {
                self.add(px, top, pz);
                return;
            }
        }
    }

    fn floor(&mut self) {
        let [x0, _, z0, x1, _, z1] = self.arena.bounds;
        let (fx0, fx1) = (((x0 + 1.0) / SPACING).ceil() as i64, ((x1 - 1.0) / SPACING).floor() as i64);
        let (fz0, fz1) = (((z0 + 1.0) / SPACING).ceil() as i64, ((z1 - 1.0) / SPACING).floor() as i64);
        for iz in fz0..fz1 {
            for ix in fx0..fx1 {
                self.place((ix as f64 + 0.5) * SPACING, (iz as f64 + 0.5) * SPACING, self.index.floor_y, None);
            }
        }
    }

    fn tops(&mut self) {
        let arena = self.arena;
        for b in arena.boxes.iter().skip(2) {
            let narrow = b.max[0] - b.min[0] < 0.9 || b.max[2] - b.min[2] < 0.9;
            if narrow || b.max[1] + STAND > self.index.ceil_y - 0.05 || is_rim(arena, b) {
                continue;
            }
            for z in samples(b.min[2], b.max[2]) {
                for x in samples(b.min[0], b.max[0]) {
                    self.place(x, z, b.max[1], Some(b));
                }
            }
        }
    }

    /// One spot in front of each door, on the way in and on the way out.
    fn doors(&mut self) -> Vec<DoorLink> {
        let arena = self.arena;
        let all = arena.ways.iter().map(|w| {
            let [nx, nz] = w.from.out;
            let inside = SILL + 0.7;
            debug_assert!(inside < DEPTH);
            let [x, y, z] = w.from.at;
            let (from, to) = (self.before(&w.from), self.before(&w.to));
            DoorLink { from, to, aim: [x - nx * inside, y, z - nz * inside] }
        });
        all.collect()
    }

    fn before(&mut self, d: &Door) -> u32 {
        let ([x, y, z], [nx, nz]) = (d.at, d.out);
        let here =
            |q: &Node| (q.at[0] - x - nx * 1.1).abs() < 0.01 && (q.at[2] - z - nz * 1.1).abs() < 0.01 && q.at[1] == y;
        match self.nodes.iter().position(here) {
            Some(i) => i as u32,
            None => self.add(x + nx * 1.1, y, z + nz * 1.1),
        }
    }

    /// Stairs whose treads are too short to stand on: a line of spots, each a walk from the next.
    fn flights(&mut self) -> Vec<[u32; 2]> {
        let (arena, mut pairs) = (self.arena, Vec::new());
        for line in &arena.stairs {
            let ids: Vec<u32> = line.iter().map(|[x, y, z]| self.add(*x, *y, *z)).collect();
            pairs.extend(ids.windows(2).map(|w| [w[0], w[1]]));
        }
        pairs
    }

    fn link(&mut self, a: u32, c: u32, kind: Kind) {
        let (p, q) = (self.nodes[a as usize].at, self.nodes[c as usize].at);
        let cost = hypot3(q[0] - p[0], q[1] - p[1], q[2] - p[2]) + PENALTY[kind as usize];
        self.links[a as usize].push(Link { to: c, kind, cost });
    }

    /// Whether a body `h` high gets across from one spot to the other at height `y`, and has the floor
    /// `need` under it all the way, where one is asked for.
    fn sweep(&self, [ax, _, az]: [f64; 3], [bx, _, bz]: [f64; 3], y: f64, h: f64, need: Option<f64>) -> bool {
        let n = max(1.0, (hypot(bx - ax, bz - az) / 0.4).ceil());
        let mut s = 1.0;
        while s <= n {
            let t = s / n;
            let (x, z) = (ax + (bx - ax) * t, az + (bz - az) * t);
            if !self.index.capsule_free(x, y, z, RADIUS * 0.9, h) {
                return false;
            }
            if need.is_some_and(|need| (self.index.ground_below(x, z, need + 0.05, RADIUS * 0.5) - need).abs() > 0.06) {
                return false;
            }
            s += 1.0;
        }
        true
    }

    /// Every way on from one node.
    fn reach(&mut self, a: u32, grid: &Grid) {
        let p = self.nodes[a as usize].at;
        grid.around(p[0], p[2], REACH[Kind::Boost as usize], |c| {
            if c != a
                && let Some(kind) = self.kind(p, self.nodes[c as usize].at)
            {
                self.link(a, c, kind);
            }
        });
    }

    fn kind(&self, a: [f64; 3], c: [f64; 3]) -> Option<Kind> {
        let dh = hypot(c[0] - a[0], c[2] - a[2]);
        let dy = c[1] - a[1];
        let within = |kind: Kind| dh <= REACH[kind as usize];
        if dh < 0.3 && dy.abs() < 0.3 {
            return None;
        }
        if dy.abs() <= 0.06 {
            if !within(Kind::Walk) {
                return None;
            }
            if self.sweep(a, c, a[1] + 0.02, STAND, Some(a[1])) {
                return Some(Kind::Walk);
            }
            // A flat gap, and room above it for the jump.
            return self.sweep(a, c, a[1] + 0.02, STAND + 1.2, None).then_some(Kind::Jump);
        }
        if dy > 0.0 {
            let kind = match dy {
                _ if dy <= JUMP_RISE => Kind::Jump,
                _ if dy <= DOUBLE_RISE => Kind::Double,
                _ if dy <= BOOST_RISE => Kind::Boost,
                _ => return None,
            };
            // Room to rise where one takes off, then to cross over at the height of the landing.
            let clear = within(kind)
                && self.index.capsule_free(a[0], a[1] + 0.02, a[2], RADIUS * 0.9, dy + STAND + 0.3)
                && self.sweep(a, c, c[1] + 0.05, STAND, None);
            return clear.then_some(kind);
        }
        // Off the edge at this height, then clear down to the landing.
        let clear = -dy <= MAX_DROP
            && within(Kind::Drop)
            && self.sweep(a, c, a[1] + 0.02, STAND, None)
            && self.index.capsule_free(c[0], c[1] + 0.02, c[2], RADIUS * 0.9, -dy + STAND);
        clear.then_some(Kind::Drop)
    }
}

/// Spots across a box about `SPACING` apart, a little in from its edges.
fn samples(lo: f64, hi: f64) -> impl Iterator<Item = f64> {
    let w = hi - lo;
    let inset = min(0.5, w / 2.0);
    let span = w - inset * 2.0;
    let n = max(1.0, round(span / SPACING) + 1.0);
    let at = move |i: f64| if n == 1.0 { (lo + hi) / 2.0 } else { lo + inset + (span * i) / (n - 1.0) };
    (0..n as u32).map(move |i| at(f64::from(i)))
}

/// A wall around the map, and no place to be.
fn is_rim(arena: &Arena, b: &Aabb) -> bool {
    const E: f64 = 1e-3;
    let [x0, _, z0, x1, _, z1] = arena.bounds;
    b.max[1] - b.min[1] >= 4.0 && (b.min[0] <= x0 + E || b.max[0] >= x1 - E || b.min[2] <= z0 + E || b.max[2] >= z1 - E)
}

/// The nodes one reaches from the spawns and gets back from.
fn core(nav: &mut Nav) {
    let n = nav.nodes.len();
    let mut back = vec![Vec::new(); n];
    for a in 0..n as u32 {
        nav.links(a).iter().for_each(|l| back[l.to as usize].push(a));
    }
    let seeds: Vec<u32> = nav.spawn_nodes.iter().flatten().copied().collect();
    type Each<'a> = &'a mut dyn FnMut(u32);
    let flood = |next: &dyn Fn(u32, Each)| {
        let (mut mark, mut stack) = (vec![false; n], seeds.clone());
        seeds.iter().for_each(|s| mark[*s as usize] = true);
        while let Some(i) = stack.pop() {
            next(i, &mut |j| {
                if !std::mem::replace(&mut mark[j as usize], true) {
                    stack.push(j);
                }
            });
        }
        mark
    };
    let to = flood(&|i, each| nav.links(i).iter().for_each(|l| each(l.to)));
    let from = flood(&|i, each| back[i as usize].iter().for_each(|j| each(*j)));
    for (i, node) in nav.nodes.iter_mut().enumerate() {
        node.core = to[i] && from[i];
    }
    nav.core = (0..n as u32).filter(|i| nav.nodes[*i as usize].core).collect();
}

/// What each node of the core sees of the others, and the best of them in order.
fn views(nav: &mut Nav) {
    let core = &nav.core;
    // The web's own dice for this, from the number of nodes: the same map, the same views.
    let mut roll = mulberry32(0x1b07 + nav.nodes.len() as u32);
    if core.len() > 1 {
        for id in core {
            let [x, y, z] = nav.at(*id);
            let eye = [x, y + EYE_UP, z];
            let mut seen = 0;
            for _ in 0..LOOKS {
                let other = nav.at(core[(roll() * core.len() as f64) as usize]);
                let to = [other[0], other[1] + 1.1, other[2]];
                let far = hypot(to[0] - eye[0], to[2] - eye[2]) > 70.0;
                seen += u32::from(!far && nav.index.segment_clear(eye, to, 0.0));
            }
            nav.nodes[*id as usize].vis = f64::from(seen) / LOOKS as f64;
        }
    }
    let floor = nav.index.floor_y;
    let power = |id: &u32| {
        let n = &nav.nodes[*id as usize];
        n.vis + min(1.0, (n.at[1] - floor) / 8.0) * 0.35
    };
    nav.power = nav.core.clone();
    // Stable, as JavaScript's.
    nav.power.sort_by(|p, q| power(q).total_cmp(&power(p)));
}

fn mulberry32(mut a: u32) -> impl FnMut() -> f64 {
    move || {
        a = a.wrapping_add(0x6d2b_79f5);
        let mut t = (a ^ a >> 15).wrapping_mul(a | 1);
        t ^= t.wrapping_add((t ^ t >> 7).wrapping_mul(t | 61));
        f64::from(t ^ t >> 14) / 4_294_967_296.0
    }
}

const _: () = assert!(CELL == SPACING);
