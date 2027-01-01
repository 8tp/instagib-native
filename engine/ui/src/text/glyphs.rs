//! Glyph bitmaps: rasterised once per font, size and quarter-pixel phase.

mod warm;

pub use warm::Drawn;

use super::blur;
use crate::draw::atlas::{Atlas, SlotId, Spot};
use hashbrown::HashMap;
use parley::FontData;
use swash::scale::image::Content;
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::Vector;
use swash::{CacheKey, FontRef};

/// Horizontal positions within a pixel that get their own bitmap.
pub const PHASES: f32 = 4.0;

/// A font file at one point of its variation axes.
struct Instance {
    font: FontData,
    offset: u32,
    key: CacheKey,
    coords: Vec<i16>,
    /// The first with the same file, whose glyphs these are. Its own place if there is none.
    first: u32,
}

/// The list of a font's tables with a checksum of each: two files with the same one are the same.
fn tables(font: &FontData, offset: u32) -> Option<&[u8]> {
    let of = font.data.data().get(offset as usize..)?;
    let n = u16::from_be_bytes([*of.get(4)?, *of.get(5)?]);
    of.get(..12 + usize::from(n) * 16)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    instance: u32,
    glyph: u32,
    size: u32,
    phase: u8,
    /// Standard deviation of a shadow's blur, in sixteenths of a pixel.
    blur: u16,
    /// How far a shadow is grown before it is blurred, in quarters of a pixel.
    grow: u8,
}

struct Glyph {
    key: Key,
    slot: Option<SlotId>,
    left: i16,
    top: i16,
    color: bool,
    /// Spaces have nothing to draw and must not be rasterised over and over.
    empty: bool,
}

/// A stable handle: it outlives eviction, after which the glyph is drawn again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlyphRef(u32);

pub(crate) struct GlyphQuad {
    pub spot: Spot,
    pub left: f32,
    pub top: f32,
    pub color: bool,
}

#[derive(Default)]
pub struct Glyphs {
    instances: Vec<Instance>,
    by_key: HashMap<Key, u32>,
    glyphs: Vec<Glyph>,
    scaler: ScaleContext,
    image: swash::scale::image::Image,
    /// How many bitmaps were ever rasterised.
    pub rasterised: u64,
}

impl Glyphs {
    pub fn instance(&mut self, font: &FontData, coords: &[i16]) -> u32 {
        let same = |i: &Instance| {
            // A bundled font has one place in memory, whoever opened it.
            i.font.data.data().as_ptr() == font.data.data().as_ptr()
                && i.font.index == font.index
                && i.coords == coords
        };
        if let Some(i) = self.instances.iter().find(|i| same(i)) {
            return i.first;
        }
        let parsed = FontRef::from_index(font.data.data(), font.index as usize);
        let (offset, key) = parsed.map_or((0, CacheKey::new()), |f| (f.offset, f.key));
        // One of the system's has another place in memory for each `Ui` that opened it.
        let twin = |i: &&Instance| {
            i.coords == coords
                && tables(font, offset).is_some_and(|t| tables(&i.font, i.offset) == Some(t))
        };
        let first = self
            .instances
            .iter()
            .find(twin)
            .map_or(self.instances.len() as u32, |i| i.first);
        self.instances.push(Instance {
            font: font.clone(),
            offset,
            key,
            coords: coords.to_vec(),
            first,
        });
        first
    }

    /// `x` is the pen position in device pixels. Returns the glyph and the whole pixel it sits on.
    pub fn glyph(&mut self, instance: u32, glyph: u32, size: f32, x: f32) -> (GlyphRef, f32) {
        let snapped = (x * PHASES).round() / PHASES;
        let whole = snapped.floor();
        let phase = ((snapped - whole) * PHASES) as u8;
        (
            self.find(Key {
                instance,
                glyph,
                size: size.to_bits(),
                phase,
                blur: 0,
                grow: 0,
            }),
            whole,
        )
    }

