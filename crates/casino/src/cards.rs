//! The deck in the hand of a machine. Its faces are painted beforehand, under the server's numbers.

use std::sync::OnceLock;

use aim_ui::prelude::*;

use crate::pen::{Pen, hex, rgba};
use crate::wire::Card;

pub const SIZE: Vec2 = vec2(124.0, 172.0);

/// How a card lies there.
#[derive(Clone, Copy, Debug)]
pub struct Lie {
    pub s: f32,
    pub rot: f32,
    /// 0 shows its back, 1 its face.
    pub flip: f32,
    /// Over the table: its shadow falls that much farther.
    pub high: f32,
    pub glow: f32,
}

impl Default for Lie {
    fn default() -> Lie {
        Lie { s: 1.0, rot: 0.0, flip: 1.0, high: 0.0, glow: 0.0 }
    }
}

fn face(card: Card) -> &'static str {
    static NAMES: OnceLock<Vec<String>> = OnceLock::new();
    NAMES.get_or_init(|| (0..52).map(|n| format!("card-{n}")).collect()).get(card as usize).map_or("card-back", |n| n)
}

/// A thick edge, and a soft shadow that says how high it is.
pub fn draw(g: &mut Painter, card: Card, x: f32, y: f32, how: Lie) {
    let Lie { s, rot, flip, high, glow } = how;
    let (w, h) = (SIZE.x * s, SIZE.y * s);
    let wide = if (0.0..1.0).contains(&flip) && flip > 0.0 {
        (flip * std::f32::consts::PI).cos().abs().max(0.03)
    } else {
        1.0
    };
    g.at(x + 5.0 + high * 0.5, y + 6.0 + high * 0.9, rot, (wide, 1.0), |g| {
        let r = rect(-w / 2.0 - high * 0.05, -h / 2.0, w + high * 0.1, h + high * 0.06);
        g.slab(r, 12.0 * s, rgba(0x1B0C2A, 0.34 / (1.0 + high * 0.02)));
    });
    g.at(x, y - high, rot, (wide, 1.0), |g| {
        let r = rect(-w / 2.0, -h / 2.0, w, h);
        if glow > 0.01 {
            g.slab(r.inset(-5.0), 15.0 * s, rgba(0xFFC71F, glow));
        }
        g.slab(r.translate(vec2(0.0, 3.4 * s)), 11.0 * s, hex(0xCDB99C));
        g.sheet(if flip >= 0.5 { face(card) } else { "card-back" }, r, 1.0);
    });
}
