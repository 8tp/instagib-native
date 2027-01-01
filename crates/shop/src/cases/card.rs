//! Draws the cards of the ring, and the thing that came out of one. A card follows the ring and is
//! seen at an angle, so its edges are not parallel: it is laid in narrow slats, each of an upper and
//! a lower half, which keep to the edge they lie at.

use aim_ui::draw::Painter;
use aim_ui::prelude::*;
use ig_items::{Item, Slot as Part};
use ig_shell::kit;

use super::eye::{Board, V3, View, add, foot, times};
use super::ring::{RADIUS, RISE, Ring, Slot, THICK, WIDE};
use super::solid::{Turn, lay, lit, mixed, of, shaded, turn_yxz};
use crate::known::{color, size_of};
use crate::tile::laid;

/// A card is so many pixels wide where it is drawn, before it is laid on the page.
const PX: f32 = 256.0;
/// Its round corners, its frame, and where the strip at its foot begins.
const ROUND: f32 = 31.0;
const FRAME: f32 = 8.0;
const STRIP: f32 = 227.0;
/// The picture, of the card.
pub const FACE: f32 = 0.86 * 0.96;
/// How much of the picture's frame a hat or a gun fills with its longest side: measured.
const FILLS: f32 = 0.765;

pub struct Colors {
    board: Color,
    rim: Color,
    back: Color,
}

impl Colors {
    /// `dim`: how dark the street is.
    pub fn of(board: &Board, dim: f32) -> Colors {
        let c = |hex| shaded(color(hex), 1.0 - 0.1 * dim);
        Colors { board: c(&board.board), rim: c(&board.rim), back: c(&board.back) }
    }
}

/// So many slats beside each other.
const SLATS: usize = 4;

/// One half of a slat.
#[derive(Clone, Copy)]
struct Half {
    slat: usize,
    top: bool,
    /// How far it reaches over its neighbour beside it, and over the other half.
    over: (f32, f32),
}

impl Half {
    /// What it has of the card, `inset` from its edge.
    fn part(self, inset: f32) -> Rect {
        let wide = PX / SLATS as f32;
        let x = (self.slat as f32 * wide - self.over.0).max(inset);
        let end = ((self.slat + 1) as f32 * wide + self.over.0).min(PX - inset);
        let long = PX / 2.0 + self.over.1 - inset;
        rect(x, if self.top { inset } else { PX - inset - long }, end - x, long)
    }

    fn corners(self, r: f32) -> Corners {
        let mine = |slat, top| match self.slat == slat && self.top == top {
            true => Corner::Round(r),
            false => Corner::Square,
        };
        let last = SLATS - 1;
        Corners([mine(0, true), mine(last, true), mine(last, false), mine(0, false)])
    }

    /// The whole layer in one colour, `inset` from its edge.
    fn plate(self, p: &mut Painter, inset: f32, fill: impl Into<Fill>) {
        p.shape(self.part(inset), self.corners(ROUND - inset), fill, None);
    }
}

/// A card, somewhere.
struct Place<'a> {
    view: &'a View,
    at: V3,
    turn: Turn,
    size: f32,
    /// How much wider than itself it is smeared.
    smear: f32,
}

