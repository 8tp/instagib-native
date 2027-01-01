//! Shaping, wrapping and caching of text. A string is shaped once and its glyphs are
//! rasterised once per size; drawing it again only copies positions.

mod blur;
pub mod fonts;
pub mod glyphs;
mod mask;
pub mod number;

pub use fonts::Face;
pub use mask::Mask;

use crate::geom::{Vec2, vec2};
use glyphs::{GlyphRef, Glyphs};
use hashbrown::HashMap;
use parley::style::{
    FontFeature, FontWeight, FontWidth, Language, LineHeight, OverflowWrap, StyleProperty,
};
use parley::{FontContext, FontFeatures, Layout, LayoutContext, PositionedLayoutItem};
use std::borrow::Cow;
use std::hash::{BuildHasher, Hash, Hasher};

/// A string stays shaped until there are more than this, so that a page opened again an hour
/// later costs no more than it did a second later. All pages together have about a thousand.
const KEPT: usize = 4000;
/// How often there is a look at how many there are, and how old a string is before it can go.
const IDLE_SECONDS: f64 = 10.0;
/// Different wrap widths remembered per string.
const MAX_WRAPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub face: Face,
    /// Logical pixels.
    pub size: f32,
    /// 400 to 800; each face clamps to what it has.
    pub weight: f32,
    /// Requested width in percent. The bundled cuts are static.
    pub width: f32,
    /// A multiple of the size.
    pub line_height: f32,
    /// Extra space between letters, in ems. Ignored in Japanese.
    pub tracking: f32,
    /// Digits of equal width.
    pub tabular: bool,
    /// Keeps its line height in Japanese, which gets more room otherwise. For layouts that
    /// have to stand as they are, such as the player card.
    pub exact: bool,
}

impl TextStyle {
    pub const fn new(face: Face, size: f32, weight: f32) -> TextStyle {
        TextStyle {
            face,
            size,
            weight,
            width: 100.0,
            line_height: 1.5,
            tracking: 0.0,
            tabular: false,
            exact: false,
        }
    }
    pub const fn size(self, size: f32) -> TextStyle {
        TextStyle { size, ..self }
    }
    pub const fn weight(self, weight: f32) -> TextStyle {
        TextStyle { weight, ..self }
    }
    pub const fn line_height(self, line_height: f32) -> TextStyle {
        TextStyle {
            line_height,
            ..self
        }
    }
    pub const fn tracking(self, tracking: f32) -> TextStyle {
        TextStyle { tracking, ..self }
    }
    /// With the number width of the theme in use, where it is left to it.
    pub(crate) fn resolved(self) -> TextStyle {
        if self.width == crate::theme::NUMBER_WIDTH {
            // Wide uses the full-width sibling. Both cuts have tabular figures.
            if crate::theme::number_width() > 100.0 {
                return TextStyle {
                    face: Face::Body,
                    weight: 700.0,
                    width: 100.0,
                    ..self
                };
            }
            return TextStyle {
                width: 100.0,
                ..self
            };
        }
        self
    }
    fn bits(self) -> StyleBits {
        let f = [
            self.size,
            self.weight,
            self.width,
            self.line_height,
            self.tracking,
        ];
        (self.face, f.map(f32::to_bits), [self.tabular, self.exact])
    }
}

/// A style as something to look up.
type StyleBits = (Face, [u32; 5], [bool; 2]);

/// The interface language. It picks line-breaking rules, leading and Han glyph shapes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Lang {
    #[default]
    En,
    Ja,
}

/// A shaped string in the cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextId {
    index: u32,
    generation: u32,
}

/// One glyph before it is bound to a pixel grid.
struct Pen {
    instance: u32,
    glyph: u32,
    size: f32,
    x: f32,
    line: u16,
    span: u8,
    rise: f32,
}

