//! Paths and SVG icons, rasterised once per size into the mask atlas.

use super::atlas::{Atlas, SlotId, Spot};
use super::tips::tips;
use crate::color::Color;
use crate::geom::{Affine, Rect, Vec2, rect, vec2};
use hashbrown::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};
use swash::zeno::{self, Cap, Command, Join, Mask, PathBuilder, PathData, Stroke, Transform};

/// Parts of an icon smaller than this many device pixels are not drawn. The arms on Spain's
/// flag are five hundred shapes, which beside a name fill five pixels and took 10 ms to draw.
const SPECK: f32 = 0.25;

/// An outline made of lines and curves, in logical pixels.
#[derive(Clone, Default, PartialEq)]
pub struct Path {
    commands: Vec<Command>,
}

impl Path {
    pub fn new() -> Path {
        Path::default()
    }
    /// Reads the `d` attribute of an SVG path.
    pub fn svg(d: &str) -> Path {
        Path {
            commands: arcs_apart(d).as_str().commands().collect(),
        }
    }
    pub fn move_to(mut self, x: f32, y: f32) -> Path {
        self.commands.move_to([x, y]);
        self
    }
    pub fn line_to(mut self, x: f32, y: f32) -> Path {
        self.commands.line_to([x, y]);
        self
    }
    pub fn curve_to(mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) -> Path {
        self.commands.curve_to([x1, y1], [x2, y2], [x, y]);
        self
    }
    pub fn close(mut self) -> Path {
        self.commands.close();
        self
    }
    pub fn circle(c: Vec2, r: f32) -> Path {
        let mut commands = Vec::new();
        commands.add_circle([c.x, c.y], r);
        Path { commands }
    }
    pub fn rect(r: Rect) -> Path {
        let mut commands = Vec::new();
        commands.add_rect([r.x, r.y], r.w, r.h);
        Path { commands }
    }
    pub fn polyline(points: impl IntoIterator<Item = Vec2>) -> Path {
        let mut path = Path::new();
        for (i, p) in points.into_iter().enumerate() {
            path = if i == 0 {
                path.move_to(p.x, p.y)
            } else {
                path.line_to(p.x, p.y)
            };
        }
        path
    }
    pub fn polygon(points: impl IntoIterator<Item = Vec2>) -> Path {
        Path::polyline(points).close()
    }
    fn transformed(mut self, m: Affine) -> Path {
        let t = Transform::new(m.a, m.b, m.c, m.d, m.tx, m.ty);
        for c in &mut self.commands {
            *c = c.transform(&t);
        }
        self
    }
    /// The box around every point, control points included.
    fn bounds(&self) -> Rect {
        let (mut min, mut max) = (
            vec2(f32::INFINITY, f32::INFINITY),
            vec2(f32::NEG_INFINITY, f32::NEG_INFINITY),
        );
        let mut add = |p: zeno::Point| {
            (min.x, min.y) = (min.x.min(p.x), min.y.min(p.y));
            (max.x, max.y) = (max.x.max(p.x), max.y.max(p.y));
        };
        for c in &self.commands {
            match *c {
                Command::MoveTo(p) | Command::LineTo(p) => add(p),
                Command::QuadTo(a, p) => [a, p].into_iter().for_each(&mut add),
                Command::CurveTo(a, b, p) => [a, b, p].into_iter().for_each(&mut add),
                Command::Close => {}
            }
        }
        if min.x > max.x {
            Rect::default()
        } else {
            rect(min.x, min.y, max.x - min.x, max.y - min.y)
        }
    }
    fn hash(&self, h: &mut impl Hasher) {
        for c in &self.commands {
            let (tag, points): (u8, [zeno::Point; 3]) = match *c {
                Command::MoveTo(p) => (0, [p; 3]),
                Command::LineTo(p) => (1, [p; 3]),
                Command::QuadTo(a, p) => (2, [a, p, p]),
                Command::CurveTo(a, b, p) => (3, [a, b, p]),
                Command::Close => (4, [zeno::Point::ZERO; 3]),
            };
            tag.hash(h);
            for p in points {
                p.x.to_bits().hash(h);
                p.y.to_bits().hash(h);
            }
        }
    }
}

/// How a path becomes ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Fill,
    FillEvenOdd,
    /// Square caps and mitred joins, the house style.
    Stroke(f32),
    RoundStroke(f32),
}

