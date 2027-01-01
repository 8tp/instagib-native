//! Recording what to draw. The `Painter` is the only way in; the GPU side reads the list.

pub mod atlas;
pub mod effects;
pub mod image;
pub(crate) mod list;
mod tips;
pub mod vector;

pub use image::{ImageData, ImageId, ImageState, Images};
pub use list::{EffectId, TextureId};
pub use vector::{Icon, Ink, Path};

use crate::color::Color;
use crate::geom::{Affine, Corners, Rect, Vec2, rect, vec2};
use crate::text::{TextEngine, TextId, TextStyle};
use atlas::Atlas;
use list::{Cmd, DrawList, GRADIENT, Instance, Kind, Stop, WHOLE};
use vector::Vectors;

/// Everything drawing needs besides the list itself.
pub struct Resources {
    pub text: TextEngine,
    pub images: Images,
    pub vectors: Vectors,
    pub(crate) masks: Atlas,
    pub(crate) colors: Atlas,
}

impl Resources {
    pub(crate) fn new(system_fonts: bool) -> Resources {
        Resources {
            text: TextEngine::new(system_fonts),
            images: Images::default(),
            vectors: Vectors::default(),
            masks: Atlas::new(1),
            colors: Atlas::new(4),
        }
    }
    /// Takes a picture in and packs it in every size, so that none is uploaded while something may not
    /// wait. One with the same key is replaced.
    pub fn ready(&mut self, key: &str, data: ImageData) -> ImageId {
        self.images.set(key, Some(data));
        let id = self.images.get(key);
        self.images.pack(id, &mut self.colors);
        id
    }
    pub(crate) fn set_time(&mut self, now: f64, keep_since: f64) {
        self.text.now = now;
        for a in [&mut self.masks, &mut self.colors] {
            a.now = now;
            a.keep_since = keep_since;
        }
    }
}

/// What a shape is filled with. Gradient points are fractions of the shape's box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    None,
    Solid(Color),
    Linear {
        from: Vec2,
        to: Vec2,
        stops: Stops,
    },
    Radial {
        center: Vec2,
        radius: f32,
        stops: Stops,
    },
}

impl Fill {
    pub fn vertical(top: Color, bottom: Color) -> Fill {
        Fill::Linear {
            from: vec2(0.0, 0.0),
            to: vec2(0.0, 1.0),
            stops: Stops::two(top, bottom),
        }
    }
    pub fn horizontal(left: Color, right: Color) -> Fill {
        Fill::Linear {
            from: vec2(0.0, 0.0),
            to: vec2(1.0, 0.0),
            stops: Stops::two(left, right),
        }
    }
}

impl From<Color> for Fill {
    fn from(c: Color) -> Fill {
        Fill::Solid(c)
    }
}

/// Up to four colour stops.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stops {
    list: [(f32, Color); 4],
    len: u8,
}

