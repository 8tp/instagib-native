//! What is to be seen of the Jukebox over its baked case.

use std::f32::consts::PI;

use aim_ui::prelude::*;
use ig_items::count;

use super::layout::{ARCH, CARD, FOOT, HANDS, KEY, REACH, TUBES, card_x, tube_point};
use super::{Bubble, Jukebox, Slot, Won};
use crate::cards::{self, Lie, SIZE};
use crate::pen::{Pen, Put, hex, letters, rgba};
use crate::spring::{clamp01, ease};

/// The glass: a warm tube outside, a cooler one inside.
const GLASS: [[u32; 5]; 2] =
    [[0xFF5A34, 0xFF8F3C, 0xFFBE3C, 0xFF8F3C, 0xE8486A], [0x2F9B93, 0x58C4B2, 0xFFD27A, 0x58C4B2, 0x2F9B93]];
/// The top of the glass, where its colours begin.
const TOP: f32 = 14.0;
/// Where a tube ends.
const END: f32 = FOOT - 14.0;
/// An arch is so many straight pieces.
const PIECES: usize = 96;
const INK: u32 = 0x241630;
/// The slot's edge: what is below it can't be seen.
const EDGE: f32 = CARD + SIZE.y / 2.0 + 8.0;
const COLUMNS: usize = 3;

impl Jukebox {
    pub(super) fn paint(&self, g: &mut Painter) {
        self.tubes(g);
        for b in &self.bubbles {
            bubble(g, b);
        }
        self.strips(g);
        // What a key's light falls on is partly the case and partly the card over it.
        let lit = |i: usize| (card_x(i), KEY, 88.0, 0.4);
        for (i, _) in self.slots.iter().enumerate().filter(|(_, s)| s.held) {
            let (x, y, r, a) = lit(i);
            g.glow(0xFF8A2C, x, y, r, a);
        }
        g.clipped(rect(300.0, 0.0, 840.0, EDGE), Corners::SQUARE, |g| {
            for (i, s) in self.slots.iter().enumerate() {
                self.card(g, i, s);
            }
        });
        for (i, s) in self.slots.iter().enumerate() {
            if s.held {
                let (x, y, r, a) = lit(i);
                let top = card_y(s) - SIZE.y / 2.0;
                let card = rect(x - SIZE.x / 2.0, top, SIZE.x, EDGE - top);
                g.clipped(card, Corners::SQUARE, |g| g.shine(0xFF8A2C, x, y, r, a));
            }
            self.key(g, i, s);
        }
        self.base.bits.draw(g);
        if let Some(won) = &self.won {
            sum(g, won);
        }
    }

    fn card(&self, g: &mut Painter, i: usize, s: &Slot) {
        if s.y.x <= -0.99 {
            return;
        }
        let glow = match () {
            () if self.party && s.lit => 0.5 + 0.5 * (self.base.t * 10.0 - i as f32).sin(),
            () if s.held => 0.9,
            () => 0.0,
        };
        let high = if s.held || s.lit { 3.0 } else { 0.0 };
        let how = Lie { flip: s.flip, high, glow, ..Lie::default() };
        let draw = |g: &mut Painter| cards::draw(g, s.card.unwrap_or(0), card_x(i), card_y(s), how);
        if s.out {
            g.faded(0.55, draw);
        } else {
            draw(g);
        }
    }

    fn key(&self, g: &mut Painter, i: usize, s: &Slot) {
        let (x, y) = (card_x(i), KEY);
        let how = Put { s: 1.0 + s.key.v * 0.0016, ..Put::default() };
        g.put_as(if s.held { "key-held" } else { "key-up" }, x, y, how);
        let (down, color) = match () {
            () if s.held => (3.5, hex(INK)),
            () if self.live => (-1.5, hex(0x7A5A6A)),
            () => (-1.5, rgba(0x7A5A6A, 0.45)),
        };
        g.label("HOLD", letters(25.0), x, y + down, color);
    }