/// One glyph on the pixel grid, relative to the text's origin.
#[derive(Clone, Copy)]
pub(crate) struct Quad {
    pub glyph: GlyphRef,
    pub x: f32,
    pub y: f32,
    pub line: u16,
    pub span: u8,
}

/// The string broken into lines for one width.
#[derive(Default)]
pub(crate) struct Wrap {
    key: (u32, u16),
    pub size: Vec2,
    pub line_widths: Vec<f32>,
    baselines: Vec<f32>,
    pens: Vec<Pen>,
    pub quads: Vec<Quad>,
    quads_scale: f32,
}

struct Entry {
    generation: u32,
    live: bool,
    key: u64,
    text: String,
    spans: Vec<(u32, TextStyle)>,
    lang: Lang,
    layout: Layout<u8>,
    min: f32,
    max: f32,
    wraps: Vec<Wrap>,
    last_used: f64,
}

pub struct TextEngine {
    pub(crate) fonts: FontContext,
    pub(crate) layouts: LayoutContext<u8>,
    pub glyphs: Glyphs,
    lang: Lang,
    by_key: HashMap<u64, u32>,
    entries: Vec<Entry>,
    free: Vec<u32>,
    pub(crate) numbers: Vec<number::NumberFace>,
    pub now: f64,
    last_sweep: f64,
    /// The baselines of `exact` styles.
    struts: HashMap<StyleBits, f32>,
    /// The fonts of [`Face::Own`] that were brought along.
    added: Vec<(String, &'static [u8])>,
    /// How many strings were ever shaped.
    pub shaped: u64,
}

impl TextEngine {
    /// `system_fonts` off gives the same result on every machine, for tests.
    pub fn new(system_fonts: bool) -> TextEngine {
        TextEngine {
            fonts: fonts::font_context(system_fonts),
            layouts: LayoutContext::new(),
            glyphs: Glyphs::default(),
            lang: Lang::En,
            by_key: HashMap::new(),
            entries: Vec::new(),
            free: Vec::new(),
            numbers: Vec::new(),
            now: 0.0,
            last_sweep: 0.0,
            struts: HashMap::new(),
            added: Vec::new(),
            shaped: 0,
        }
    }

    /// Brings a font along, for [`Face::Own`], once. Strings that were shaped without it stay as
    /// they are, so add it before a text asks for it.
    pub fn add_font(&mut self, family: &str, file: &'static [u8]) {
        if self.fonts.collection.family_id(family).is_none() {
            fonts::register(&mut self.fonts.collection, family, file);
            self.added.push((family.into(), file));
        }
    }

    /// From the top of a line of this style to its baseline, by its first font alone as in CSS:
    /// letters from other fonts do not move it. For styles that are `exact`.
    pub fn baseline(&mut self, style: TextStyle) -> f32 {
        let key = style.resolved().bits();
        if let Some(found) = self.struts.get(&key) {
            return *found;
        }
        let line = one_line(self.build_layout("H", &[(1, style.resolved())]));
        let down = line.get(0).map_or(0.0, |l| l.metrics().baseline);
        self.struts.insert(key, down);
        down
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }
    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    /// Finds or shapes a string made of differently styled pieces.
    pub fn shape(&mut self, spans: &[(&str, TextStyle)]) -> TextId {
        let mut h = self.by_key.hasher().build_hasher();
        self.lang.hash(&mut h);
        for (s, style) in spans {
            (s, style.resolved().bits()).hash(&mut h);
        }
        let key = h.finish();
        if let Some(&index) = self.by_key.get(&key) {
            let e = &mut self.entries[index as usize];
            if e.matches(spans, self.lang) {
                e.last_used = self.now;
                return TextId {
                    index,
                    generation: e.generation,
                };
            }
        }
        self.insert(key, spans)
    }