impl Stops {
    pub fn two(a: Color, b: Color) -> Stops {
        Stops::new(&[(0.0, a), (1.0, b)])
    }
    pub fn new(stops: &[(f32, Color)]) -> Stops {
        let mut list = [(0.0, Color::TRANSPARENT); 4];
        let len = stops.len().min(4);
        list[..len].copy_from_slice(&stops[..len]);
        Stops {
            list,
            len: len as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Border {
    pub width: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub offset: Vec2,
    /// The CSS blur radius.
    pub blur: f32,
    pub spread: f32,
    pub color: Color,
}

impl Shadow {
    pub const fn drop(y: f32, blur: f32, alpha: f32) -> Shadow {
        Shadow {
            offset: vec2(0.0, y),
            blur,
            spread: 0.0,
            color: Color::BLACK.alpha(alpha),
        }
    }
    pub const fn glow(blur: f32, color: Color) -> Shadow {
        Shadow {
            offset: Vec2::ZERO,
            blur,
            spread: 0.0,
            color,
        }
    }
}

/// Records shapes, text and pictures. Coordinates are logical pixels.
pub struct Painter<'a> {
    pub(crate) list: &'a mut DrawList,
    pub res: &'a mut Resources,
    /// Device pixels per logical pixel.
    pub scale: f32,
    pub now: f64,
}

impl Painter<'_> {
    /// Sees to it that so many shapes and letters fit, for a drawing that has more to show later,
    /// at a time when nothing may be allocated.
    pub fn room(&mut self, shapes: usize) {
        self.list
            .instances
            .reserve(shapes.saturating_sub(self.list.instances.len()));
        // A picture or a mask in between begins another draw call.
        const CALLS: usize = 8;
        self.list
            .cmds
            .reserve(CALLS.saturating_sub(self.list.cmds.len()));
        // Of one gradient: a clan's tag has at most nine colours.
        const STOPS: usize = 16;
        self.list
            .stops
            .reserve(STOPS.saturating_sub(self.list.stops.len()));
    }

    /// A rectangle on the device grid. Edges are rounded one by one so seams stay closed.
    fn snap(&self, r: Rect) -> Rect {
        r.scale(self.scale).round_edges()
    }
    /// One device pixel at least, whole pixels always.
    fn hairline(&self, w: f32) -> f32 {
        if w <= 0.0 {
            0.0
        } else {
            (w * self.scale + 0.01).floor().max(1.0)
        }
    }

    pub fn fill(&mut self, r: Rect, fill: impl Into<Fill>) {
        self.shape(r, Corners::SQUARE, fill, None);
    }

    pub fn shape(
        &mut self,
        r: Rect,
        corners: Corners,
        fill: impl Into<Fill>,
        border: Option<Border>,
    ) {
        let px = self.snap(r);
        let mut i = Instance {
            rect: [px.x, px.y, px.w, px.h],
            corners: corners.encode(self.scale, px.w, px.h),
            kind: Kind::Shape as u32,
            ..Instance::default()
        };
        if let Some(b) = border {
            i.params[0] = self.hairline(b.width);
            i.border = b.color.pack();
        }
        if self.set_fill(&mut i, fill.into(), px) || border.is_some() {
            self.list.push(i, None, None);
        }
    }

    /// Returns false when there is nothing to fill.
    fn set_fill(&mut self, i: &mut Instance, fill: Fill, px: Rect) -> bool {
        let (geometry, stops, radial) = match fill {
            Fill::None => return false,
            Fill::Solid(c) => {
                i.color = c.pack();
                return c.a > 0.0;
            }
            Fill::Linear { from, to, stops } => (
                [from.x * px.w, from.y * px.h, to.x * px.w, to.y * px.h],
                stops,
                0,
            ),
            Fill::Radial {
                center,
                radius,
                stops,
            } => (
                [
                    center.x * px.w,
                    center.y * px.h,
                    radius * px.w.max(px.h),
                    0.0,
                ],
                stops,
                1,
            ),
        };
        i.uv = geometry;
        i.kind |= GRADIENT;
        i.color = self.add_stops(&stops.list[..stops.len as usize]) | radial << 24;
        true
    }

    /// A box in a gradient of any number of stops, like CSS `linear-gradient`. `degrees` as
    /// there: 90 runs right, 180 down.
    pub fn gradient(&mut self, r: Rect, corners: Corners, degrees: f32, stops: &[(f32, Color)]) {
        let px = self.snap(r);
        let (from, to) = across(px.size(), degrees);
        let color = self.add_stops(stops);
        self.list.push(
            Instance {
                rect: [px.x, px.y, px.w, px.h],
                uv: [from.x, from.y, to.x, to.y],
                corners: corners.encode(self.scale, px.w, px.h),
                color,
                kind: Kind::Shape as u32 | GRADIENT,
                ..Instance::default()
            },
            None,
            None,
        );
    }

    /// Where the stops are, as an instance names them.
    fn add_stops(&mut self, stops: &[(f32, Color)]) -> u32 {
        self.list.room_for_stops(stops.len());
        let first = self.list.stops.len() as u32;
        self.list.stops.extend(stops.iter().map(|(at, c)| Stop {
            color: c.to_array(),
            at: [*at, 0.0, 0.0, 0.0],
        }));
        first | (stops.len() as u32) << 16
    }

    pub fn shadow(&mut self, r: Rect, corners: Corners, s: Shadow) {
        let px = self.snap(r.translate(s.offset).inset(-s.spread));
        // CSS defines the blur radius as twice the Gaussian's standard deviation.
        let sigma = (s.blur * 0.5 * self.scale).max(0.01);
        self.list.push(
            Instance {
                rect: [px.x, px.y, px.w, px.h],
                corners: corners.encode(self.scale, px.w, px.h),
                params: [sigma, 0.0, 0.0, 0.0],
                color: s.color.pack(),
                kind: Kind::Shadow as u32,
                ..Instance::default()
            },
            None,
            None,
        );
    }

    /// A straight stroke with flat ends.
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Color) {
        let s = self.scale;
        let half = (width * s * 0.5).max(0.5);
        let (x0, x1) = (a.x.min(b.x) * s, a.x.max(b.x) * s);
        let (y0, y1) = (a.y.min(b.y) * s, a.y.max(b.y) * s);
        self.list.push(
            Instance {
                rect: [
                    x0 - half,
                    y0 - half,
                    x1 - x0 + 2.0 * half,
                    y1 - y0 + 2.0 * half,
                ],
                uv: [a.x * s, a.y * s, b.x * s, b.y * s],
                corners: [a.x * s, a.y * s, b.x * s, b.y * s],
                params: [half, 0.0, 0.0, 0.0],
                color: color.pack(),
                kind: Kind::Line as u32,
                ..Instance::default()
            },
            None,
            None,
        );
    }