    fn tubes(&self, g: &mut Painter) {
        let all = rect(ARCH.x - REACH.x, 0.0, 2.0 * REACH.x, FOOT + 20.0);
        for (j, inset) in TUBES.into_iter().enumerate() {
            let glass = Glass::new(j, self.base.t * if self.party { 0.9 } else { 0.1 } + j as f32 * 0.35);
            // Its light on the case, as one picture: a tube's pieces lie a little on each other.
            g.layer(all, 0.34, |g| glass.tube(g, inset, 34.0));
            glass.tube(g, inset, 18.0);
            shape(inset, |line| thread(g, line, 11.0, rgba(0xFFFAEB, 0.22)));
            shape(inset + 5.4, |line| thread(g, line, 2.6, rgba(0xFFFFFF, 0.62)));
        }
    }

    fn strips(&self, g: &mut Painter) {
        let rows = self.hands.len().div_ceil(COLUMNS);
        let w = (HANDS.w - 8.0 * (COLUMNS - 1) as f32) / COLUMNS as f32;
        let h = (HANDS.h - 6.0 * (rows - 1) as f32) / rows as f32;
        let place =
            |i: usize| rect(HANDS.x + (i / rows) as f32 * (w + 8.0), HANDS.y + (i % rows) as f32 * (h + 6.0), w, h);
        const LIGHT: (u32, f32, f32) = (0xFFB43C, 150.0, 0.5);
        let light = self.hit.map(|i| (place(i).center(), 1.0 + self.hit_s.x * 0.06));
        if let Some((at, s)) = light {
            g.glow(LIGHT.0, at.x, at.y, LIGHT.1 * s, LIGHT.2);
        }
        for (i, (name, pays)) in self.hands.iter().enumerate() {
            let on = self.hit == Some(i);
            let k = if on { self.hit_s.x } else { 0.0 };
            let r = place(i);
            if on && let Some((at, s)) = light {
                // It also falls on the strips that are there already.
                for before in (0..i).map(place) {
                    g.clipped(before, Corners::round(5.0), |g| g.shine(LIGHT.0, at.x, at.y, LIGHT.1 * s, LIGHT.2));
                }
            }
            g.at(r.x + w / 2.0, r.y + h / 2.0, 0.0, (1.0 + k * 0.06, 1.0 + k * 0.1), |g| {
                let blinks = self.party && (self.base.t * 9.0) as i32 % 2 == 1;
                let (paper, line, number) = match on {
                    true => (if blinks { 0xFFF1C4 } else { 0xFFC71F }, 0xC67C00, INK),
                    false => (0xFFF3D6, 0xE5402C, 0xD5361F),
                };
                g.slab(rect(-w / 2.0, -h / 2.0, w, h), 5.0, hex(paper));
                g.fill(rect(6.0 - w / 2.0, h / 2.0 - 7.5, w - 12.0, 2.6), hex(line));
                // Both stand around the same middle.
                g.words(name, letters(20.5), 11.0 - w / 2.0, -2.5 + 20.5 * 0.25, 0.0, hex(INK));
                g.words(pays, letters(23.0), w / 2.0 - 11.0, -2.5 + 23.0 * 0.25, 1.0, hex(number));
            });
        }
    }
}

/// The middle of a card: down in its slot, there, or held up.
fn card_y(s: &Slot) -> f32 {
    CARD + clamp01(-s.y.x) * (SIZE.y + 24.0) - s.y.x.max(0.0) * 110.0
}

/// A tube's colours from its top down to the floor: they run through it.
struct Glass([Color; 6]);

impl Glass {
    fn new(tube: usize, shift: f32) -> Glass {
        let list = GLASS[tube];
        Glass(std::array::from_fn(|i| {
            let at = (i as f32 / 5.0 + shift).fract() * list.len() as f32;
            let here = at as usize % list.len();
            hex(list[here]).mix(hex(list[(here + 1) % list.len()]), ease::in_out(at.fract()))
        }))
    }

