//! What is to be seen of Drop.

use std::f32::consts::{FRAC_PI_2, PI};

use aim_ui::prelude::*;
use ig_items::count;

use super::fall::Head;
use super::layout::{FLOOR, LAST, MID, PARK, PLANK, gap_x, pin_x, pin_y, pocket_x};
use super::{BIG, Drop, Pose, Truck};
use crate::book::book;
use crate::pen::{Pen, Put, hex, letters, light, rgba};
use crate::spring::{clamp01, ease, lerp};

const ROPE: u32 = 0x2A1838;
/// A pickup's bed: from here down it stands before the head.
const CUT: f32 = 39.0;
/// How far a searchlight reaches.
const BEAM: f32 = 330.0;
/// Points of a curve between two lamps.
const FINE: usize = 4;
/// Strings have at most this many lamps.
const LAMPS: usize = 18;

const TRUCKS: [&str; 7] = ["truck-0", "truck-1", "truck-2", "truck-3", "truck-4", "truck-5", "truck-6"];

impl Drop {
    pub(super) fn paint(&self, g: &mut Painter) {
        if self.near > 0.01 {
            thread_local! {
                static TENT: Path = Path::polygon([
                    vec2(MID, 62.0), vec2(1232.0, 306.0), vec2(1232.0, FLOOR), vec2(208.0, FLOOR), vec2(208.0, 306.0),
                ]);
            }
            TENT.with(|t| g.path(t, Vec2::ZERO, Ink::Fill, rgba(0x140828, self.near * 0.34)));
        }
        for (i, t) in self.trucks.iter().enumerate() {
            self.at_truck(g, i, t, |g, name| self.behind(g, i, t, name));
        }
        self.strings(g);
        self.body(g);
        if self.base.bits.amount >= 0.5 {
            for h in &self.heads {
                for (i, at) in h.trail.iter().enumerate() {
                    let r = 17.0 * self.size() * (0.5 + i as f32 / 12.0);
                    g.glow(0xA4DD2B, at.x, at.y, r, i as f32 / h.trail.len() as f32 * 0.2);
                }
            }
        }
        for h in &self.heads {
            self.head(g, h);
        }
        for (i, t) in self.trucks.iter().enumerate() {
            self.at_truck(g, i, t, |g, name| front(g, t, name));
        }
        self.base.bits.draw(g);
        self.said(g);
        self.won(g);
    }

    fn strings(&self, g: &mut Painter) {
        let n = self.rows;
        let gx = gap_x(n);
        // Two guy lines hold everything.
        for s in [-1.0, 1.0] {
            let to = vec2(MID + s * (n as f32 + 1.9) / 2.0 * gx, LAST + 16.0);
            g.line(vec2(MID + s * 20.0, PLANK + 14.0), to, 2.6, hex(ROPE));
        }
        for (r, (dip, lit)) in self.dip.iter().zip(&self.lit).enumerate() {
            let y = pin_y(n, r);
            let pin = |k: usize| vec2(pin_x(n, r, k), y + dip[k].x * 0.32);
            let last = dip.len() - 1;
            let mut rope = Rope::from(pin(0) + vec2(-gx * 0.42, y - 3.0 - pin(0).y));
            rope.to(vec2(pin(0).x - gx * 0.2, y + 1.0), pin(0));
            for k in 1..=last {
                let (a, b) = (pin(k - 1), pin(k));
                rope.to(vec2((a.x + b.x) / 2.0, a.y.max(b.y) + 4.0), b);
            }
            let end = pin(last).x;
            rope.to(vec2(end + gx * 0.2, y + 1.0), vec2(end + gx * 0.42, y - 3.0));
            g.strand(rope.points(), 2.0, hex(ROPE));
            for (k, (dip, lit)) in dip.iter().zip(lit).enumerate() {
                self.lamp(g, pin(k), dip.x, *lit, (r, k));
            }
        }
    }

    /// `at`: where it hangs. `dip`: how far it is pushed down.
    fn lamp(&self, g: &mut Painter, at: Vec2, dip: f32, lit: f32, (r, k): (usize, usize)) {
        let t = self.base.t;
        let mut on = lit;
        if let Some((from, since)) = self.wave {
            let far = (at.x - from).hypot(pin_y(self.rows, r) - LAST) - since * 900.0;
            if far < 0.0 {
                let runs = if self.sum.is_some() { 0.45 + 0.45 * (t * 11.0 - (r + k) as f32 * 0.9).sin() } else { 0.0 };
                on = on.max(1.0 + far / 500.0).max(runs).max(0.0);
            }
        }
        let idle = 0.2 + 0.08 * (t * 1.5 + r as f32 * 2.1 + k as f32 * 1.3).sin();
        let rot = dip * 0.012 * if k % 2 == 1 { 1.0 } else { -1.0 };
        let s = (gap_x(self.rows) / 62.0).min(1.0) * 0.92;
        let (x, y) = (at.x, at.y + 13.0 * s);
        g.glow(0xFF9F45, x, y, 30.0 * s, idle + on * 0.5);
        g.put_as("bulb-off", x, y, Put { s, rot, ..Put::default() });
        if on > 0.02 {
            let (r, a) = (46.0 * s * (0.7 + on * 0.5), on * 0.95);
            g.glow(0xFFD37A, x, y, r, a);
            g.put_as("bulb-on", x, y, Put { s: s * (1.0 + on * 0.16), rot, a: (on * 1.6).min(1.0), ..Put::default() });
            g.shine(0xFFD37A, x, y, r * 0.5, a * 0.7);
        }
    }