    /// One stroke through many points, with round joins and flat ends. No part of it lies on
    /// another, so it can be see-through. For lines that are new in every frame: nothing of them
    /// is kept.
    pub fn strand(&mut self, points: &[Vec2], width: f32, color: Color) {
        let (s, half) = (self.scale, (width * self.scale * 0.5).max(0.5));
        // Points on one spot have no direction between them.
        let next =
            |i: usize| (i + 1..points.len()).find(|j| (points[*j] - points[i]).length() * s > 0.02);
        let (mut before, mut i) = (None, 0);
        while let Some(j) = next(i) {
            let (a, b) = (points[i] * s, points[j] * s);
            // The points before and after it, or its own ends where there are none.
            let first = before.map_or(a, |h: usize| points[h] * s);
            let last = next(j).map_or(b, |k| points[k] * s);
            let low = vec2(a.x.min(b.x) - half, a.y.min(b.y) - half);
            self.list.push(
                Instance {
                    rect: [
                        low.x,
                        low.y,
                        (a.x - b.x).abs() + 2.0 * half,
                        (a.y - b.y).abs() + 2.0 * half,
                    ],
                    uv: [a.x, a.y, b.x, b.y],
                    corners: [first.x, first.y, last.x, last.y],
                    params: [half, 0.0, 0.0, 0.0],
                    color: color.pack(),
                    kind: Kind::Line as u32,
                    ..Instance::default()
                },
                None,
                None,
            );
            (before, i) = (Some(i), j);
        }
    }

    /// Part of a ring. Angles are turns, clockwise from the top.
    pub fn arc(
        &mut self,
        center: Vec2,
        radius: f32,
        width: f32,
        from: f32,
        sweep: f32,
        color: Color,
    ) {
        let s = self.scale;
        let r = radius * s;
        self.list.push(
            Instance {
                rect: [center.x * s - r, center.y * s - r, 2.0 * r, 2.0 * r],
                params: [width * s, from, sweep.clamp(-1.0, 1.0), 0.0],
                color: color.pack(),
                kind: Kind::Arc as u32,
                ..Instance::default()
            },
            None,
            None,
        );
    }

    /// Fills or strokes a path. Baked once per shape and scale: animate it with a transform,
    /// not by changing its points.
    pub fn path(&mut self, path: &Path, at: Vec2, ink: Ink, fill: impl Into<Fill>) {
        let origin = vec2((at.x * self.scale).round(), (at.y * self.scale).round());
        let Some(p) = self
            .res
            .vectors
            .path(path, ink, self.scale, &mut self.res.masks)
        else {
            return;
        };
        self.mask(p, origin, fill.into());
    }

    /// An icon fitted into a box. `color` paints everything the SVG leaves as `currentColor`.
    pub fn icon(&mut self, icon: Icon, r: Rect, color: Color) {
        let px = self.snap(r);
        if px.is_empty() {
            return;
        }
        // Flags reach past their box; a one-colour icon may keep its stroke ends.
        let clip = self.res.vectors.is_colored(icon);
        self.clipped_if(clip, r, Corners::SQUARE, |p| p.icon_layers(icon, px, color));
    }