impl Place<'_> {
    /// A point of it on the page: -0.5 to 0.5 across and up, and `z` through its thickness.
    fn on(&self, x: f32, y: f32, z: f32) -> Vec2 {
        let bend = x * (1.0 + self.smear) * WIDE / RADIUS;
        let round = RADIUS + z * THICK * WIDE;
        let p = [bend.sin() * round, y * WIDE, bend.cos() * round - RADIUS];
        self.view.on(of(self.at, &self.turn, times(p, self.size))).0
    }

    /// The pieces of a layer of it.
    fn halves(&self, p: &mut Painter, z: f32, draw: impl Fn(&mut Painter, Half)) {
        self.reaching((2.0, 8.0), p, z, draw);
    }

    fn reaching(&self, over: (f32, f32), p: &mut Painter, z: f32, draw: impl Fn(&mut Painter, Half)) {
        let n = SLATS as f32;
        for slat in 0..SLATS {
            let (from, to) = (slat as f32 / n - 0.5, (slat + 1) as f32 / n - 0.5);
            // The outer ones keep to the side of the card, the others to their own middle.
            let side = match slat {
                0 => from,
                _ if slat + 1 == SLATS => to,
                _ => (from + to) / 2.0,
            };
            let middle = self.on(side, 0.0, z);
            for top in [false, true] {
                let y = if top { 0.5 } else { -0.5 };
                let (left, right) = (self.on(from, y, z), self.on(to, y, z));
                let (along, down) = ((right - left) * n, (middle - self.on(side, y, z)) * (4.0 * y));
                let tl = left + along * -(from + 0.5) + down * (y - 0.5);
                let m = lay(tl, tl + along, tl + down, PX, PX);
                p.transformed(m, |p| draw(p, Half { slat, top, over }));
            }
        }
    }
}

/// Lighter in its middle, as the light of the street falls on it.
fn light(r: Rect, c: Color) -> Fill {
    let middle = vec2((PX / 2.0 - r.x) / r.w, (PX * (0.5 - RISE) - r.y) / r.h);
    let stops = Stops::new(&[(0.16, shaded(c, 1.07)), (1.0, shaded(c, 0.86))]);
    Fill::Radial { center: middle, radius: 0.62 * PX / r.w.max(r.h), stops }
}

pub fn card(p: &mut Painter, view: &View, s: &Slot, c: &Colors, blur: f32) {
    if s.size < 0.02 || view.deep(s.at) < 0.4 {
        return;
    }
    let turn = turn_yxz(s.turn);
    let smear = if blur < 0.01 * WIDE { 0.0 } else { blur / WIDE };
    let at = Place { view, at: s.at, turn, size: s.size, smear };
    let middle = |x| at.on(x, 0.0, 0.5);
    // Seen from behind, its right is at the left.
    let from_behind = middle(0.5).x < middle(-0.5).x;
    let toward = lit(turn[2]).max(0.62) / 0.82;
    // The light is counted as light is, not as screens do.
    let dark = s.shade.max(0.0).powf(1.0 / 2.2);
    let shade = dark * if s.turn[0].abs() > 0.02 { toward.min(1.15) } else { 1.0 };
    let edge = shaded(c.rim, 0.66 * dark);
    if from_behind {
        at.halves(p, 0.5, |p, q| q.plate(p, 0.0, edge));
        at.halves(p, 0.0, |p, q| q.plate(p, 0.0, edge));
        at.halves(p, -0.5, |p, q| {
            q.plate(p, 0.0, shaded(c.back, shade));
            q.plate(p, FRAME, shaded(c.back, 0.84 * shade));
            let (r, y) = (q.part(FRAME), PX * if q.top { 0.5 - 0.165 } else { 0.5 + 0.165 });
            p.fill(rect(r.x, y - 1.5, r.w, 3.0), shaded(c.back, 0.6 * shade));
        });
        return;
    }
    if smear < 0.2 {
        at.halves(p, -0.5, |p, q| q.plate(p, 0.0, edge));
        at.halves(p, 0.0, |p, q| q.plate(p, 0.0, edge));
    }
    let strip = foot(s.tier);
    let board = mixed(c.board, strip, s.tint);
    let body = |p: &mut Painter, q: Half| {
        q.plate(p, 0.0, shaded(c.rim, shade));
        let mut r = q.part(FRAME);
        if q.top {
            return q.plate(p, FRAME, light(r, shaded(board, shade)));
        }
        let ground = rect(r.x, r.y + r.h - 46.0, r.w, 46.0);
        p.shape(ground, q.corners(ROUND - FRAME), shaded(strip, shade), None);
        r.h = STRIP - r.y;
        p.shape(r, Corners::SQUARE, light(r, shaded(board, shade)), None);
    };
    if smear == 0.0 {
        at.halves(p, 0.5, body);
    } else {
        // It is everywhere on its way at once: its ends are seen through.
        let parts = 4;
        for i in 0..parts {
            let k = i as f32 / (parts - 1) as f32;
            let part = Place { smear: smear * (1.0 - 2.0 * k).max(-0.6), ..at };
            match i + 1 == parts {
                true => part.halves(p, 0.5, body),
                false => part.reaching((0.5, 0.5), p, 0.5, |p, q| p.faded(0.4, |p| body(p, q))),
            }
        }
    }
    let Some(item) = s.card else { return };
    let taps = if smear == 0.0 { 1 } else { 7 };
    for i in 0..taps {
        let off = if taps == 1 { 0.0 } else { ((i as f32 + 0.5) / taps as f32 - 0.5) * smear };
        let still = Place { smear: 0.0, ..at };
        let half = FACE / 2.0;
        let point = |x: f32, y: f32| still.on(x + off, y + RISE, 0.5);
        // Around its middle: that is where the thing is.
        let (x, y) = (point(half, 0.0) - point(-half, 0.0), point(0.0, -half) - point(0.0, half));
        let corner = point(0.0, 0.0) + x * -0.5 + y * -0.5;
        let m = (corner, corner + x, corner + y);
        let seen = if taps == 1 { 1.0 } else { 1.9 / taps as f32 };
        thing(p, item, m, seen * shade.clamp(0.55, 1.0));
    }
}