impl Ink {
    fn key(self) -> (u8, u32) {
        match self {
            Ink::Fill => (0, 0),
            Ink::FillEvenOdd => (1, 0),
            Ink::Stroke(w) => (2, w.to_bits()),
            Ink::RoundStroke(w) => (3, w.to_bits()),
        }
    }
}

/// A coverage bitmap and where its top left sits relative to the path's origin.
struct Baked {
    slot: Option<SlotId>,
    left: i32,
    top: i32,
}

pub(crate) struct Placed {
    pub spot: Spot,
    pub left: f32,
    pub top: f32,
}

/// An SVG drawing. The name identifies it, so keep names unique.
#[derive(Clone, Copy, Debug)]
pub struct Icon {
    pub name: &'static str,
    pub svg: &'static str,
}

impl Icon {
    pub const fn new(name: &'static str, svg: &'static str) -> Icon {
        Icon { name, svg }
    }
}

impl PartialEq for Icon {
    fn eq(&self, o: &Icon) -> bool {
        self.name == o.name
    }
}

/// Shapes of one colour and strength. `None` means the colour the icon is drawn with.
struct IconLayer {
    color: Option<Color>,
    /// The second tone of an icon is its own colour, weaker.
    alpha: f32,
    shapes: Vec<(Path, Ink)>,
}

struct IconArt {
    view: Rect,
    /// Strokes keep their width in logical pixels at any icon size.
    fixed_stroke: bool,
    layers: Vec<IconLayer>,
}

impl IconArt {
    fn plain(&self) -> bool {
        self.view.w == 24.0 && self.layers.iter().all(|l| l.color.is_none())
    }
}

#[derive(Default)]
pub struct Vectors {
    baked: HashMap<u64, Baked>,
    icons: HashMap<&'static str, IconArt>,
    scratch: zeno::Scratch,
    /// How many masks were ever rasterised.
    pub rasterised: u64,
    /// The icons among them.
    pub(crate) drawn: Vec<IconAt>,
    /// And the paths, no more than `PATHS`: some are never the same twice.
    pub(crate) paths: Vec<PathAt>,
}

const PATHS: usize = 500;

/// A path with its ink and the scale.
#[derive(Clone)]
pub(crate) struct PathAt(Path, Ink, f32);

/// One colour of an icon at a size in device pixels, and the scale.
#[derive(Clone, Copy, Debug)]
pub(crate) struct IconAt(Icon, usize, Vec2, f32);

impl Vectors {
    /// The mask for a path at a scale, in device pixels around the path's own origin.
    pub(crate) fn path(
        &mut self,
        path: &Path,
        ink: Ink,
        scale: f32,
        atlas: &mut Atlas,
    ) -> Option<Placed> {
        let mut h = self.baked.hasher().build_hasher();
        path.hash(&mut h);
        (ink.key(), scale.to_bits()).hash(&mut h);
        let key = h.finish();
        if let Some(p) = self.lookup(key, atlas) {
            return p;
        }
        if self.paths.len() < PATHS {
            self.paths.push(PathAt(path.clone(), ink, scale));
        }
        let shapes = [(path, ink, scale)];
        self.bake(key, &shapes, Affine::scale(scale, scale), atlas)
    }

    /// True for drawings with colours of their own, such as flags.
    pub(crate) fn is_colored(&mut self, icon: Icon) -> bool {
        self.art(icon).layers.iter().any(|l| l.color.is_some())
    }

    pub(crate) fn layer_count(&mut self, icon: Icon) -> usize {
        self.art(icon).layers.len()
    }