    fn icon_layers(&mut self, icon: Icon, px: Rect, color: Color) {
        for layer in 0..self.res.vectors.layer_count(icon) {
            let res = &mut *self.res;
            let found = res
                .vectors
                .icon_layer(icon, layer, px.size(), self.scale, &mut res.masks);
            if let Some((placed, own, alpha)) = found {
                self.mask(
                    placed,
                    px.origin(),
                    Fill::Solid(own.map_or(color, |c| c.fade(color.a)).fade(alpha)),
                );
            }
        }
    }

    fn mask(&mut self, p: vector::Placed, origin: Vec2, fill: Fill) {
        let px = rect(
            origin.x + p.left,
            origin.y + p.top,
            p.spot.w as f32,
            p.spot.h as f32,
        );
        let mut i = Instance {
            rect: [px.x, px.y, px.w, px.h],
            // Gradients use `uv` for their geometry, so masks keep their texels in `corners`.
            corners: [p.spot.x as f32, p.spot.y as f32, px.w, px.h],
            kind: Kind::Mask as u32 | p.spot.page << 16,
            ..Instance::default()
        };
        if self.set_fill(&mut i, fill, px) {
            self.list.push(i, None, None);
        }
    }

    /// Shapes and draws one line of text with its top left at `at`.
    pub fn text(&mut self, s: &str, style: TextStyle, at: Vec2, color: Color) -> Vec2 {
        let id = self.res.text.shape(&[(s, style)]);
        self.shaped_text(id, rect(at.x, at.y, f32::INFINITY, 0.0), 0.0, 0, &[color]);
        self.res.text.measure(id, f32::INFINITY, 0)
    }

    /// Draws a shaped string wrapped to the width of `r`. `align` is 0 for left, 1 for right.
    /// `colors` has one entry per span; the last one repeats.
    pub fn shaped_text(
        &mut self,
        id: TextId,
        r: Rect,
        align: f32,
        max_lines: u16,
        colors: &[Color],
    ) {
        self.glyph_run(id, r, align, max_lines, colors, None);
    }

    /// The soft shadow of a string, like CSS `text-shadow`; its spread makes a dark edge.
    /// Made once per glyph.
    pub fn text_shadow(&mut self, id: TextId, r: Rect, align: f32, max_lines: u16, s: Shadow) {
        self.glyph_run(
            id,
            r.translate(s.offset),
            align,
            max_lines,
            &[s.color],
            Some(s),
        );
    }

    fn glyph_run(
        &mut self,
        id: TextId,
        r: Rect,
        align: f32,
        max_lines: u16,
        colors: &[Color],
        shadow: Option<Shadow>,
    ) {
        let scale = self.scale;
        let wrap = self.res.text.wrap_index(id, r.w, max_lines);
        let (x, y) = ((r.x * self.scale).round(), (r.y * self.scale).round());
        let res = &mut *self.res;
        let (wrap, glyphs) = res.text.placed(id, wrap, self.scale);
        for q in &wrap.quads {
            let free = if align > 0.0 {
                r.w - wrap.line_widths[q.line as usize]
            } else {
                0.0
            };
            let shift = if free.is_finite() {
                (free * align * self.scale).round()
            } else {
                0.0
            };
            let glyph = shadow.map_or(q.glyph, |s| {
                glyphs.shadow(q.glyph, s.blur * scale, s.spread * scale)
            });
            let Some(g) = glyphs.quad(glyph, &mut res.masks, &mut res.colors) else {
                continue;
            };
            let color = colors
                .get(q.span as usize)
                .or(colors.last())
                .copied()
                .unwrap_or_default();
            push_glyph(self.list, g, x + shift + q.x, y + q.y, color);
        }
    }

