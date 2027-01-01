//! Drawing as the web game's machines do it: pictures around their own middle, lights that are added
//! to what is there, numbers with a body. All of it in the machine's own units.

use std::f32::consts::{PI, TAU};

use aim_ui::prelude::*;

use crate::book::book;

/// The light goes: everything turns to this.
pub const NIGHT: u32 = 0x0C0620;

pub const fn hex(rgb: u32) -> Color {
    Color::hex(rgb)
}

pub const fn rgba(rgb: u32, a: f32) -> Color {
    Color::hex(rgb).alpha(a)
}

/// As the web game mixes two of its colours.
pub fn mix(a: u32, b: u32, k: f32) -> Color {
    hex(a).mix(hex(b), k.clamp(0.0, 1.0))
}

/// How a picture lies there.
#[derive(Clone, Copy, Debug)]
pub struct Put {
    pub s: f32,
    /// On top of `s`: squashed, or turned round.
    pub sx: f32,
    pub sy: f32,
    pub rot: f32,
    pub a: f32,
    /// How much of `shade` lies over it.
    pub dark: f32,
    pub shade: u32,
}

impl Default for Put {
    fn default() -> Put {
        Put { s: 1.0, sx: 1.0, sy: 1.0, rot: 0.0, a: 1.0, dark: 0.0, shade: NIGHT }
    }
}

/// A colour is added to what is there when it is this much brighter than its alpha says. Only the
/// stops of a gradient keep such numbers.
const BRIGHT: f32 = 1000.0;

fn lit(c: Color, a: f32) -> Color {
    Color { r: c.r * BRIGHT, g: c.g * BRIGHT, b: c.b * BRIGHT, a: a * c.a / BRIGHT }
}

/// What is filled with this lights up what is under it, the same everywhere.
pub fn light(c: Color, a: f32) -> Fill {
    Fill::Linear { from: vec2(0.0, 0.0), to: vec2(1.0, 0.0), stops: Stops::two(lit(c, a), lit(c, a)) }
}

/// The same from one end to the other, in fractions of the shape's box.
pub fn light_between(from: Vec2, to: Vec2, stops: &[(f32, Color)]) -> Fill {
    let mut lit_stops = [(0.0, Color::TRANSPARENT); 4];
    for (to, (at, c)) in lit_stops.iter_mut().zip(stops) {
        *to = (*at, lit(*c, 1.0));
    }
    Fill::Linear { from, to, stops: Stops::new(&lit_stops[..stops.len().min(4)]) }
}

const LETTERS: TextStyle = TextStyle { exact: true, ..TextStyle::new(Face::Body, 20.0, 800.0).line_height(1.0) };
pub const BIG: TextStyle = TextStyle { exact: true, ..TextStyle::new(Face::Display, 20.0, 400.0).line_height(1.0) };

pub const fn letters(size: f32) -> TextStyle {
    TextStyle { size, ..LETTERS }
}

/// So much of its height does a figure need in width.
fn wide(c: char) -> f32 {
    match c {
        '1' => 0.58,
        ',' | '.' => 0.27,
        _ => 0.62,
    }
}

pub fn number_wide(text: &str, size: f32) -> f32 {
    text.chars().map(|c| wide(c) * size).sum()
}

fn figure(c: char) -> &'static str {
    match c {
        '0' => "num-0",
        '1' => "num-1",
        '2' => "num-2",
        '3' => "num-3",
        '4' => "num-4",
        '5' => "num-5",
        '6' => "num-6",
        '7' => "num-7",
        '8' => "num-8",
        '9' => "num-9",
        ',' => "num-comma",
        '.' => "num-dot",
        '+' => "num-plus",
        _ => "num-x",
    }
}

/// A letter of the big painted alphabet.
pub fn big_letter(c: char) -> &'static str {
    match c {
        'A' => "big-A",
        'B' => "big-B",
        'C' => "big-C",
        'D' => "big-D",
        'E' => "big-E",
        'G' => "big-G",
        'H' => "big-H",
        'I' => "big-I",
        'J' => "big-J",
        'K' => "big-K",
        'L' => "big-L",
        'N' => "big-N",
        'O' => "big-O",
        'P' => "big-P",
        'S' => "big-S",
        'T' => "big-T",
        'U' => "big-U",
        'W' => "big-W",
        _ => "big-mark",
    }
}

