//! Numbers that change all the time: a timer, a score, a frame counter.
//!
//! Every character of a style is shaped and rasterised once. Its advance is rounded to whole
//! device pixels, so a digit always uses the same bitmap wherever it stands.

use super::{Quad, TextEngine, TextStyle, collect, one_line};
use crate::text::glyphs::GlyphRef;

#[derive(Clone, Copy)]
pub(crate) struct Digit {
    ch: char,
    pub glyph: Option<GlyphRef>,
    /// Device pixels from the pen to the bitmap's origin.
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

pub struct NumberFace {
    style: TextStyle,
    scale: f32,
    digits: Vec<Digit>,
}

/// What a face knows before anything asks for more.
const COMMON: &str = "0123456789.,:-+%/ ";

impl TextEngine {
    /// The index of the face for a style, prepared on first use.
    pub(crate) fn number_face(&mut self, style: TextStyle, scale: f32) -> usize {
        let style = style.resolved();
        if let Some(i) = self
            .numbers
            .iter()
            .position(|f| f.style == style && f.scale == scale)
        {
            return i;
        }
        let mut face = NumberFace {
            style,
            scale,
            digits: Vec::with_capacity(64),
        };
        for ch in COMMON.chars() {
            face.digits.push(self.shape_digit(ch, style, scale));
        }
        if style.tabular {
            even(&mut face.digits);
        }
        self.numbers.push(face);
        self.numbers.len() - 1
    }

    /// Every character of every style that there is.
    pub(crate) fn number_letters(&self, scale: f32) -> Vec<(TextStyle, char)> {
        let faces = self.numbers.iter().filter(|f| f.scale == scale);
        faces
            .flat_map(|f| f.digits.iter().map(|d| (f.style, d.ch)))
            .collect()
    }

    fn shape_digit(&mut self, ch: char, style: TextStyle, scale: f32) -> Digit {
        self.shaped += 1;
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let len = s.len() as u32;
        let layout = one_line(self.build_layout(s, &[(len, style)]));
        let advance = (layout.full_width() * scale).round();
        let mut w = collect(&layout, 1, &mut self.glyphs);
        super::bind(&mut w, scale, &mut self.glyphs);
        let quad: Option<Quad> = w.quads.first().copied();
        Digit {
            ch,
            glyph: quad.map(|q| q.glyph),
            x: quad.map_or(0.0, |q| q.x),
            y: quad.map_or(0.0, |q| q.y),
            advance,
        }
    }

    pub(crate) fn digit(&mut self, face: usize, ch: char) -> Digit {
        if let Some(d) = self.numbers[face].digits.iter().find(|d| d.ch == ch) {
            return *d;
        }
        let (style, scale) = (self.numbers[face].style, self.numbers[face].scale);
        let d = self.shape_digit(ch, style, scale);
        self.numbers[face].digits.push(d);
        d
    }

    /// Width in device pixels.
    pub(crate) fn number_width(&mut self, face: usize, s: &str) -> f32 {
        s.chars().map(|c| self.digit(face, c).advance).sum()
    }
}

/// Not every font has figures of one width. Those of ours stand in the middle of equal cells, so
/// that a score does not shift when a 1 becomes a 2.
fn even(digits: &mut [Digit]) {
    let figures = || digits.iter().filter(|d| d.ch.is_ascii_digit());
    let wide = figures().fold(0.0, |w: f32, d| w.max(d.advance));
    for d in digits.iter_mut().filter(|d| d.ch.is_ascii_digit()) {
        d.x += ((wide - d.advance) * 0.5).floor();
        d.advance = wide;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_digits_stay_in_their_cells_without_reshaping() {
        let mut text = TextEngine::new(false);
        for px in [28.0, 40.0, 56.0] {
            let style = crate::theme::number(px);
            assert!(style.tabular);
            for scale in [0.8, 1.0, 2.0] {
                let face = text.number_face(style, scale);
                let before = text.shaped;
                let width = text.digit(face, '0').advance;
                for ch in '0'..='9' {
                    assert_eq!(text.digit(face, ch).advance, width);
                }
                assert_eq!(text.shaped, before);
            }
        }
    }
}
