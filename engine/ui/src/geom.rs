//! Points, rectangles and affine transforms. Logical pixels unless a name says otherwise.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    pub const ZERO: Vec2 = vec2(0.0, 0.0);

    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }
    pub fn round(self) -> Vec2 {
        vec2(self.x.round(), self.y.round())
    }
    /// The rectangle of this size at the origin: a canvas from corner to corner.
    pub fn to_rect(self) -> Rect {
        rect(0.0, 0.0, self.x, self.y)
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        vec2(self.x + o.x, self.y + o.y)
    }
}
impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        *self = *self + o;
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        vec2(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        vec2(self.x * s, self.y * s)
    }
}
impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        vec2(-self.x, -self.y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub const ZERO: Rect = rect(0.0, 0.0, 0.0, 0.0);
    /// Large enough to never clip, small enough to keep f32 precision.
    pub const EVERYTHING: Rect = rect(-1e6, -1e6, 2e6, 2e6);

    pub fn from_edges(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        rect(x0, y0, x1 - x0, y1 - y0)
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn origin(self) -> Vec2 {
        vec2(self.x, self.y)
    }
    pub fn size(self) -> Vec2 {
        vec2(self.w, self.h)
    }
    pub fn center(self) -> Vec2 {
        vec2(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }
    pub fn translate(self, d: Vec2) -> Rect {
        rect(self.x + d.x, self.y + d.y, self.w, self.h)
    }
    /// Shrinks every side by `d`; a negative `d` grows it.
    pub fn inset(self, d: f32) -> Rect {
        rect(
            self.x + d,
            self.y + d,
            (self.w - 2.0 * d).max(0.0),
            (self.h - 2.0 * d).max(0.0),
        )
    }
    pub fn scale(self, s: f32) -> Rect {
        rect(self.x * s, self.y * s, self.w * s, self.h * s)
    }
    pub fn intersect(self, o: Rect) -> Rect {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let (x1, y1) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        rect(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }
    pub fn union(self, o: Rect) -> Rect {
        Rect::from_edges(
            self.x.min(o.x),
            self.y.min(o.y),
            self.right().max(o.right()),
            self.bottom().max(o.bottom()),
        )
    }
    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }
    /// Rounds each edge on its own, so neighbours that share an edge still do.
    pub fn round_edges(self) -> Rect {
        Rect::from_edges(
            self.x.round(),
            self.y.round(),
            self.right().round(),
            self.bottom().round(),
        )
    }
    pub fn lerp(self, o: Rect, t: f32) -> Rect {
        let f = |a: f32, b: f32| a + (b - a) * t;
        rect(
            f(self.x, o.x),
            f(self.y, o.y),
            f(self.w, o.w),
            f(self.h, o.h),
        )
    }
}

/// `p -> (a*x + c*y + tx, b*x + d*y + ty)`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Default for Affine {
    fn default() -> Self {
        Affine::IDENTITY
    }
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    pub fn translate(x: f32, y: f32) -> Affine {
        Affine {
            tx: x,
            ty: y,
            ..Affine::IDENTITY
        }
    }
    pub fn scale(x: f32, y: f32) -> Affine {
        Affine {
            a: x,
            d: y,
            ..Affine::IDENTITY
        }
    }
    pub fn rotate(radians: f32) -> Affine {
        let (s, c) = radians.sin_cos();
        Affine {
            a: c,
            b: s,
            c: -s,
            d: c,
            tx: 0.0,
            ty: 0.0,
        }
    }
    /// Applies `self` around `p` instead of around the origin.
    pub fn around(self, p: Vec2) -> Affine {
        Affine::translate(p.x, p.y) * self * Affine::translate(-p.x, -p.y)
    }
    pub fn apply(self, p: Vec2) -> Vec2 {
        vec2(
            self.a * p.x + self.c * p.y + self.tx,
            self.b * p.x + self.d * p.y + self.ty,
        )
    }
    pub fn det(self) -> f32 {
        self.a * self.d - self.b * self.c
    }
    /// A transform squashed flat has no inverse; it maps to nothing, so use identity.
    pub fn inverse(self) -> Affine {
        let det = self.det();
        if det.abs() < 1e-9 {
            return Affine::IDENTITY;
        }
        let i = 1.0 / det;
        let (a, b, c, d) = (self.d * i, -self.b * i, -self.c * i, self.a * i);
        Affine {
            a,
            b,
            c,
            d,
            tx: -(a * self.tx + c * self.ty),
            ty: -(b * self.tx + d * self.ty),
        }
    }
    pub fn is_axis_aligned(self) -> bool {
        self.b.abs() < 1e-6 && self.c.abs() < 1e-6
    }
    /// The smallest upright rectangle around the transformed one.
    pub fn apply_rect(self, r: Rect) -> Rect {
        let p0 = self.apply(r.origin());
        let p1 = self.apply(vec2(r.right(), r.bottom()));
        if self.is_axis_aligned() {
            return Rect::from_edges(
                p0.x.min(p1.x),
                p0.y.min(p1.y),
                p0.x.max(p1.x),
                p0.y.max(p1.y),
            );
        }
        let p2 = self.apply(vec2(r.right(), r.y));
        let p3 = self.apply(vec2(r.x, r.bottom()));
        Rect::from_edges(
            p0.x.min(p1.x).min(p2.x.min(p3.x)),
            p0.y.min(p1.y).min(p2.y.min(p3.y)),
            p0.x.max(p1.x).max(p2.x.max(p3.x)),
            p0.y.max(p1.y).max(p2.y.max(p3.y)),
        )
    }
}

impl Mul for Affine {
    type Output = Affine;
    /// `(m * n).apply(p) == m.apply(n.apply(p))`
    fn mul(self, n: Affine) -> Affine {
        Affine {
            a: self.a * n.a + self.c * n.b,
            b: self.b * n.a + self.d * n.b,
            c: self.a * n.c + self.c * n.d,
            d: self.b * n.c + self.d * n.d,
            tx: self.a * n.tx + self.c * n.ty + self.tx,
            ty: self.b * n.tx + self.d * n.ty + self.ty,
        }
    }
}

/// How one corner is shaped.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Corner {
    #[default]
    Square,
    Round(f32),
    /// The brand's cut: this many pixels wide and twice as tall (about 63 degrees).
    Cut(f32),
}