/// How large the thing is, of the longer side of its frame, and the height of the frame.
fn part_of_frame(item: &Item) -> ((f32, f32), f32) {
    let size = size_of(&item.id);
    let wide = match item.slot {
        Part::Finish | Part::Hat | Part::Face | Part::Back => {
            let (w, h) = size.map_or((1.0, 1.0), |s| (s.1 * s.2, s.1));
            let k = FILLS / w.max(h);
            return ((w * k, h * k), 1.0);
        }
        Part::Beam => 2.0,
        Part::Finisher | Part::Spawn | Part::Emote => 1.25,
        Part::Dye => 1.67,
        Part::Intro | Part::Parting => 16.0 / 9.0,
        _ => 1.0,
    };
    let (w, h) = size.map_or((1.0, 1.0), |s| (s.0, s.1));
    ((w, h / wide), 1.0 / wide)
}

/// The picture of a thing in a square of the page, by three of its corners.
pub fn thing(p: &mut Painter, item: &Item, (tl, tr, bl): (Vec2, Vec2, Vec2), seen: f32) {
    let side = (tr - tl).length().max((bl - tl).length());
    if side < 2.0 || seen <= 0.0 {
        return;
    }
    // Close to what it will be on the page: the picture is taken from a smaller one then.
    let px = ((side / 64.0).ceil() * 64.0).clamp(64.0, 640.0);
    let m = lay(tl, tr, bl, px, px);
    if item.slot == Part::NameColor {
        return p.transformed(m, |p| p.faded(seen, |p| name(p, item, px)));
    }
    let id = p.res.images.get(&format!("items/{}", item.id));
    if p.res.images.state(id) != ImageState::Ready {
        let symbol = crate::tile::stand_in(Some(item.slot));
        let at = rect(px * 0.3, px * 0.3, px * 0.4, px * 0.4);
        return p.transformed(m, |p| p.faded(0.35 * seen, |p| p.icon(symbol.0[2], at, Color::hex(0x241630))));
    }
    let ((w, h), frame) = part_of_frame(item);
    if matches!(item.slot, Part::Intro | Part::Parting) {
        let high = px * frame;
        let at = rect(0.0, (px - high) / 2.0, px, high);
        return p.transformed(m, |p| p.image(id, at, Corners::SQUARE, seen));
    }
    let size = size_of(&item.id).unwrap_or(crate::known::Size(1.0, 1.0, 1.0));
    let at = laid(size, (w * px, h * px), px / 2.0, px / 2.0 + h * px / 2.0);
    p.transformed(m, |p| p.image(id, at, Corners::SQUARE, seen));
}