    /// One colour of an icon with its strength, fitted into a box of the given device size.
    pub(crate) fn icon_layer(
        &mut self,
        icon: Icon,
        layer: usize,
        size: Vec2,
        scale: f32,
        atlas: &mut Atlas,
    ) -> Option<(Placed, Option<Color>, f32)> {
        // The theme draws the plain icons, on their grid of 24, finer or bolder.
        let bold = if self.art(icon).plain() {
            crate::theme::icon_stroke() / 2.0
        } else {
            1.0
        };
        let box_key = [size.x, size.y, scale, bold].map(f32::to_bits);
        let key = self.baked.hasher().hash_one((icon.name, layer, box_key));
        let art = self.art(icon);
        let IconLayer { color, alpha, .. } = art.layers[layer];
        if let Some(p) = self.lookup(key, atlas) {
            return Some((p?, color, alpha));
        }
        self.drawn.push(IconAt(icon, layer, size, scale));
        let art = self.icons.remove(icon.name)?;
        let k = (size.x / art.view.w).min(size.y / art.view.h);
        let m = Affine::translate(
            (size.x - art.view.w * k) * 0.5 - art.view.x * k,
            (size.y - art.view.h * k) * 0.5 - art.view.y * k,
        ) * Affine::scale(k, k);
        let stroke_scale = if art.fixed_stroke { scale } else { k } * bold;
        let seen = |p: &Path, ink: Ink| {
            let b = p.bounds();
            !matches!(ink, Ink::Fill | Ink::FillEvenOdd) || b.w * b.h * k * k >= SPECK
        };
        let shapes: Vec<_> = (art.layers[layer].shapes.iter())
            .filter(|(p, ink)| seen(p, *ink))
            .map(|(p, ink)| (p, *ink, stroke_scale))
            .collect();
        let placed = self.bake(key, &shapes, m, atlas);
        self.icons.insert(icon.name, art);
        Some((placed?, color, alpha))
    }

    pub(crate) fn ready(&mut self, IconAt(icon, layer, size, scale): IconAt, atlas: &mut Atlas) {
        self.icon_layer(icon, layer, size, scale, atlas);
    }
    pub(crate) fn path_ready(&mut self, PathAt(path, ink, scale): PathAt, atlas: &mut Atlas) {
        self.path(&path, ink, scale, atlas);
    }

    /// `Some(None)` is a path known to be empty.
    fn lookup(&mut self, key: u64, atlas: &mut Atlas) -> Option<Option<Placed>> {
        let b = self.baked.get(&key)?;
        let Some(slot) = b.slot else {
            return Some(None);
        };
        let spot = atlas.get(slot)?;
        Some(Some(Placed {
            spot,
            left: b.left as f32,
            top: b.top as f32,
        }))
    }

    fn bake(
        &mut self,
        key: u64,
        shapes: &[(&Path, Ink, f32)],
        m: Affine,
        atlas: &mut Atlas,
    ) -> Option<Placed> {
        self.rasterised += u64::from(!shapes.is_empty());
        let t = Transform::new(m.a, m.b, m.c, m.d, m.tx, m.ty);
        let mut masks = Vec::with_capacity(shapes.len());
        for (path, ink, stroke_scale) in shapes {
            let mut mask = Mask::with_scratch(&path.commands[..], &mut self.scratch);
            mask.transform(Some(t));
            set_ink(&mut mask, *ink, *stroke_scale);
            let (data, place) = mask.render();
            if place.width > 0 && place.height > 0 {
                masks.push((data, place));
            }
            if let Ink::Stroke(w) = ink {
                let tips = tips(&path.commands, m, w * stroke_scale);
                if !tips.is_empty() {
                    masks.push(Mask::with_scratch(&tips[..], &mut self.scratch).render());
                }
            }
        }
        let (w, h, left, top, data) = merge_masks(masks);
        let slot = if w > 0 {
            atlas.insert(w, h, &data)
        } else {
            None
        };
        self.baked.insert(key, Baked { slot, left, top });
        Some(Placed {
            spot: atlas.get(slot?)?,
            left: left as f32,
            top: top as f32,
        })
    }

    fn art(&mut self, icon: Icon) -> &IconArt {
        self.icons
            .entry(icon.name)
            .or_insert_with(|| parse_svg(icon.svg))
    }
}

fn set_ink<D: PathData>(mask: &mut Mask<'_, '_, D>, ink: Ink, scale: f32) {
    let stroke = |w: f32, cap: Cap, join: Join| {
        let mut s = Stroke::new(w * scale);
        // The width is already in device pixels, so the transform must leave it alone.
        s.cap(cap).join(join).miter_limit(10.0).scale = false;
        s
    };
    match ink {
        Ink::Fill => mask.style(zeno::Fill::NonZero),
        Ink::FillEvenOdd => mask.style(zeno::Fill::EvenOdd),
        Ink::Stroke(w) => mask.style(stroke(w, Cap::Square, Join::Miter)),
        Ink::RoundStroke(w) => mask.style(stroke(w, Cap::Round, Join::Round)),
    };
}