/// A number on a torn ticket.
#[derive(Clone, Copy)]
pub struct Ticket<'a> {
    pub text: &'a str,
    pub size: f32,
    pub rot: f32,
    pub color: u32,
    /// How far each figure jumps.
    pub bump: &'a [f32],
}

impl<'a> Ticket<'a> {
    pub fn new(text: &'a str, size: f32) -> Ticket<'a> {
        Ticket { text, size, rot: -0.02, color: 0x432D57, bump: &[] }
    }
}

pub trait Pen {
    fn put(&mut self, name: &str, x: f32, y: f32) {
        self.put_as(name, x, y, Put::default());
    }
    fn put_as(&mut self, name: &str, x: f32, y: f32, how: Put);
    /// The whole of a picture in this box, whatever its own is.
    fn sheet(&mut self, name: &str, r: Rect, a: f32);
    /// Moved, then turned, then stretched.
    fn at(&mut self, x: f32, y: f32, rot: f32, s: (f32, f32), draw: impl FnOnce(&mut Self));
    /// A soft round light, added to what is there. For where it falls on something the machine draws
    /// itself: the web game has that on a canvas of its own.
    fn shine(&mut self, color: u32, x: f32, y: f32, r: f32, a: f32);
    /// The same where it falls on the machine's baked picture, which lies under that canvas: it covers
    /// what it does not outshine.
    fn glow(&mut self, color: u32, x: f32, y: f32, r: f32, a: f32);
    fn disc(&mut self, x: f32, y: f32, r: f32, color: Color);
    fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, color: Color);
    fn oval(&mut self, x: f32, y: f32, r: (f32, f32), rot: f32, color: Color);
    fn slab(&mut self, r: Rect, round: f32, color: Color);
    /// From top to bottom through any number of colours.
    fn down(&mut self, r: Rect, stops: &[(f32, Color)]);
    fn across(&mut self, r: Rect, stops: &[(f32, Color)]);
    /// `n` rays around a point, each as wide as the gap after it.
    fn rays(&mut self, at: (f32, f32), n: u32, r: f32, turn: f32, color: Color);
    /// One line of words: `x` is their left, middle or right for a `way` of 0, 0.5 or 1, `y` the line
    /// they stand on. Returns how wide they are.
    fn words(&mut self, s: &str, style: TextStyle, x: f32, y: f32, way: f32, color: Color) -> f32;
    /// One line of words with this point in their middle.
    fn label(&mut self, s: &str, style: TextStyle, x: f32, y: f32, color: Color) -> f32;
    /// The same, with this much of something dark around every letter.
    fn edged(&mut self, s: &str, style: TextStyle, x: f32, y: f32, edge: (f32, Color), color: Color);
    fn measure(&mut self, s: &str, style: TextStyle) -> f32;
    /// Figures with a body around a middle, each with a jump of its own.
    fn figures(&mut self, text: &str, x: f32, y: f32, size: f32, bump: &[f32]);
    fn ticket(&mut self, x: f32, y: f32, t: Ticket);
}

/// As bright as 1, 0.62, 0.25, 0.06 and 0 at 0, 0.12, 0.3, 0.6 and 1 of the way out. Five stops are two
/// times four.
fn round_light(p: &mut Painter, at: Vec2, r: f32, c: impl Fn(f32) -> Color) {
    let near = [(0.0, c(0.85)), (0.12, c(0.488)), (0.3, c(0.145)), (0.6, c(0.0))];
    let far = [(0.0, c(0.15)), (1.0, c(0.0))];
    p.at(at.x, at.y, 0.0, (1.0, 1.0), |p| {
        let center = vec2(0.5, 0.5);
        p.fill(middle(1.2 * r, 1.2 * r), Fill::Radial { center, radius: 0.5 / 0.6, stops: Stops::new(&near) });
        p.fill(middle(2.0 * r, 2.0 * r), Fill::Radial { center, radius: 0.5, stops: Stops::new(&far) });
    });
}

/// From the middle of a line of words down to what they stand on: half of what the face goes up less
/// what it goes down.
fn half(style: TextStyle) -> f32 {
    style.size * if style.face == Face::Display { 0.2917 } else { 0.25 }
}