    /// Draws one line with a gradient across all of it, like CSS `background-clip: text`, but no
    /// letter is cut where it leans out of the box. It begins on the whole pixel at `at` and ends in
    /// an ellipsis at `width`. `over` is the box the gradient spans, from where the line begins;
    /// `degrees` its direction as in CSS: 180 runs down.
    pub fn gradient_text(
        &mut self,
        id: TextId,
        at: Vec2,
        width: f32,
        over: Rect,
        degrees: f32,
        stops: &[(f32, Color)],
    ) {
        let at = at * self.scale;
        let at = vec2(at.x.round(), at.y.round());
        let corner = at + vec2(over.x, over.y) * self.scale;
        let (from, to) = across(vec2(over.w, over.h) * self.scale, degrees);
        let (from, to) = (from + corner, to + corner);
        let geometry = [from.x, from.y, to.x, to.y];
        let color = self.add_stops(stops);
        let wrap = self.res.text.wrap_index(id, width, 1);
        let res = &mut *self.res;
        let (wrap, glyphs) = res.text.placed(id, wrap, self.scale);
        for q in &wrap.quads {
            let Some(g) = glyphs.quad(q.glyph, &mut res.masks, &mut res.colors) else {
                continue;
            };
            if g.color {
                push_glyph(self.list, g, at.x + q.x, at.y + q.y, Color::WHITE);
                continue;
            }
            let (x, y) = (at.x + q.x + g.left, at.y + q.y - g.top);
            let (w, h) = (g.spot.w as f32, g.spot.h as f32);
            let i = Instance {
                rect: [x, y, w, h],
                uv: [
                    geometry[0] - x,
                    geometry[1] - y,
                    geometry[2] - x,
                    geometry[3] - y,
                ],
                corners: [g.spot.x as f32, g.spot.y as f32, w, h],
                color,
                kind: Kind::Mask as u32 | GRADIENT | g.spot.page << 16,
                ..Instance::default()
            };
            self.list.push(i, None, None);
        }
    }

    pub(crate) fn wrap(&mut self, w: &crate::text::Wrap, at: Vec2, color: Color) {
        let (x, y) = ((at.x * self.scale).round(), (at.y * self.scale).round());
        for q in &w.quads {
            if let Some(g) =
                self.res
                    .text
                    .glyphs
                    .quad(q.glyph, &mut self.res.masks, &mut self.res.colors)
            {
                push_glyph(self.list, g, x + q.x, y + q.y, color);
            }
        }
    }

    /// Draws a number that changes often. After the first frame nothing is shaped, rasterised
    /// or allocated. Returns the width drawn, in logical pixels.
    pub fn number(&mut self, s: &str, style: TextStyle, at: Vec2, color: Color) -> f32 {
        self.number_run(s, style, at, color, None)
    }

    /// The soft edge or glow of a `number`, to be drawn before it.
    pub fn number_shadow(&mut self, s: &str, style: TextStyle, at: Vec2, shadow: Shadow) {
        self.number_run(s, style, at + shadow.offset, shadow.color, Some(shadow));
    }

    fn number_run(
        &mut self,
        s: &str,
        style: TextStyle,
        at: Vec2,
        color: Color,
        shadow: Option<Shadow>,
    ) -> f32 {
        let scale = self.scale;
        let face = self.res.text.number_face(style, self.scale);
        let start = (at.x * self.scale).round();
        let y = (at.y * self.scale).round();
        let mut x = start;
        for ch in s.chars() {
            let d = self.res.text.digit(face, ch);
            if let Some(glyph) = d.glyph {
                let res = &mut *self.res;
                let glyphs = &mut res.text.glyphs;
                let glyph = shadow.map_or(glyph, |s| {
                    glyphs.shadow(glyph, s.blur * scale, s.spread * scale)
                });
                if let Some(g) = res.text.glyphs.quad(glyph, &mut res.masks, &mut res.colors) {
                    push_glyph(self.list, g, x + d.x, y + d.y, color);
                }
            }
            x += d.advance;
        }
        (x - start) / self.scale
    }

    pub fn number_width(&mut self, s: &str, style: TextStyle) -> f32 {
        let face = self.res.text.number_face(style, self.scale);
        self.res.text.number_width(face, s) / self.scale
    }