    fn insert(&mut self, key: u64, spans: &[(&str, TextStyle)]) -> TextId {
        self.shaped += 1;
        let text: String = spans.iter().map(|s| s.0).collect();
        let mut end = 0;
        let spans: Vec<(u32, TextStyle)> = spans
            .iter()
            .map(|(s, style)| {
                end += s.len() as u32;
                (end, style.resolved())
            })
            .collect();
        let mut layout = self.build_layout(&text, &spans);
        layout.break_all_lines(None);
        let widths = layout.calculate_content_widths();
        let mut entry = Entry {
            generation: 0,
            live: true,
            key,
            text,
            spans,
            lang: self.lang,
            max: layout.width().max(widths.max.min(layout.width())),
            min: widths.min,
            layout,
            wraps: Vec::new(),
            last_used: self.now,
        };
        let index = if let Some(i) = self.free.pop() {
            entry.generation = self.entries[i as usize].generation + 1;
            self.entries[i as usize] = entry;
            i
        } else {
            self.entries.push(entry);
            self.entries.len() as u32 - 1
        };
        self.by_key.insert(key, index);
        TextId {
            index,
            generation: self.entries[index as usize].generation,
        }
    }

    fn build_layout(&mut self, text: &str, spans: &[(u32, TextStyle)]) -> Layout<u8> {
        let (lang, kana) = (self.lang, text.chars().any(fonts::is_japanese));
        let mut b = self
            .layouts
            .ranged_builder(&mut self.fonts, text, 1.0, false);
        let first = spans
            .first()
            .map_or(TextStyle::new(Face::Body, 16.0, 400.0), |s| s.1);
        for p in properties(first, lang, kana) {
            b.push_default(p);
        }
        b.push_default(StyleProperty::OverflowWrap(OverflowWrap::BreakWord));
        let mut start = 0;
        for (i, (end, style)) in spans.iter().enumerate() {
            let range = start..*end as usize;
            start = *end as usize;
            b.push(StyleProperty::Brush(i as u8), range.clone());
            if *style != first {
                for p in properties(*style, lang, kana) {
                    b.push(p, range.clone());
                }
            }
        }
        b.build(text)
    }

    /// The strings of the last frame, each once, to count its words.
    #[doc(hidden)]
    pub fn on_screen(&self) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter(|e| e.live && e.last_used == self.now)
            .map(|e| e.text.as_str())
    }

    pub(crate) fn words(&self, id: TextId) -> &str {
        &self.entries[id.index as usize].text
    }

    fn entry(&mut self, id: TextId) -> &mut Entry {
        let e = &mut self.entries[id.index as usize];
        debug_assert_eq!(
            e.generation, id.generation,
            "a TextId was kept across frames"
        );
        e.last_used = self.now;
        e
    }

    /// Width of the longest unbreakable piece, and of the whole string on one line.
    pub fn widths(&mut self, id: TextId) -> (f32, f32) {
        let e = self.entry(id);
        (e.min, e.max)
    }

    pub fn measure(&mut self, id: TextId, width: f32, max_lines: u16) -> Vec2 {
        let w = self.wrap_index(id, width, max_lines);
        self.entry(id).wraps[w].size
    }

    /// Breaks the string for a width, or finds it done already. `max_lines` 0 means no limit;
    /// a cut-off last line ends in an ellipsis.
    pub(crate) fn wrap_index(&mut self, id: TextId, width: f32, max_lines: u16) -> usize {
        let e = self.entry(id);
        // A hair of slack: layout hands back the measured width with rounding error.
        let width = if width + 0.02 >= e.max {
            f32::INFINITY
        } else {
            width.max(0.0)
        };
        let key = (
            width.to_bits(),
            if width.is_finite() { max_lines } else { 0 },
        );
        if let Some(i) = e.wraps.iter().position(|w| w.key == key) {
            return i;
        }
        let mut wrap = self.break_lines(id, width, key.1);
        let exact = self.entry(id).one_exact_style();
        if let Some(style) = exact {
            let (first, tall) = (self.baseline(style), style.size * style.line_height);
            for (n, line) in wrap.baselines.iter_mut().enumerate() {
                *line = first + tall * n as f32;
            }
        }
        let e = self.entry(id);
        if e.wraps.len() == MAX_WRAPS {
            e.wraps.remove(0);
        }
        e.wraps.push(Wrap { key, ..wrap });
        e.wraps.len() - 1
    }