/// Lays masks of one colour over each other, so overlaps don't darken when it is translucent.
fn merge_masks(masks: Vec<(Vec<u8>, zeno::Placement)>) -> (u32, u32, i32, i32, Vec<u8>) {
    let left = masks.iter().map(|m| m.1.left).min().unwrap_or(0);
    let top = masks.iter().map(|m| m.1.top).min().unwrap_or(0);
    let right = masks
        .iter()
        .map(|m| m.1.left + m.1.width as i32)
        .max()
        .unwrap_or(0);
    let bottom = masks
        .iter()
        .map(|m| m.1.top + m.1.height as i32)
        .max()
        .unwrap_or(0);
    let (w, h) = ((right - left) as u32, (bottom - top) as u32);
    let mut out = vec![0u8; (w * h) as usize];
    for (data, p) in &masks {
        for y in 0..p.height {
            for x in 0..p.width {
                let at = ((y as i32 + p.top - top) as u32 * w + (x as i32 + p.left - left) as u32)
                    as usize;
                let (a, b) = (out[at] as u32, data[(y * p.width + x) as usize] as u32);
                out[at] = (a + b - (a * b + 127) / 255) as u8;
            }
        }
    }
    (w, h, left, top, out)
}

#[derive(Clone, Copy)]
struct SvgStyle {
    fill: Option<Option<Color>>,
    stroke: Option<Option<Color>>,
    alpha: f32,
    width: f32,
    round: bool,
    even_odd: bool,
    transform: Affine,
}

/// Reads the plain part of SVG: paths, basic shapes, groups, transforms and flat colours.
fn parse_svg(svg: &str) -> IconArt {
    let empty = IconArt {
        view: rect(0.0, 0.0, 24.0, 24.0),
        fixed_stroke: false,
        layers: Vec::new(),
    };
    let Ok(doc) = roxmltree::Document::parse(svg) else {
        debug_assert!(false, "unreadable SVG: {svg}");
        return empty;
    };
    let root = doc.root_element();
    let view = root
        .attribute("viewBox")
        .map(numbers)
        .filter(|v| v.len() == 4);
    let mut art = IconArt {
        view: view.map_or(empty.view, |v| rect(v[0], v[1], v[2], v[3])),
        fixed_stroke: root.attribute("vector-effect") == Some("non-scaling-stroke"),
        layers: Vec::new(),
    };
    let base = SvgStyle {
        fill: Some(None),
        stroke: None,
        alpha: 1.0,
        width: 1.0,
        round: false,
        even_odd: false,
        transform: Affine::IDENTITY,
    };
    walk_svg(root, base, &mut art.layers);
    art
}

fn walk_svg(node: roxmltree::Node, parent: SvgStyle, layers: &mut Vec<IconLayer>) {
    if matches!(
        node.tag_name().name(),
        "defs" | "clipPath" | "mask" | "marker" | "symbol"
    ) {
        return;
    }
    let style = svg_style(node, parent);
    if let Some(path) = svg_shape(node) {
        let path = path.transformed(style.transform);
        let k = style.transform.det().abs().sqrt();
        if let Some(color) = style.fill {
            let ink = if style.even_odd {
                Ink::FillEvenOdd
            } else {
                Ink::Fill
            };
            add_shape(layers, color, style.alpha, path.clone(), ink);
        }
        if let Some(color) = style.stroke {
            let w = style.width * k;
            add_shape(
                layers,
                color,
                style.alpha,
                path,
                if style.round {
                    Ink::RoundStroke(w)
                } else {
                    Ink::Stroke(w)
                },
            );
        }
    }
    for child in node.children().filter(|c| c.is_element()) {
        walk_svg(child, style, layers);
    }
}

fn add_shape(layers: &mut Vec<IconLayer>, color: Option<Color>, alpha: f32, path: Path, ink: Ink) {
    match layers.last_mut() {
        Some(l) if l.color == color && l.alpha == alpha => l.shapes.push((path, ink)),
        _ => layers.push(IconLayer {
            color,
            alpha,
            shapes: vec![(path, ink)],
        }),
    }
}