    /// The same glyph as a shadow: grown by `spread` and blurred by a CSS blur radius of
    /// `blur`, both in device pixels.
    pub(crate) fn shadow(&mut self, g: GlyphRef, blur: f32, spread: f32) -> GlyphRef {
        let key = self.glyphs[g.0 as usize].key;
        // A wide blur hides sub-pixel positions, so all phases can share one bitmap.
        let phase = if blur > 4.0 { 0 } else { key.phase };
        self.find(Key {
            phase,
            blur: (blur * 8.0) as u16,
            grow: (spread * 4.0).round() as u8,
            ..key
        })
    }

    fn find(&mut self, key: Key) -> GlyphRef {
        if let Some(i) = self.by_key.get(&key) {
            return GlyphRef(*i);
        }
        let i = self.glyphs.len() as u32;
        self.glyphs.push(Glyph {
            key,
            slot: None,
            left: 0,
            top: 0,
            color: false,
            empty: false,
        });
        self.by_key.insert(key, i);
        GlyphRef(i)
    }

    /// The bitmap of a glyph, rasterising it if it has none yet or lost it.
    pub(crate) fn quad(
        &mut self,
        r: GlyphRef,
        masks: &mut Atlas,
        colors: &mut Atlas,
    ) -> Option<GlyphQuad> {
        let g = &self.glyphs[r.0 as usize];
        if g.empty {
            return None;
        }
        let atlas = if g.color { &mut *colors } else { &mut *masks };
        if let Some(spot) = g.slot.and_then(|s| atlas.get(s)) {
            return Some(GlyphQuad {
                spot,
                left: g.left as f32,
                top: g.top as f32,
                color: g.color,
            });
        }
        self.rasterise(r.0 as usize, masks, colors)
    }

    fn rasterise(
        &mut self,
        index: usize,
        masks: &mut Atlas,
        colors: &mut Atlas,
    ) -> Option<GlyphQuad> {
        let g = &mut self.glyphs[index];
        let inst = &self.instances[g.key.instance as usize];
        let size = f32::from_bits(g.key.size);
        let font = FontRef {
            data: inst.font.data.data(),
            offset: inst.offset,
            key: inst.key,
        };
        let mut scaler = self
            .scaler
            .builder(font)
            .size(size)
            .hint(false)
            .normalized_coords(&inst.coords)
            .build();
        let sources = [
            Source::ColorOutline(0),
            Source::ColorBitmap(StrikeWith::BestFit),
            Source::Outline,
        ];
        let mut render = Render::new(&sources);
        render.offset(Vector::new(g.key.phase as f32 / PHASES, 0.0));
        self.image.clear();
        self.rasterised += 1;
        // Font ids above 16 bits do not exist in any format we can load.
        let drawn = render.render_into(&mut scaler, g.key.glyph as u16, &mut self.image);
        let mut p = self.image.placement;
        let ink = drawn && p.width > 0 && p.height > 0;
        if ink && (g.key.blur, g.key.grow) != (0, 0) && self.image.content == Content::Mask {
            let (grow, sigma) = (g.key.grow as f32 / 4.0, g.key.blur as f32 / 16.0);
            let (data, pad) = blur::shadow(&self.image.data, p.width, p.height, grow, sigma);
            self.image.data = data;
            p.width += 2 * pad;
            p.height += 2 * pad;
            p.left -= pad as i32;
            p.top += pad as i32;
        }
        if !ink {
            g.empty = true;
            return None;
        }
        g.color = self.image.content == Content::Color;
        if g.color {
            premultiply(&mut self.image.data);
        }
        let atlas = if g.color { colors } else { masks };
        g.slot = atlas.insert(p.width, p.height, &self.image.data);
        (g.left, g.top) = (p.left as i16, p.top as i16);
        let spot = atlas.get(g.slot?)?;
        Some(GlyphQuad {
            spot,
            left: p.left as f32,
            top: p.top as f32,
            color: g.color,
        })
    }
}

fn premultiply(texels: &mut [u8]) {
    for p in texels.as_chunks_mut::<4>().0 {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
}