    fn break_lines(&mut self, id: TextId, width: f32, max_lines: u16) -> Wrap {
        let e = &mut self.entries[id.index as usize];
        e.layout.break_all_lines(width.is_finite().then_some(width));
        let limit = if max_lines == 0 {
            usize::MAX
        } else {
            max_lines as usize
        };
        if e.layout.len() <= limit && (width.is_infinite() || max_lines != 1 || e.max <= width) {
            return collect(&e.layout, usize::MAX, &mut self.glyphs);
        }
        // A single line is cut at a letter; it must not first break at a word.
        if max_lines == 1 {
            e.layout.break_all_lines(None);
        }
        let mut wrap = collect(&e.layout, limit - 1, &mut self.glyphs);
        let Some(line) = e.layout.get(limit - 1) else {
            return wrap;
        };
        let start = line.text_range().start;
        self.append_ellipsis_line(id, start, width, &mut wrap);
        wrap
    }

    /// Adds the text from `start` as one last line, shortened until it fits with its ellipsis.
    fn append_ellipsis_line(&mut self, id: TextId, start: usize, width: f32, wrap: &mut Wrap) {
        let e = &self.entries[id.index as usize];
        let style_at = |i: usize| e.spans.iter().position(|s| (s.0 as usize) > i).unwrap_or(0);
        let rest = e.text[start..].split('\n').next().unwrap_or("").to_owned();
        let spans = e.spans.clone();
        let last = style_at(start + rest.len().saturating_sub(1));
        let dots = self.build_layout("…", &[(3, spans[last].1)]);
        let dots_width = one_line(dots).width();
        let tail: Vec<_> = spans
            .iter()
            .map(|s| (s.0.saturating_sub(start as u32).min(rest.len() as u32), s.1))
            .collect();
        let full = one_line(self.build_layout(&rest, &tail));
        let keep = fitting_prefix(&full, width - dots_width);
        let kept = rest[..keep].trim_end();
        let text = format!("{kept}…");
        let cut: Vec<_> = tail
            .iter()
            .map(|s| {
                (
                    if s.0 as usize >= kept.len() {
                        text.len() as u32
                    } else {
                        s.0
                    },
                    s.1,
                )
            })
            .collect();
        let line = one_line(self.build_layout(&text, &cut));
        let mut end = collect(&line, usize::MAX, &mut self.glyphs);
        let row = wrap.line_widths.len() as u16;
        for pen in &mut end.pens {
            pen.line += row;
        }
        for b in &mut end.baselines {
            *b += wrap.size.y;
        }
        wrap.pens.append(&mut end.pens);
        wrap.baselines.append(&mut end.baselines);
        wrap.line_widths.append(&mut end.line_widths);
        wrap.size = vec2(wrap.size.x.max(end.size.x), wrap.size.y + end.size.y);
    }

    /// Binds a wrapped string to the pixel grid of a scale and returns it, ready to draw.
    pub(crate) fn placed(&mut self, id: TextId, wrap: usize, scale: f32) -> (&Wrap, &mut Glyphs) {
        let e = &mut self.entries[id.index as usize];
        e.last_used = self.now;
        let w = &mut e.wraps[wrap];
        if w.quads_scale != scale {
            bind(w, scale, &mut self.glyphs);
        }
        (&e.wraps[wrap], &mut self.glyphs)
    }

    /// Binds a layout owned by a text field.
    pub(crate) fn place_layout(&mut self, layout: &Layout<u8>, scale: f32) -> Wrap {
        let mut w = collect(layout, usize::MAX, &mut self.glyphs);
        bind(&mut w, scale, &mut self.glyphs);
        w
    }