    fn body(&self, g: &mut Painter) {
        const S: f32 = 0.62;
        let y = PLANK + 1.0;
        let lift = self.body.x.min(0.0) * 0.5;
        let sq = self.body.x.max(0.0) * 0.016;
        let name = match self.pose.0 {
            Pose::Stand => "you-body-stand",
            Pose::Cheer => "you-body-cheer",
            Pose::Shrug => "you-body-shrug",
        };
        let feet = book().pic(name).map_or(0.0, |p| p.whole.bottom()) * S;
        g.oval(MID, y - 1.0, (22.0 + lift * 0.1, 3.5), 0.0, rgba(0x280E28, 0.35));
        g.at(MID, y + lift, 0.0, (1.0 + sq * 0.6, 1.0 - sq), |g| {
            g.put_as(name, 0.0, -feet, Put { s: S, ..Put::default() });
        });
        let k = self.neck.x;
        if k <= 0.02 {
            let from = Drop::neck_y() + lift;
            return coil(g, MID, from, from - 7.0 - (self.base.t * 40.0).sin().abs() * 5.0);
        }
        let top = Drop::neck_y() + lift + sq * 60.0 - 12.0;
        let rot = (self.base.t * 1.9).sin() * 0.05;
        // A spring for a neck, seen while the head settles.
        let out = (k - 1.0).max(0.0) * 40.0;
        if out > 0.5 {
            coil(g, MID, top + 12.0, top + 14.0 - out);
        }
        g.put_as("you-head", MID, top - out, Put { s: k, rot, ..Put::default() });
        hat(g, vec2(MID, top - out), rot, k, 0.0);
    }

    fn head(&self, g: &mut Painter, h: &Head) {
        let gone = h.pocket.filter(|i| self.pays[*i] < BIG).map_or(0.0, |_| clamp01((h.inside - 0.7) / 0.22));
        if gone >= 1.0 {
            return;
        }
        let size = self.size();
        let start = if h.leg.is_none() { lerp(1.0, size, clamp01(h.t * 1.6)) } else { size };
        let (q, s) = (h.squash.x * 0.1, start * (1.0 - gone * 0.7));
        let at = h.at + vec2(0.0, gone * 12.0);
        g.put_as("you-head", at.x, at.y, Put { s, rot: h.rot, sx: 1.0 - q, sy: 1.0 + q, ..Put::default() });
        match &h.hat {
            own if own.on => hat(g, at, h.rot, s, 0.0),
            own if own.home => hat(g, at, h.rot, s, q * -20.0),
            own => hat(g, own.at + vec2(0.0, 17.0 * size), own.rot, s, 0.0),
        }
    }