    /// Draws a picture cropped to fill `r`, like CSS `object-fit: cover`.
    pub fn image(&mut self, id: ImageId, r: Rect, corners: Corners, opacity: f32) {
        let px = self.snap(r);
        let (iw, ih) = self.res.images.size(id);
        if iw == 0 || px.is_empty() {
            return;
        }
        let k = (px.w / iw as f32).max(px.h / ih as f32);
        let (full_w, full_h) = (iw as f32 * k, ih as f32 * k);
        let Some(s) = self
            .res
            .images
            .spot(id, full_w, full_h, &mut self.res.colors)
        else {
            return;
        };
        let (uw, uh) = (s.w as f32 * px.w / full_w, s.h as f32 * px.h / full_h);
        let (ux, uy) = (
            s.x as f32 + (s.w as f32 - uw) * 0.5,
            s.y as f32 + (s.h as f32 - uh) * 0.5,
        );
        self.list.push(
            Instance {
                rect: [px.x, px.y, px.w, px.h],
                uv: [ux, uy, uw, uh],
                corners: corners.encode(self.scale, px.w, px.h),
                color: Color::WHITE.alpha(opacity).pack(),
                kind: Kind::Image as u32 | s.page << 16,
                ..Instance::default()
            },
            None,
            None,
        );
    }

    /// Fills `r` with all of a picture. Where that is larger, whole pixels are repeated, the same
    /// on both sides of the middle.
    pub fn pixels(&mut self, id: ImageId, r: Rect, opacity: f32) {
        let px = self.snap(r);
        if px.is_empty() {
            return;
        }
        let res = &mut *self.res;
        let Some(s) = res.images.spot(id, px.w, px.h, &mut res.colors) else {
            return;
        };
        self.list.push(
            Instance {
                rect: [px.x, px.y, px.w, px.h],
                uv: [s.x, s.y, s.w, s.h].map(|v| v as f32),
                color: Color::WHITE.alpha(opacity).pack(),
                kind: Kind::Image as u32 | WHOLE | s.page << 16,
                ..Instance::default()
            },
            None,
            None,
        );
    }

    /// Draws a texture registered with the renderer, such as a live preview of the range.
    pub fn texture(&mut self, id: TextureId, r: Rect, corners: Corners, opacity: f32) {
        self.textured(
            Kind::Texture,
            Some(id),
            r,
            corners,
            Color::WHITE.alpha(opacity),
        );
    }

    /// Shows the renderer's blurred backdrop behind `r`, tinted.
    pub fn backdrop(&mut self, r: Rect, corners: Corners, tint: Color) {
        self.textured(Kind::Backdrop, None, r, corners, tint);
    }

    fn textured(
        &mut self,
        kind: Kind,
        id: Option<TextureId>,
        r: Rect,
        corners: Corners,
        color: Color,
    ) {
        let px = self.snap(r);
        let i = Instance {
            rect: [px.x, px.y, px.w, px.h],
            uv: [0.0, 0.0, 1.0, 1.0],
            corners: corners.encode(self.scale, px.w, px.h),
            color: color.pack(),
            kind: kind as u32,
            ..Instance::default()
        };
        self.list.push(i, None, id);
    }

    /// Runs a custom shader over `r`. What `params` and the colours mean is up to the shader.
    pub fn effect(
        &mut self,
        id: EffectId,
        r: Rect,
        corners: Corners,
        params: [f32; 4],
        a: Color,
        b: Color,
    ) {
        let px = self.snap(r);
        let i = Instance {
            rect: [px.x, px.y, px.w, px.h],
            uv: [(self.now % 3600.0) as f32, self.scale, 0.0, 0.0],
            corners: corners.encode(self.scale, px.w, px.h),
            params,
            color: a.pack(),
            border: b.pack(),
            ..Instance::default()
        };
        self.list.push(i, Some(id), None);
    }

    /// Runs `draw` moved, scaled or rotated. The transform is in logical pixels.
    pub fn transformed(&mut self, m: Affine, draw: impl FnOnce(&mut Self)) {
        self.push_transform(m, 1.0);
        draw(self);
        self.list.pop_ctx();
    }

    pub(crate) fn push_transform(&mut self, m: Affine, opacity: f32) {
        let mut ctx = self.list.ctx();
        let m = Affine {
            tx: m.tx * self.scale,
            ty: m.ty * self.scale,
            ..m
        };
        ctx.set_affine(ctx.affine() * m);
        ctx.opacity *= opacity;
        self.list.push_ctx(ctx);
    }