    /// Drops the strings nobody drew for longest, once there are too many. Cheap: it only looks
    /// every few seconds.
    pub fn sweep(&mut self) {
        if self.now - self.last_sweep < IDLE_SECONDS {
            return;
        }
        self.last_sweep = self.now;
        let over = (self.entries.len() - self.free.len()).saturating_sub(KEPT);
        if over == 0 {
            return;
        }
        let idle = |e: &Entry| e.live && self.now - e.last_used > IDLE_SECONDS;
        let mut old: Vec<(f64, u32)> = (0..)
            .zip(&self.entries)
            .filter(|(_, e)| idle(e))
            .map(|(i, e)| (e.last_used, i))
            .collect();
        old.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in old.into_iter().take(over) {
            self.forget(i);
        }
    }

    fn forget(&mut self, index: u32) {
        let e = &mut self.entries[index as usize];
        e.live = false;
        e.wraps = Vec::new();
        e.layout = Layout::new();
        if self.by_key.get(&e.key) == Some(&index) {
            self.by_key.remove(&e.key);
        }
        self.free.push(index);
    }
}

impl Entry {
    /// The style of all of it, when that is one that has to stand as it is.
    fn one_exact_style(&self) -> Option<TextStyle> {
        let first = self.spans.first()?.1;
        (first.exact && self.spans.iter().all(|s| s.1 == first)).then_some(first)
    }

    fn matches(&self, spans: &[(&str, TextStyle)], lang: Lang) -> bool {
        let mut start = 0;
        self.lang == lang
            && self.spans.len() == spans.len()
            && self
                .spans
                .iter()
                .zip(spans)
                .all(|((end, style), (s, want))| {
                    let same = *style == want.resolved()
                        && self.text.get(start..*end as usize) == Some(*s);
                    start = *end as usize;
                    same
                })
            && start == self.text.len()
    }
}

/// The style as parley wants it, with the Japanese rules applied. `kana`: for a text with some.
pub(crate) fn properties(
    s: TextStyle,
    lang: Lang,
    kana: bool,
) -> impl Iterator<Item = StyleProperty<'static, u8>> {
    const TABULAR: &[FontFeature] = &[FontFeature::new(parley::setting::Tag::new(b"tnum"), 1)];
    let ja = lang == Lang::Ja && !s.exact;
    let leading = match s.face {
        Face::Display if ja && !s.tabular => s.line_height * 1.16,
        Face::Body if ja && !s.tabular => s.line_height * 1.12,
        _ => s.line_height,
    };
    const ZERO: &[FontFeature] = &[FontFeature::new(parley::setting::Tag::new(b"zero"), 1)];
    let features = match (s.face, s.tabular) {
        (_, true) => TABULAR,
        (Face::Display, false) => ZERO,
        _ => &[],
    };
    [
        StyleProperty::FontFamily(fonts::stack(s.face, kana)),
        StyleProperty::FontSize(s.size),
        StyleProperty::FontWeight(FontWeight::new(s.weight)),
        StyleProperty::FontWidth(FontWidth::from_percentage(s.width)),
        StyleProperty::LineHeight(LineHeight::FontSizeRelative(leading)),
        // Kana and kanji must not be pulled together.
        StyleProperty::LetterSpacing(s.tracking.max(if ja { 0.0 } else { -1.0 }) * s.size),
        // The narrow face's own space is too tight between bold words.
        StyleProperty::WordSpacing(if s.face == Face::Body { 0.05 * s.size } else { 0.0 }),
        StyleProperty::FontFeatures(FontFeatures::List(Cow::Borrowed(features))),
        // English is not named: the library keeps which font of the system stands in for a script only for
        // the languages it has a list of, and asks the system again for every other, each time. On Linux
        // that takes milliseconds.
        StyleProperty::Locale(ja.then(|| Language::parse("ja").ok()).flatten()),
    ]
    .into_iter()
}