fn svg_style(node: roxmltree::Node, mut s: SvgStyle) -> SvgStyle {
    let paint = |v: &str| match v {
        "none" => None,
        "currentColor" => Some(None),
        "black" => Some(Some(Color::BLACK)),
        "white" => Some(Some(Color::WHITE)),
        "red" => Some(Some(Color::hex(0xFF0000))),
        hex => Some(Color::parse(hex)),
    };
    if let Some(v) = node.attribute("fill") {
        s.fill = paint(v);
    }
    if let Some(v) = node.attribute("stroke") {
        s.stroke = paint(v);
    }
    if let Some(v) = node
        .attribute("opacity")
        .and_then(|v| v.parse::<f32>().ok())
    {
        s.alpha *= v.clamp(0.0, 1.0);
    }
    if let Some(v) = node.attribute("stroke-width").and_then(|v| v.parse().ok()) {
        s.width = v;
    }
    if let Some(v) = node.attribute("stroke-linecap") {
        s.round = v == "round";
    }
    if let Some(v) = node.attribute("fill-rule") {
        s.even_odd = v == "evenodd";
    }
    if let Some(v) = node.attribute("transform") {
        s.transform = s.transform * svg_transform(v);
    }
    s
}

fn svg_shape(node: roxmltree::Node) -> Option<Path> {
    let n = |name: &str| {
        node.attribute(name)
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
    };
    let points = || {
        let v = numbers(node.attribute("points").unwrap_or(""));
        v.as_chunks::<2>()
            .0
            .iter()
            .map(|p| vec2(p[0], p[1]))
            .collect::<Vec<_>>()
    };
    match node.tag_name().name() {
        "path" => Some(Path::svg(node.attribute("d")?)),
        "circle" => Some(Path::circle(vec2(n("cx"), n("cy")), n("r"))),
        "ellipse" => Some(
            Path::circle(Vec2::ZERO, 1.0)
                .transformed(Affine::translate(n("cx"), n("cy")) * Affine::scale(n("rx"), n("ry"))),
        ),
        "rect" => Some(Path::rect(rect(n("x"), n("y"), n("width"), n("height")))),
        "line" => Some(
            Path::new()
                .move_to(n("x1"), n("y1"))
                .line_to(n("x2"), n("y2")),
        ),
        "polyline" => Some(Path::polyline(points())),
        "polygon" => Some(Path::polygon(points())),
        _ => None,
    }
}

/// Gives every arc of an SVG path a letter of its own, and spaces between its numbers. The library
/// that reads them stops at the second of two that share one.
fn arcs_apart(d: &str) -> String {
    let mut out = String::with_capacity(d.len() + 16);
    let mut rest = d;
    while let Some(i) = rest.find(['a', 'A']) {
        let letter = &rest[i..=i];
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        while let Some((arc, after)) = one_arc(rest) {
            out.push_str(letter);
            for number in arc {
                out.push_str(number);
                out.push(' ');
            }
            rest = after;
        }
    }
    out + rest
}

/// The seven numbers of an arc, and what follows them. The two flags are one digit each.
fn one_arc(mut d: &str) -> Option<([&str; 7], &str)> {
    let mut arc = [""; 7];
    for (i, number) in arc.iter_mut().enumerate() {
        d = d.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == ',');
        let end = match i {
            3 | 4 => usize::from(d.starts_with(['0', '1'])),
            _ => number_end(d),
        };
        if end == 0 {
            return None;
        }
        (*number, d) = d.split_at(end);
    }
    Some((arc, d))
}

fn number_end(d: &str) -> usize {
    let digits = |from: usize| {
        let all = d[from..].bytes().take_while(u8::is_ascii_digit);
        from + all.count()
    };
    let sign = usize::from(d.starts_with(['+', '-']));
    let whole = digits(sign);
    let end = if d[whole..].starts_with('.') {
        digits(whole + 1)
    } else {
        whole
    };
    if end - sign == usize::from(end > whole) {
        return 0;
    }
    end
}

fn svg_transform(v: &str) -> Affine {
    let mut out = Affine::IDENTITY;
    for part in v.split(')') {
        let Some((name, args)) = part.split_once('(') else {
            continue;
        };
        let a = numbers(args);
        let at = |i: usize| a.get(i).copied();
        let m = match name.trim().trim_start_matches(',').trim() {
            "translate" => Affine::translate(at(0).unwrap_or(0.0), at(1).unwrap_or(0.0)),
            "scale" => Affine::scale(at(0).unwrap_or(1.0), at(1).or(at(0)).unwrap_or(1.0)),
            "rotate" => Affine::rotate(at(0).unwrap_or(0.0).to_radians())
                .around(vec2(at(1).unwrap_or(0.0), at(2).unwrap_or(0.0))),
            "matrix" if a.len() == 6 => Affine {
                a: a[0],
                b: a[1],
                c: a[2],
                d: a[3],
                tx: a[4],
                ty: a[5],
            },
            _ => Affine::IDENTITY,
        };
        out = out * m;
    }
    out
}