/// What has no picture: the words themselves.
fn name(p: &mut Painter, item: &Item, px: f32) {
    let ink = item.look.get("color").and_then(|c| c.as_str()).map_or(kit::CREAM, color);
    let style = |size| kit::words(size);
    let id = p.res.text.shape(&[(&item.name, style(64.0))]);
    let wide = p.res.text.measure(id, f32::INFINITY, 0).x.max(1.0);
    let size = 64.0 * (px * 0.92 / wide).min(px * 0.29 / 64.0);
    let id = p.res.text.shape(&[(&item.name, style(size))]);
    let room = p.res.text.measure(id, f32::INFINITY, 0);
    let at = (vec2(px, px) - room) * 0.5;
    let edge = size * 0.09;
    for i in 0..8 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        p.text(&item.name, style(size), at + vec2(c, s) * edge, Color::hex(0x241630));
    }
    p.text(&item.name, style(size), at, ink);
}

/// Somewhere in the air, always turned to who looks on. `size`: of its frame, in metres.
pub fn in_air(p: &mut Painter, view: &View, item: &Item, at: V3, size: f32, roll: f32, seen: f32) {
    let (middle, metre) = view.on(at);
    let half = size * metre / 2.0;
    let m = Affine::translate(middle.x, middle.y) * Affine::rotate(-roll);
    let corner = |x: f32, y: f32| m.apply(vec2(x * half, y * half));
    thing(p, item, (corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0)), seen);
}

/// How wide the frame of a picture is on the card at the mark, in metres.
pub fn on_card() -> f32 {
    WIDE * 1.1 * FACE
}

/// How wide a frame is for its height, and how much closer a gun is taken there.
fn shape(item: &Item) -> (f32, f32) {
    let wide = 1.0 / part_of_frame(item).1;
    (wide, if item.slot == Part::Finish { 1.65 } else { 1.0 })
}

/// How wide it is in the light over the robot: what is wider than high is drawn lower there.
pub fn final_size(item: &Item) -> f32 {
    match shape(item) {
        (wide, _) if wide > 1.0 => 1.05 * 0.8 * wide,
        (_, closer) => 1.05_f32.max(on_card() * 1.08 * closer) / closer,
    }
}

/// And on the shelf, where each has so much room.
pub fn shelf_size(item: &Item, gap: f32) -> f32 {
    let (wide, closer) = shape(item);
    gap * 0.92 / closer * if wide > 1.0 { 0.56 * wide } else { 1.0 }
}

/// All of them that are nearer, or farther, than the robot.
pub fn cards(p: &mut Painter, view: &View, ring: &Ring, c: &Colors, near: bool) {
    for j in ring.order() {
        let s = &ring.slots[j];
        if (s.deep > 0.0) == near {
            card(p, view, s, c, ring.blur);
        }
    }
}

/// The sight of the gun: from its muzzle to the foot of the card at the mark, and up over it.
pub fn sight(p: &mut Painter, view: &View, from: Vec2, mark: V3, k: f32, ink: Color) {
    if k < 0.01 {
        return;
    }
    let (foot, metre) = view.on(add(mark, [0.0, -0.6 * WIDE, 0.0]));
    let (top, _) = view.on(add(mark, [0.0, WIDE * (1.2 * k.min(1.0) - 0.6), 0.0]));
    let bright = ink.mix(Color::WHITE, 0.45);
    for (a, b, w) in [(from, foot, 0.09), (foot, top, 0.068)] {
        for (part, color) in [(0.62, ink.alpha(0.16)), (0.3, ink.alpha(0.4)), (0.1, bright.alpha(0.95))] {
            p.line(a, b, w * metre * part, color.fade(k.min(1.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_is_as_large_on_its_card_as_in_the_web_game() {
        // Measured there, as parts of the card: a cap 0.63 wide, a gun 0.66.
        for id in ["hat.cap", "hat.propeller", "gun.crimson"] {
            let Some(item) = ig_items::item(id) else { panic!("{id}") };
            let ((w, h), _) = part_of_frame(item);
            assert!((w * FACE - 0.64).abs() < 0.03 && h < w, "{id} {w} {h}");
        }
    }
}
