//! A line of text as a bitmap of its own, for whoever draws it without a `Ui`.

use super::{TextEngine, TextStyle};
use crate::draw::atlas::Atlas;

/// How much of each pixel is letter, row by row. As large as the line is.
pub struct Mask {
    pub width: u32,
    pub height: u32,
    pub ink: Vec<u8>,
}

impl Mask {
    /// Opens the fonts for it: something for another thread.
    pub fn of(text: &str, style: TextStyle) -> Mask {
        let mut engine = TextEngine::new(false);
        let mut layout = engine.build_layout(text, &[(text.len() as u32, style.resolved())]);
        layout.break_all_lines(None);
        let line = engine.place_layout(&layout, 1.0);
        let (width, height) = (line.size.x.ceil() as u32, line.size.y.ceil() as u32);
        let mut mask = Mask {
            width,
            height,
            ink: vec![0; width as usize * height as usize],
        };
        let (mut letters, mut colors) = (Atlas::new(1), Atlas::new(4));
        for quad in &line.quads {
            let Some(glyph) = engine.glyphs.quad(quad.glyph, &mut letters, &mut colors) else {
                continue;
            };
            let spot = glyph.spot;
            let at = [quad.x + glyph.left, quad.y - glyph.top].map(|v| v as i32);
            let drawn = letters.uploads.iter().find(|u| {
                u.page == spot.page && [u.x + 1, u.y + 1] == [u32::from(spot.x), u32::from(spot.y)]
            });
            let Some(up) = drawn else { continue };
            for row in 0..u32::from(spot.h) {
                let from = up.start + (row as usize + 1) * up.pitch + 1;
                mask.add(
                    at[0],
                    at[1] + row as i32,
                    &letters.bytes[from..from + usize::from(spot.w)],
                );
            }
        }
        mask
    }

    /// A row of a letter. What reaches out of the line is cut off.
    fn add(&mut self, x: i32, y: i32, row: &[u8]) {
        if !(0..self.height as i32).contains(&y) {
            return;
        }
        for (x, ink) in (x..)
            .zip(row)
            .filter(|(x, _)| (0..self.width as i32).contains(x))
        {
            let to = &mut self.ink[y as usize * self.width as usize + x as usize];
            *to = to.saturating_add(*ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn every_letter_of_a_line_is_in_it() {
        let mask = Mask::of("AIMPERION", theme::TITLE.size(60.0).line_height(1.0));
        let column =
            |x: u32| (0..mask.height).any(|y| mask.ink[(y * mask.width + x) as usize] > 128);
        let letters = (1..mask.width)
            .filter(|x| column(*x) && !column(x - 1))
            .count()
            + usize::from(column(0));
        assert_eq!((letters, mask.height), (9, 60), "{} wide", mask.width);
    }
}
