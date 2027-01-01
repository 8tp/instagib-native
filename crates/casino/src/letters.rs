//! A letter board: one or two words that fall into place, letter by letter.

use aim_ui::prelude::*;

use crate::pen::{Pen, hex, letters};
use crate::spring::{clamp01, ease};

type Line = Vec<(String, u32)>;

const STYLE: TextStyle = TextStyle { tracking: 1.6 / 38.0, ..letters(38.0) };

pub struct Letters {
    now: Line,
    was: Line,
    t: f32,
}

impl Default for Letters {
    fn default() -> Letters {
        Letters { now: Vec::new(), was: Vec::new(), t: 9.0 }
    }
}

impl Letters {
    /// What it says from now on, and in which colours.
    pub fn say<const N: usize>(&mut self, line: [(String, u32); N]) {
        self.was = std::mem::replace(&mut self.now, line.into());
        self.t = 0.0;
    }

    /// Without falling.
    pub fn stand(&mut self) {
        self.t = 9.0;
    }

    /// The second part alone, while it is counted.
    pub fn second(&mut self, text: String) {
        if let Some((old, _)) = self.now.get_mut(1) {
            *old = text;
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.t += dt;
    }

    /// `pads`: left of the first part and right of the second. `base`: the line they stand on, from above.
    pub fn draw(&self, g: &mut Painter, r: Rect, pads: (f32, f32), base: f32) {
        let t = self.t;
        g.clipped(r, Corners::SQUARE, |g| {
            let comes = |i: f32| (1.0 - ease::back(clamp01((t - 0.05 - i * 0.014) / 0.2))) * -46.0;
            draw_line(g, &self.now, r, pads, base, comes);
            if t < 0.6 {
                let goes = |i: f32| ease::square(clamp01((t - i * 0.01) / 0.14)) * 50.0;
                draw_line(g, &self.was, r, pads, base, goes);
            }
        });
    }
}

/// None of the letters stands quite straight. `down`: how far the n-th one is off its place.
fn draw_line(g: &mut Painter, line: &Line, r: Rect, pads: (f32, f32), base: f32, down: impl Fn(f32) -> f32) {
    let mut i = 0;
    for (j, (text, color)) in line.iter().enumerate() {
        let own = g.measure(text, STYLE);
        let mut x = match j {
            _ if line.len() == 1 => 720.0 - own / 2.0,
            0 => r.x + pads.0,
            _ => r.right() - pads.1 - own,
        };
        for c in text.chars() {
            let tilt = ((c as u32 * 7 + i * 13) % 5) as f32 - 2.0;
            let y = r.y + base + tilt * 0.32 + down(i as f32);
            let mut letter = [0; 4];
            let letter = c.encode_utf8(&mut letter);
            let w = g.measure(letter, STYLE);
            // Moved by parts of a pixel while it falls into place.
            g.at(x, y, 0.0, (1.0, 1.0), |g| {
                g.words(letter, STYLE, 0.0, 0.0, 0.0, hex(*color));
            });
            x += w;
            i += 1;
        }
    }
}