fn numbers(s: &str) -> Vec<f32> {
    s.split(|c: char| c.is_whitespace() || c == ',')
        .filter_map(|v| v.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_by_name_are_colours() {
        let svg = r#"<svg viewBox="0 0 2 2"><path fill="red" d="M0 0h2v2H0z"/></svg>"#;
        assert!(Vectors::default().is_colored(Icon::new("red test", svg)));
        let plain = r#"<svg viewBox="0 0 2 2"><path fill="currentColor" d="M0 0h2v2H0z"/></svg>"#;
        assert!(!Vectors::default().is_colored(Icon::new("plain test", plain)));
    }

    #[test]
    fn every_bundled_icon_draws_at_menu_size() {
        let (mut v, mut atlas) = (Vectors::default(), Atlas::new(1));
        for &icon in crate::icons::ALL {
            let count = v.layer_count(icon);
            assert!(count > 0, "{}", icon.name);
            for layer in 0..count {
                let result = v.icon_layer(icon, layer, vec2(16.0, 16.0), 1.0, &mut atlas);
                assert!(result.is_some(), "{} layer {layer}", icon.name);
            }
        }
    }

    #[test]
    fn a_second_tone_is_a_layer_of_its_own() {
        let svg = r#"<svg viewBox="0 0 24 24" fill="currentColor"><path opacity=".5" d="M0 0H9V24H0Z"/><path d="M12 0H24V24H12Z"/></svg>"#;
        let icon = Icon::new("two tones test", svg);
        let (mut v, mut atlas) = (Vectors::default(), Atlas::new(1));
        assert!(!v.is_colored(icon));
        let mut tone = |l| {
            v.icon_layer(icon, l, vec2(16.0, 16.0), 1.0, &mut atlas)
                .unwrap()
        };
        // The second time it comes from the atlas.
        for _ in 0..2 {
            assert_eq!([tone(0).2, tone(1).2], [0.5, 1.0]);
            assert_eq!([tone(0).1, tone(1).1], [None, None]);
        }
        assert_eq!(v.layer_count(icon), 2);
    }

    #[test]
    fn arcs_that_share_a_letter_are_drawn_too() {
        let path = |d| Path::svg(d).commands;
        let both = path("M13 1a12 12 0 1 0 0 24 12 12 0 0 0 0-24zm0 4v1");
        assert_eq!(both, path("M13 1a12 12 0 1 0 0 24a12 12 0 0 0 0-24zm0 4v1"));
        assert!(
            matches!(both.last(), Some(Command::LineTo(p)) if (p.x, p.y) == (13.0, 6.0)),
            "{both:?}"
        );
        // Flags need nothing between them and what follows, and a letter may be far away.
        assert_eq!(
            path("M0 0A5,5 0 01.5.5-3 4 9 1 1-1-2L1 1"),
            path("M0 0A5,5 0 0 1 .5 .5A-3 4 9 1 1 -1 -2L1 1")
        );
        assert_eq!(path("M0 0l1 1 2 2"), path("M0 0l1 1l2 2"));
    }

    #[test]
    fn an_ellipse_is_as_wide_and_high_as_it_says() {
        let svg = r#"<svg viewBox="0 0 24 24"><ellipse cx="12" cy="10" rx="8" ry="3"/></svg>"#;
        let art = parse_svg(svg);
        let b = art.layers[0].shapes[0].0.bounds();
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        assert!(near(b.x, 4.0) && near(b.y, 7.0) && near(b.w, 16.0) && near(b.h, 6.0));
    }

    #[test]
    fn what_nobody_can_see_is_not_drawn() {
        let svg = r#"<svg viewBox="0 0 640 480"><path fill="red" d="M0 0h640v480H0z"/><path fill="black" d="M9 9h8v8H9z"/></svg>"#;
        let drawn = |w: f32, h: f32| {
            let (mut v, mut atlas) = (Vectors::default(), Atlas::new(1));
            let icon = Icon::new("speck test", svg);
            (0..2)
                .filter(|l| {
                    v.icon_layer(icon, *l, vec2(w, h), 1.0, &mut atlas)
                        .is_some()
                })
                .count()
        };
        assert_eq!(drawn(19.0, 14.0), 1);
        assert_eq!(drawn(640.0, 480.0), 2);
    }
}
