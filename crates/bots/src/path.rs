//! `findPath` of `src/game/bot-nav.ts`: the cheapest way from one node to another (A*).

use ig_sim::Vec3;
use ig_sim::maths::{hypot3, min};

use crate::nav::{Nav, PENALTY};

/// What a way may cost, for one bot.
#[derive(Clone, Copy)]
pub struct Taste<'a> {
    /// How dear the extra of each kind of link is, a weak bot walks around rather than boosts. The
    /// web's table ends before the doors, whose extra is nothing anyway.
    pub kind_cost: &'a [f64; 5],
    /// Links it has just failed on, and until when it holds that against them.
    pub banned: &'a [((u32, u32), f64)],
    /// It gives up after looking at so many nodes.
    pub most: usize,
}

impl Taste<'_> {
    /// Everything costs what it costs.
    pub const PLAIN: Taste<'static> = Taste { kind_cost: &[1.0; 5], banned: &[], most: MOST };
}

pub const MOST: usize = 8000;

/// The room one search needs, kept from one to the next. The web has one per map; here each bot has
/// its own, so the map's graph can be shared between threads.
#[derive(Clone, Debug, Default)]
pub struct Search {
    /// The way found last, from the start to the goal.
    pub path: Vec<u32>,
    spot: Vec<Spot>,
    mark: u32,
    heap: Vec<(f64, u32)>,
    /// From each door: where one goes in, and the least it costs from behind it.
    via: Vec<(Vec3, f64)>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Spot {
    cost: f64,
    came: u32,
    /// Numbers of the searches that last saw it and last were done with it.
    seen: u32,
    closed: u32,
}

const NOWHERE: u32 = u32::MAX;

fn apart(a: Vec3, b: Vec3) -> f64 {
    hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}

impl Search {
    /// With room for a way of so many spots.
    pub(crate) fn roomy(way: usize) -> Search {
        Search { path: Vec::with_capacity(way), heap: Vec::with_capacity(8 * way), ..Search::default() }
    }

    /// Whether there is a way. It is in `path` then.
    pub fn find(&mut self, nav: &Nav, start: u32, goal: u32, taste: Taste) -> bool {
        self.path.clear();
        if start == goal {
            self.path.push(start);
            return true;
        }
        if self.spot.len() != nav.nodes.len() || self.mark == u32::MAX {
            self.spot.clear();
            self.spot.resize(nav.nodes.len(), Spot::default());
            self.mark = 0;
        }
        self.mark += 1;
        let mark = self.mark;
        let aim = nav.at(goal);
        // The least it can still cost: the straight line, or through a door, and from there through
        // another, hence the second round. (In place, as the web does it: a door further on sees what
        // this round made of those before it.)
        self.via.clear();
        self.via.extend(nav.doors.iter().map(|d| (nav.at(d.from), apart(nav.at(d.to), aim))));
        for _ in 0..2 {
            for (i, d) in nav.doors.iter().enumerate() {
                for k in 0..self.via.len() {
                    let (at, rest) = self.via[k];
                    self.via[i].1 = min(self.via[i].1, apart(nav.at(d.to), at) + rest);
                }
            }
        }
        self.heap.clear();
        self.spot[start as usize] = Spot { cost: 0.0, came: NOWHERE, seen: mark, closed: 0 };
        let h = self.least(nav, start, aim);
        self.push(h, start);
        let mut looked = 0;
        while let Some(cur) = self.pop() {
            if self.spot[cur as usize].closed == mark {
                continue;
            }
            if cur == goal {
                let mut i = goal;
                while i != NOWHERE {
                    self.path.push(i);
                    i = self.spot[i as usize].came;
                }
                self.path.reverse();
                return true;
            }
            self.spot[cur as usize].closed = mark;
            looked += 1;
            if looked > taste.most {
                return false;
            }
            let so_far = self.spot[cur as usize].cost;
            for l in nav.links(cur) {
                let there = self.spot[l.to as usize];
                if there.closed == mark {
                    continue;
                }
                let mut cost = l.cost;
                let kind = l.kind as usize;
                cost += PENALTY[kind] * (taste.kind_cost.get(kind).unwrap_or(&1.0) - 1.0);
                if taste.banned.iter().any(|(link, _)| *link == (cur, l.to)) {
                    cost += 60.0;
                }
                let cost = so_far + cost;
                if there.seen == mark && cost >= there.cost {
                    continue;
                }
                self.spot[l.to as usize] = Spot { cost, came: cur, seen: mark, ..there };
                let h = self.least(nav, l.to, aim);
                self.push(cost + h, l.to);
            }
        }
        false
    }

    fn least(&self, nav: &Nav, node: u32, aim: Vec3) -> f64 {
        let at = nav.at(node);
        let mut best = apart(at, aim);
        for (door, rest) in &self.via {
            let c = apart(at, *door) + rest;
            if c < best {
                best = c;
            }
        }
        best
    }

    // The web's own heap: which of two equal ones comes out first decides between equal ways.

    fn push(&mut self, f: f64, node: u32) {
        let mut k = self.heap.len();
        self.heap.push((f, node));
        while k > 0 {
            let p = (k - 1) >> 1;
            if self.heap[p].0 <= f {
                break;
            }
            self.heap[k] = self.heap[p];
            k = p;
        }
        self.heap[k] = (f, node);
    }

    fn pop(&mut self) -> Option<u32> {
        let top = self.heap.first()?.1;
        let last = self.heap.pop()?;
        let n = self.heap.len();
        if n > 0 {
            let mut k = 0;
            loop {
                let mut c = k * 2 + 1;
                if c >= n {
                    break;
                }
                if c + 1 < n && self.heap[c + 1].0 < self.heap[c].0 {
                    c += 1;
                }
                if self.heap[c].0 >= last.0 {
                    break;
                }
                self.heap[k] = self.heap[c];
                k = c;
            }
            self.heap[k] = last;
        }
        Some(top)
    }
}
