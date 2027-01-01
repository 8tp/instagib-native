//! The shelf that everything of "Open all" ends up on, one after another.

use std::f32::consts::PI;

use aim_ui::draw::Painter;
use aim_ui::prelude::*;
use ig_items::Slot;

use super::card::{in_air, on_card, shelf_size};
use super::deck::Card;
use super::eye::{V3, View, add, foot, mix};
use super::plan::{FLIES, Got, every};
use super::ring::{Ring, place_in_ring};
use super::solid::{solid, turn};
use super::spring::{back, in_out, lerp, part};

/// Its middle.
const MID: f32 = 1.05;
const WOOD: Color = Color::hex(0xE9DCCB);

/// One thing of it.
pub struct Stood {
    pub card: Card,
    /// Where it comes from on the ring, and its place on the shelf.
    pub ring: i32,
    pub spot: V3,
    at: V3,
    size: f32,
    roll: f32,
    /// It has left the ring, and it stands.
    pub out: bool,
    pub stands: bool,
}

pub struct Rack {
    gap: f32,
    pub all: Vec<Stood>,
}

impl Rack {
    pub fn of(got: &[Got]) -> Rack {
        let n = got.len();
        let gap = 0.8_f32.min(4.1 / n.max(1) as f32);
        let all = got.iter().enumerate().map(|(i, g)| {
            let spot = [MID + (i as f32 - (n as f32 - 1.0) / 2.0) * gap, 0.75, 18.72];
            let (ring, size) = (place_in_ring(i, n), on_card());
            Stood { card: g.card, ring, spot, at: spot, size, roll: 0.0, out: false, stands: false }
        });
        Rack { gap, all: all.collect() }
    }

    /// Where each is at `t`. The first leaves the ring at `free`.
    pub fn tween(&mut self, t: f32, free: f32) {
        let (n, gap) = (self.all.len(), self.gap);
        for (i, s) in self.all.iter_mut().enumerate() {
            let k = part(t, free + i as f32 * every(n), FLIES);
            let (from, full) = (Ring::mark(s.ring), shelf_size(s.card, gap));
            let high = gap * 0.42 * if matches!(s.card.slot, Slot::Intro | Slot::Parting) { 0.616 } else { 1.0 };
            let up = (k * PI).sin();
            s.at = add(mix(from, add(s.spot, [0.0, high, 0.0]), in_out(k)), [0.0, up * 0.3, 0.0]);
            (s.size, s.roll) = (lerp(on_card(), full, k), up * -0.3);
        }
    }

    /// `t`: since it began to come up.
    pub fn show(&self, p: &mut Painter, view: &View, t: f32) {
        let y = -1.4 * (1.0 - back(part(t, 0.0, 0.4)));
        let straight = turn([0.0; 3]);
        let board = [(self.gap * self.all.len() as f32 + 0.24) / 2.0, 0.035, 0.31];
        solid(p, view, [MID, 0.62 + y, 18.7], &straight, board, WOOD);
        for s in self.all.iter().filter(|s| s.stands) {
            let at = [s.spot[0], 0.69 + y, s.spot[2]];
            solid(p, view, at, &straight, [self.gap * 0.43, 0.04, 0.25], foot(s.card.tier));
        }
        for s in self.all.iter().filter(|s| s.out) {
            in_air(p, view, s.card, s.at, s.size, s.roll, 1.0);
        }
    }
}