    pub fn clipped(&mut self, r: Rect, corners: Corners, draw: impl FnOnce(&mut Self)) {
        let px = self.snap(r);
        self.list.push_clip(px, corners, [0.0; 4], self.scale);
        draw(self);
        self.list.pop_ctx();
    }

    pub(crate) fn clipped_if(
        &mut self,
        yes: bool,
        r: Rect,
        c: Corners,
        draw: impl FnOnce(&mut Self),
    ) {
        if yes {
            self.clipped(r, c, draw)
        } else {
            draw(self)
        }
    }

    /// A bar along the inside of one side: left, top, right, bottom.
    pub(crate) fn edge(&mut self, r: Rect, side: usize, b: Border) {
        let px = self.snap(r);
        let w = self.hairline(b.width);
        let bar = match side {
            0 => rect(px.x, px.y, w, px.h),
            1 => rect(px.x, px.y, px.w, w),
            2 => rect(px.right() - w, px.y, w, px.h),
            _ => rect(px.x, px.bottom() - w, px.w, w),
        };
        self.fill(bar.scale(1.0 / self.scale), b.color);
    }

    /// Multiplies the alpha of everything drawn inside. Overlapping shapes show through each
    /// other; use `layer` when that matters.
    pub fn faded(&mut self, opacity: f32, draw: impl FnOnce(&mut Self)) {
        self.push_transform(Affine::IDENTITY, opacity);
        draw(self);
        self.list.pop_ctx();
    }

    /// What was drawn until now lies behind something that is not drawn here, and what follows lies over
    /// it. See [`crate::Renderer::render_behind`]. The last one of a frame counts, and none inside a
    /// layer.
    pub fn split(&mut self) {
        self.list.cmds.push(Cmd::Split);
    }

    /// True group opacity: draws into a texture first, then blends that once.
    pub fn layer(&mut self, bounds: Rect, opacity: f32, draw: impl FnOnce(&mut Self)) {
        self.begin_layer();
        draw(self);
        self.end_layer(bounds, opacity);
    }

    pub(crate) fn begin_layer(&mut self) {
        self.list.cmds.push(Cmd::BeginLayer);
        let ctx = self.list.ctx();
        self.list.push_ctx(list::Ctx {
            opacity: 1.0,
            ..ctx
        });
    }

    pub(crate) fn end_layer(&mut self, bounds: Rect, opacity: f32) {
        self.list.pop_ctx();
        let ctx = self.list.ctx();
        // The layer already sits in target pixels, so it is blended without the transform.
        let px = ctx
            .affine()
            .apply_rect(self.snap(bounds))
            .intersect(ctx.clip_rect());
        let mut flat = list::Ctx::ROOT;
        flat.opacity = ctx.opacity * opacity;
        self.list.push_ctx(flat);
        let ctx_index = self.list.ctx_index();
        self.list.instances.push(Instance {
            rect: [px.x, px.y, px.w, px.h],
            color: Color::WHITE.pack(),
            kind: Kind::Layer as u32,
            ctx: ctx_index,
            ..Instance::default()
        });
        let instance = self.list.instances.len() as u32 - 1;
        self.list.cmds.push(Cmd::EndLayer { instance });
        self.list.pop_ctx();
    }
}

/// The ends of a CSS gradient line through a box.
fn across(size: Vec2, degrees: f32) -> (Vec2, Vec2) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let half = ((size.x * sin).abs() + (size.y * cos).abs()) * 0.5;
    let (middle, way) = (size * 0.5, vec2(sin, -cos) * half);
    (middle + -way, middle + way)
}

fn push_glyph(
    list: &mut DrawList,
    g: crate::text::glyphs::GlyphQuad,
    x: f32,
    y: f32,
    color: Color,
) {
    let kind = if g.color { Kind::Image } else { Kind::Glyph };
    let color = if g.color {
        Color::WHITE.alpha(color.a)
    } else {
        color
    };
    let (w, h) = (g.spot.w as f32, g.spot.h as f32);
    list.push(
        Instance {
            rect: [x + g.left, y - g.top, w, h],
            uv: [g.spot.x as f32, g.spot.y as f32, w, h],
            color: color.pack(),
            kind: kind as u32 | g.spot.page << 16,
            ..Instance::default()
        },
        None,
        None,
    );
}