fn middle(w: f32, h: f32) -> Rect {
    rect(-w / 2.0, -h / 2.0, w, h)
}

impl Pen for Painter<'_> {
    fn put_as(&mut self, name: &str, x: f32, y: f32, o: Put) {
        if o.a <= 0.003 || o.s == 0.0 {
            return;
        }
        let Some(pic) = book().pic(name) else { return };
        self.at(x, y, o.rot, (o.sx, o.sy), |p| {
            for (key, r) in &pic.parts {
                let id = p.res.images.get(key);
                p.image(id, r.scale(o.s), Corners::SQUARE, o.a);
            }
            if o.dark > 0.01
                && let Some((_, key)) = pic.shades.iter().find(|(c, _)| *c == o.shade)
            {
                let id = p.res.images.get(key);
                p.image(id, pic.whole.scale(o.s), Corners::SQUARE, o.a * o.dark);
            }
        });
    }

    fn sheet(&mut self, name: &str, r: Rect, a: f32) {
        if let Some((key, _)) = book().pic(name).and_then(|p| p.parts.first()) {
            let id = self.res.images.get(key);
            self.image(id, r, Corners::SQUARE, a);
        }
    }

    fn at(&mut self, x: f32, y: f32, rot: f32, (sx, sy): (f32, f32), draw: impl FnOnce(&mut Self)) {
        self.transformed(Affine::translate(x, y) * Affine::rotate(rot) * Affine::scale(sx, sy), draw);
    }

    fn shine(&mut self, color: u32, x: f32, y: f32, r: f32, a: f32) {
        if a <= 0.004 || r <= 0.0 {
            return;
        }
        let (c, a) = (hex(color), a.min(1.0));
        round_light(self, vec2(x, y), r, |k| lit(c, k * a));
    }

    fn glow(&mut self, color: u32, x: f32, y: f32, r: f32, a: f32) {
        if a <= 0.004 || r <= 0.0 {
            return;
        }
        let (c, a) = (hex(color), a.min(1.0));
        round_light(self, vec2(x, y), r, |k| c.alpha(k * a));
    }

    fn disc(&mut self, x: f32, y: f32, r: f32, color: Color) {
        self.arc(vec2(x, y), r, 2.0 * r, 0.0, 1.0, color);
    }

    fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, color: Color) {
        self.arc(vec2(x, y), r + width / 2.0, width, 0.0, 1.0, color);
    }

    fn oval(&mut self, x: f32, y: f32, (rx, ry): (f32, f32), rot: f32, color: Color) {
        if rx > 0.0 && ry > 0.0 {
            self.at(x, y, rot, (1.0, ry / rx), |p| p.disc(0.0, 0.0, rx, color));
        }
    }

    fn slab(&mut self, r: Rect, round: f32, color: Color) {
        self.shape(r, Corners::round(round), color, None);
    }

    fn down(&mut self, r: Rect, stops: &[(f32, Color)]) {
        self.gradient(r, Corners::SQUARE, 180.0, stops);
    }

    fn across(&mut self, r: Rect, stops: &[(f32, Color)]) {
        self.gradient(r, Corners::SQUARE, 90.0, stops);
    }

    fn rays(&mut self, (x, y): (f32, f32), n: u32, r: f32, turn: f32, color: Color) {
        // A mask longer than this does not fit: it is drawn smaller and stretched.
        let k = (r * self.scale / 1800.0).max(1.0);
        let half = (PI / n as f32 / 2.0).tan() * r / k;
        let one = Path::polygon([vec2(0.0, 0.0), vec2(r / k, -half), vec2(r / k, half)]);
        for i in 0..n {
            let a = turn + (i as f32 + 0.25) * TAU / n as f32;
            self.at(x, y, a, (k, k), |p| p.path(&one, Vec2::ZERO, Ink::Fill, color));
        }
    }

    fn words(&mut self, s: &str, style: TextStyle, x: f32, y: f32, way: f32, color: Color) -> f32 {
        let wide = self.measure(s, style);
        let top = y - self.res.text.baseline(style);
        self.text(s, style, vec2(x - wide * way, top), color);
        wide
    }

    fn label(&mut self, s: &str, style: TextStyle, x: f32, y: f32, color: Color) -> f32 {
        self.words(s, style, x, y + half(style), 0.5, color)
    }

    fn edged(&mut self, s: &str, style: TextStyle, x: f32, y: f32, (edge, dark): (f32, Color), color: Color) {
        let id = self.res.text.shape(&[(s, style)]);
        let wide = self.res.text.measure(id, f32::INFINITY, 0).x;
        let top = y + half(style) - self.res.text.baseline(style);
        let around = Shadow { spread: edge, ..Shadow::glow(0.0, dark) };
        self.text_shadow(id, rect(x - wide / 2.0, top, wide + 1.0, style.size), 0.0, 1, around);
        self.label(s, style, x, y, color);
    }

    fn measure(&mut self, s: &str, style: TextStyle) -> f32 {
        let id = self.res.text.shape(&[(s, style)]);
        self.res.text.measure(id, f32::INFINITY, 0).x
    }

    fn figures(&mut self, text: &str, x: f32, y: f32, size: f32, bump: &[f32]) {
        let mut at = x - number_wide(text, size) / 2.0;
        for (i, c) in text.chars().enumerate() {
            let w = wide(c) * size;
            let b = bump.get(i).copied().unwrap_or(0.0);
            let how = Put { s: size / 70.0 * (1.0 + b * 0.12), ..Put::default() };
            self.put_as(figure(c), at + w / 2.0, y - b * size * 0.16, how);
            at += w;
        }
    }

    fn ticket(&mut self, x: f32, y: f32, t: Ticket) {
        if t.size < 1.0 {
            return;
        }
        // Its torn ends are drawn at a few sizes and stretched to the others.
        let own = ((t.size / 16.0).round() * 16.0).max(16.0);
        let (bite, half) = (own * 0.17, own * 0.64);
        let long = number_wide(t.text, own) / 2.0 + own * 0.42;
        let ends = [torn(bite, half, 1.0), torn(bite, half, -1.0)];
        self.at(x, y, t.rot, (t.size / own, t.size / own), |p| {
            let mut body = |down: f32, color: Color| {
                p.path(&ends[0], vec2(-long, down), Ink::Fill, color);
                p.path(&ends[1], vec2(long, down), Ink::Fill, color);
                let inner = long - bite * 1.5;
                p.fill(rect(-inner, down - half, 2.0 * inner, 2.0 * half), color);
            };
            body(own * 0.08, rgba(0x1B0C2A, 0.4));
            body(own * 0.047, hex(0xC0341F));
            body(0.0, hex(t.color));
            // A printed line a little inside.
            let (line, inset) = (rgba(0xFFD696, 0.4), own * 0.08);
            let (long, high) = (long - inset, half - inset);
            for side in [1.0, -1.0] {
                p.path(&torn_line(bite, high, side), vec2(-side * long, 0.0), Ink::Stroke(2.0), line);
            }
            let inner = long - bite * 1.5;
            for y in [-high, high] {
                p.line(vec2(-inner, y), vec2(inner, y), 2.0, line);
            }
            p.figures(t.text, 0.0, 0.0, own, t.bump);
        });
    }
}

/// How far a curve's handles reach for a quarter of a circle.
pub const QUARTER: f32 = 0.5523;

fn bitten(path: Path, r: f32, side: f32) -> Path {
    let k = r * QUARTER;
    path.line_to(0.0, r).curve_to(side * k, r, side * r, k, side * r, 0.0).curve_to(side * r, -k, side * k, -r, 0.0, -r)
}

/// One end of a ticket: as far in as one and a half bites. `side`: 1 for the left one.
fn torn(bite: f32, half: f32, side: f32) -> Path {
    let far = side * bite * 1.5;
    let around = Path::new().move_to(0.0, -half).line_to(far, -half).line_to(far, half).line_to(0.0, half);
    bitten(around, bite, side).close()
}

fn torn_line(bite: f32, half: f32, side: f32) -> Path {
    let far = side * bite * 1.5;
    let first = Path::new().move_to(far, half).line_to(0.0, half);
    bitten(first, bite, side).line_to(0.0, -half).line_to(far, -half)
}