    fn at(&self, y: f32) -> Color {
        let k = clamp01((y - TOP) / (FOOT - TOP)) * 5.0;
        let i = (k as usize).min(4);
        self.0[i].mix(self.0[i + 1], k - i as f32)
    }

    fn tube(&self, g: &mut Painter, inset: f32, wide: f32) {
        let rx = REACH.x - inset;
        let high = END - ARCH.y;
        let mut stops = [(0.0, self.at(ARCH.y)); 5];
        let mut n = 1;
        for (i, color) in self.0.iter().enumerate().take(6) {
            let y = TOP + i as f32 / 5.0 * (FOOT - TOP);
            if y > ARCH.y && y < END {
                stops[n] = ((y - ARCH.y) / high, *color);
                n += 1;
            }
        }
        stops[n] = (1.0, self.at(END));
        for x in [ARCH.x - rx, ARCH.x + rx] {
            g.disc(x, END, wide / 2.0, self.at(END));
            g.down(rect(x - wide / 2.0, ARCH.y, wide, high), &stops[..=n]);
        }
        shape(inset, |line| {
            for two in line[1..line.len() - 1].windows(2) {
                // So much longer that nothing shines through where two meet.
                let way = two[1] - two[0];
                let over = way * (0.7 / way.length().max(0.1));
                g.line(two[0] - over, two[1] + over, wide, self.at((two[0].y + two[1].y) / 2.0));
            }
        });
    }
}

/// The points of a tube from foot to foot: an arch on two legs.
fn shape(inset: f32, draw: impl FnOnce(&[Vec2])) {
    let (rx, ry) = (REACH.x - inset, REACH.y - inset);
    let mut line = [vec2(ARCH.x - rx, END); PIECES + 3];
    for (i, at) in line[1..=PIECES + 1].iter_mut().enumerate() {
        let a = PI * (1.0 - i as f32 / PIECES as f32);
        *at = vec2(ARCH.x + a.cos() * rx, ARCH.y - a.sin() * ry);
    }
    line[PIECES + 2] = vec2(ARCH.x + rx, END);
    draw(&line);
}

/// A see-through line with round ends.
fn thread(g: &mut Painter, line: &[Vec2], wide: f32, color: Color) {
    g.strand(line, wide, color);
    for end in [line[0], line[line.len() - 1]] {
        g.arc(end, wide / 2.0, wide, 0.25, 0.5, color);
    }
}

fn bubble(g: &mut Painter, b: &Bubble) {
    let a = clamp01(b.k * 14.0) * clamp01((0.5 - b.k) * 10.0);
    if a <= 0.0 {
        return;
    }
    let k = if b.left { b.k } else { 1.0 - b.k };
    let at = tube_point(TUBES[b.tube] + (b.k * 60.0 + b.w).sin() * 2.6, k);
    g.disc(at.x, at.y, b.r, rgba(0xFFFCF0, 0.5 * a));
    g.ring(at.x, at.y, b.r, 1.3, rgba(0xFFFFFF, 0.95 * a));
    g.disc(at.x - b.r * 0.3, at.y - b.r * 0.35, b.r * 0.26, rgba(0xFFFFFF, a));
}

fn sum(g: &mut Painter, won: &Won) {
    let s = won.s.x;
    g.slab(rect(336.0, 598.0, 768.0, 82.0), 4.0, rgba(0x3C0E1E, 0.5 * clamp01(s)));
    g.glow(0xFFB45C, 720.0, 630.0, 300.0 * s, 0.6);
    let text = format!("+{}", count(won.now.max(1) as u64));
    g.at(720.0, 628.0, -0.03, (1.0, 1.0), |g| g.figures(&text, 0.0, 0.0, 104.0 * s, &[]));
}