fn one_line(mut layout: Layout<u8>) -> Layout<u8> {
    layout.break_all_lines(None);
    layout
}

/// How many bytes of a one-line layout fit into a width.
fn fitting_prefix(layout: &Layout<u8>, width: f32) -> usize {
    let (mut x, mut end) = (0.0, 0);
    let Some(line) = layout.get(0) else { return 0 };
    for run in line.runs() {
        for c in run.clusters() {
            x += c.advance();
            if x > width {
                return end;
            }
            end = c.text_range().end;
        }
    }
    end
}

/// Copies the glyphs of up to `limit` lines out of a layout.
fn collect(layout: &Layout<u8>, limit: usize, glyphs: &mut Glyphs) -> Wrap {
    let mut w = Wrap {
        quads_scale: -1.0,
        ..Wrap::default()
    };
    for (n, line) in layout.lines().take(limit).enumerate() {
        let m = line.metrics();
        w.baselines.push(m.baseline);
        w.line_widths.push(m.advance - m.hanging_advance);
        w.size.x = w.size.x.max(m.advance - m.hanging_advance);
        w.size.y += m.line_height;
        for item in line.items() {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let coords: Vec<i16> = run
                .run()
                .normalized_coords()
                .iter()
                .map(|c| c.to_bits())
                .collect();
            let instance = glyphs.instance(run.run().font(), &coords);
            let size = run.run().font_size();
            let span = run.style().brush;
            for g in run.positioned_glyphs() {
                w.pens.push(Pen {
                    instance,
                    glyph: g.id,
                    size,
                    x: g.x - m.offset,
                    line: n as u16,
                    span,
                    rise: g.y - m.baseline,
                });
            }
        }
    }
    w
}

fn bind(w: &mut Wrap, scale: f32, glyphs: &mut Glyphs) {
    w.quads.clear();
    w.quads_scale = scale;
    for p in &w.pens {
        let (glyph, x) = glyphs.glyph(p.instance, p.glyph, p.size * scale, p.x * scale);
        // Baselines sit on whole pixels, as in a browser; only x has sub-pixel phases.
        let y = (w.baselines[p.line as usize] * scale).round() + (p.rise * scale).round();
        w.quads.push(Quad {
            glyph,
            x,
            y,
            line: p.line,
            span: p.span,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLE: TextStyle = TextStyle::new(Face::Body, 14.0, 400.0);

    fn later(t: &mut TextEngine, seconds: f64) {
        t.now += seconds;
        t.sweep();
    }

    #[test]
    fn a_page_opened_again_an_hour_later_is_still_shaped() {
        let mut t = TextEngine::new(false);
        let first = t.shape(&[("Settings", STYLE)]);
        for _ in 0..6 {
            later(&mut t, 600.0);
        }
        assert_eq!((t.shape(&[("Settings", STYLE)]), t.shaped), (first, 1));
    }

    #[test]
    fn too_many_strings_lose_the_oldest_and_none_in_use() {
        let mut t = TextEngine::new(false);
        t.shape(&[("old", STYLE)]);
        t.now += 1.0;
        let used = t.shape(&[("in use", STYLE)]);
        for i in 0..KEPT - 1 {
            t.shape(&[(&i.to_string(), STYLE)]);
        }
        t.now += IDLE_SECONDS + 1.0;
        t.shape(&[("in use", STYLE)]);
        t.sweep();
        assert_eq!((t.entries.len(), t.free.len()), (KEPT + 1, 1));
        let shaped = t.shaped;
        assert_eq!((t.shape(&[("in use", STYLE)]), t.shaped), (used, shaped));
        t.shape(&[("old", STYLE)]);
        assert_eq!(
            (t.shaped, t.free.len()),
            (shaped + 1, 0),
            "its place is used again"
        );
    }
}