/// Corner shapes, clockwise from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners(pub [Corner; 4]);

impl Corners {
    pub const SQUARE: Corners = Corners([Corner::Square; 4]);

    pub const fn round(r: f32) -> Corners {
        Corners([Corner::Round(r); 4])
    }
    /// Panels and the player card: top left and bottom right.
    pub const fn cut(w: f32) -> Corners {
        Corners([
            Corner::Cut(w),
            Corner::Square,
            Corner::Cut(w),
            Corner::Square,
        ])
    }
    /// Primary buttons and podium plates: top left only.
    pub const fn cut_tl(w: f32) -> Corners {
        Corners([
            Corner::Cut(w),
            Corner::Square,
            Corner::Square,
            Corner::Square,
        ])
    }
    pub const fn cut_br(w: f32) -> Corners {
        Corners([
            Corner::Square,
            Corner::Square,
            Corner::Cut(w),
            Corner::Square,
        ])
    }
    pub const fn cut_all(w: f32) -> Corners {
        Corners([Corner::Cut(w); 4])
    }
    pub fn is_square(self) -> bool {
        self == Corners::SQUARE
    }
    /// The GPU form: a positive radius or a negative cut height, scaled to device pixels
    /// and kept inside a box of the given size.
    pub(crate) fn encode(self, scale: f32, w: f32, h: f32) -> [f32; 4] {
        self.0.map(|c| match c {
            Corner::Square => 0.0,
            Corner::Round(r) => (r * scale).min(w * 0.5).min(h * 0.5).max(0.0),
            Corner::Cut(c) => -(c * scale * 2.0).min(h).min(w * 2.0).max(0.0),
        })
    }
}