    /// In the units a pickup was painted in, with its wheels at 0.
    fn at_truck(&self, g: &mut Painter, i: usize, t: &Truck, draw: impl FnOnce(&mut Painter, &'static str)) {
        let half = self.rows as f32 / 2.0;
        let far = (i as f32 - half).abs() / half;
        let s = gap_x(self.rows) / 62.0;
        let sq = t.y.x * 0.003;
        let name = TRUCKS[((far * 6.0).round() as usize).min(6)];
        g.at(pocket_x(self.rows, i), PARK + t.y.x * 0.3, 0.0, (s * (1.0 + sq * 0.4), s * (1.0 - sq)), |g| {
            draw(g, name)
        });
    }

    fn behind(&self, g: &mut Painter, i: usize, t: &Truck, name: &str) {
        if t.beam > 0.02 {
            thread_local! {
                /// To the right, and up to the full width of the light.
                static RAY: Path = Path::polygon([-3.0_f32, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0].iter().map(|k| {
                    let a = k * 0.07 / 3.0;
                    vec2(a.cos() * BEAM, a.sin() * BEAM)
                }).chain([Vec2::ZERO]));
            }
            let stops = Stops::new(&[(4.0 / BEAM, rgba(0xFFD082, 0.22 * t.beam)), (1.0, rgba(0xFFA05A, 0.0))]);
            let fill = Fill::Radial { center: vec2(0.0, 0.5), radius: 1.0, stops };
            for e in [-1.0, 1.0] {
                let a = e * 0.13 + (self.base.t * 2.3 + i as f32).sin() * 0.12 - FRAC_PI_2;
                g.at(e * 15.0, -52.0, a, (1.0, 1.0), |g| RAY.with(|ray| g.path(ray, Vec2::ZERO, Ink::Fill, fill)));
            }
        }
        g.oval(0.0, 1.0, (29.0, 4.0), 0.0, rgba(0x1B0C2A, 0.35));
        g.put(name, 0.0, 0.0);
    }

    /// What each one brought.
    fn said(&self, g: &mut Painter) {
        for n in &self.notes {
            let y = n.at.y - ease::out3(clamp01(n.t / 0.6)) * if n.big { 34.0 } else { 22.0 };
            let a = 1.0 - clamp01((n.t - if n.big { 0.8 } else { 0.5 }) / 0.25);
            g.faded(a, |g| {
                if n.big {
                    return g.figures(&n.text, n.at.x, y, 30.0 * ease::back(clamp01(n.t / 0.16)), &[]);
                }
                g.at(n.at.x, y, 0.0, (1.0, 1.0), |g| {
                    g.edged(&n.text, letters(23.0), 0.0, 0.0, (2.5, hex(0x241630)), hex(0xFBF0DC));
                });
            });
        }
    }

    /// Out of the pickup, up into the sky.
    fn won(&self, g: &mut Painter) {
        let Some(b) = self.sum.as_ref().filter(|b| b.s.x >= 0.02) else { return };
        let k = ease::out3(clamp01(b.t / 0.42));
        let (x, y) = (lerp(b.x, MID, k), lerp(FLOOR - 60.0, 352.0, k) - (k * PI).sin() * 50.0);
        let size = 128.0 * b.s.x;
        g.glow(0xFF9A4A, x, y, size * 3.1, 0.55);
        let rot = -0.035 + if b.done { (self.base.t * 5.0).sin() * 0.02 } else { 0.0 };
        let bump = self.digits.map(|d| d.x);
        g.at(x, y, rot, (1.0, 1.0), |g| {
            g.figures(&format!("+{}", count(b.now.max(1) as u64)), 0.0, 0.0, size, &bump);
        });
    }
}

/// What stands before the head in it, with what it pays.
fn front(g: &mut Painter, t: &Truck, name: &str) {
    let Some(whole) = book().pic(name).map(|p| p.whole) else { return };
    g.clipped(rect(whole.x, -CUT, whole.w, whole.bottom() + CUT), Corners::SQUARE, |g| g.put(name, 0.0, 0.0));
    let b = t.tag.x;
    let s = 1.0 + b * 0.16;
    g.at(0.0, -26.5 - b * 1.4, 0.0, (s, s), |g| {
        let size = if t.pays.len() > 3 { 17.0 } else { 19.0 };
        g.label(&t.pays, letters(size), 0.0, 0.0, hex(0x241630));
    });
    if t.lit > 0.03 {
        for e in [-1.0, 1.0] {
            g.shine(0xFF4A2A, e * 25.0, -27.0, 22.0, t.lit);
        }
        g.fill(rect(-22.0, -36.0, 44.0, 18.0), light(hex(0xFFDCA0), (t.lit * 0.34).min(0.4)));
    }
}

fn coil(g: &mut Painter, x: f32, from: f32, to: f32) {
    let points: [Vec2; 13] = std::array::from_fn(|i| {
        let side = match i {
            0 | 12 => 0.0,
            _ if i % 2 == 1 => 4.0,
            _ => -4.0,
        };
        vec2(x + side, lerp(from, to, i as f32 / 12.0))
    });
    g.strand(&points, 2.0, hex(0xCFC3D8));
}

/// `lift`: how far it is over the head.
fn hat(g: &mut Painter, at: Vec2, rot: f32, s: f32, lift: f32) {
    g.at(at.x, at.y, rot, (1.0, 1.0), |g| g.put_as("you-hat", 0.0, -lift, Put { s, ..Put::default() }));
}

/// A line through curves, in short pieces.
struct Rope {
    list: [Vec2; (LAMPS + 1) * FINE + 1],
    n: usize,
}

impl Rope {
    fn from(at: Vec2) -> Rope {
        Rope { list: [at; (LAMPS + 1) * FINE + 1], n: 1 }
    }

    /// On to `b`, drawn towards `by`.
    fn to(&mut self, by: Vec2, b: Vec2) {
        let a = self.list[self.n - 1];
        for i in 1..=FINE {
            let k = i as f32 / FINE as f32;
            let on = a * ((1.0 - k) * (1.0 - k)) + by * (2.0 * k * (1.0 - k)) + b * (k * k);
            if let Some(p) = self.list.get_mut(self.n) {
                *p = on;
                self.n += 1;
            }
        }
    }

    fn points(&self) -> &[Vec2] {
        &self.list[..self.n]
    }
}
