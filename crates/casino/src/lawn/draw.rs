//! What is to be seen on the lawn.

use aim_ui::prelude::*;
use ig_items::count;

use super::layout::{PEEK, SIGN, TILE, middle};
use super::{Lawn, Piece};
use crate::pen::{Pen, Put, hex, letters, rgba};
use crate::spring::{clamp01, ease, lerp};

/// How long a lifted piece flies.
const POP: f32 = 0.3;
/// The turf was painted this wide.
const S: f32 = TILE.x / 94.0;
/// Which of the four pictures of turf lies where.
const TURF: [&str; 9] = ["turf-0", "turf-2", "turf-1", "turf-0", "turf-2", "turf-0", "turf-3", "turf-0", "turf-2"];
const HOLE: u32 = 0x140818;

/// From hundredths.
fn times(v: i64) -> String {
    if v >= 100_000 { format!("x{}", count((v / 100) as u64)) } else { format!("x{}.{:02}", v / 100, v % 100) }
}

/// Every third one is a gear.
fn gear(i: usize) -> bool {
    (i * 7).is_multiple_of(3)
}

impl Lawn {
    pub(super) fn paint(&self, g: &mut Painter) {
        let t = self.base.t;
        // Your robot looks over the fence: drawn first, then the fence once more over it.
        let y = PEEK.y + self.peek.x * 0.6 + (t * 1.4).sin() * 1.5;
        let rot = self.look.x * 0.07 + self.peek.v * 0.0002;
        g.put_as("you-peek", PEEK.x + self.look.x * 10.0, y, Put { rot, ..Put::default() });
        g.clipped(rect(PEEK.x - 140.0, 128.0, 280.0, 160.0), Corners::SQUARE, |g| g.put("lawn", 720.0, 405.0));
        self.signs(g);
        for (i, p) in self.pieces.iter().enumerate() {
            self.piece(g, p, i);
        }
        for (i, p) in self.pieces.iter().enumerate().filter(|(_, p)| p.open && p.t <= POP * 1.7) {
            flying(g, i, p.t / POP);
        }
        if let Some((at, t)) = self.boom.filter(|b| b.1 < 0.3) {
            let k = t / 0.3;
            g.shine(0xFFD48A, at.x, at.y, 90.0 + k * 260.0, 1.0 - k);
            g.shine(0xFFFFFF, at.x, at.y, 60.0 + k * 120.0, (1.0 - k) * (1.0 - k));
        }
        self.base.bits.draw(g);
        if let Some(w) = &self.taken {
            g.shine(0xFFB45C, 507.0, 420.0, 340.0 * w.s.x, 0.5);
            g.figures(&format!("+{}", count(w.now.max(1) as u64)), 507.0, 420.0, 124.0 * w.s.x, &[]);
        }
    }

    fn piece(&self, g: &mut Painter, p: &Piece, i: usize) {
        let Vec2 { x, y } = middle(i);
        let t = self.base.t;
        if !p.open {
            let turf = TURF[(i * 5 + 2) % TURF.len()];
            return g.put_as(turf, x, y + 26.0 - self.lift[i].x, Put { s: S, ..Put::default() });
        }
        g.put_as("pit", x, y + 6.0, Put { s: S * 0.98, ..Put::default() });
        let k = p.s.x;
        if p.t < 0.1 || k < 0.02 {
            return;
        }
        if self.boom.is_some() && p.mine && !p.asleep {
            return g.oval(x, y + 4.0, (33.0, 22.0), 0.0, rgba(HOLE, 0.72));
        }
        let sway = (t * 2.4 + i as f32).sin();
        g.oval(x + 2.0, y + 16.0, (21.0 * k, 8.0 * k), 0.0, rgba(HOLE, 0.42));
        if p.mine {
            let wakes = !p.asleep && p.t > 0.28;
            let shakes = if wakes { (t * 90.0).sin() * 1.6 } else { 0.0 };
            if wakes {
                g.shine(0xFF4A2A, x, y - 6.0, 66.0, 0.55 + 0.35 * (t * 40.0).sin());
            }
            let (name, s) = if wakes { ("mine-awake", 1.1) } else { ("mine-asleep", 0.94) };
            return g.put_as(name, x + shakes, y + 18.0, Put { s: k * s, ..Put::default() });
        }
        let (name, light, rot) =
            if gear(i) { ("gear", 0xFFB43C, (t * 1.1 + i as f32).sin() * 0.12) } else { ("battery", 0x6FE0C0, 0.0) };
        g.shine(light, x, y - 6.0, 58.0, 0.42 + 0.1 * sway);
        g.put_as(name, x, y + 16.0 - sway * 1.6, Put { s: k * 1.08, rot, ..Put::default() });
    }

    fn signs(&self, g: &mut Painter) {
        let s = 1.0 + self.sign.x * 0.03;
        let over = self.over;
        g.at(SIGN.x, SIGN.y + 14.0, -0.012, (s, s), |g| {
            let now = if over { "Boom!".to_owned() } else { times(self.now) };
            let size = if now.len() > 6 { 66.0 } else { 84.0 };
            g.label(&now, letters(size), 0.0, -20.0, hex(if over { 0xC0432E } else { 0x241630 }));
            let coins = if over { 0 } else { (self.bet * self.now / 100) as u64 };
            let ink = hex(if over { 0x7D6063 } else { 0xC0432E });
            g.label(&format!("{} coins", count(coins)), letters(32.0), 0.0, 42.0, ink);
        });
        g.at(SIGN.x, SIGN.y + 162.0, 0.02, (1.0, 1.0), |g| {
            let next = if self.taken.is_some() { "Taken".to_owned() } else { format!("Next  {}", times(self.next)) };
            g.label(&next, letters(38.0), 0.0, 1.0, hex(0x1F6D68));
        });
    }
}

/// The turf that was lifted turns over in the air and is gone. `k`: how far it is.
fn flying(g: &mut Painter, i: usize, k: f32) {
    let Vec2 { x, y } = middle(i);
    let side = if i % 2 == 1 { k } else { -k };
    let how = Put {
        s: S * lerp(1.0, 0.72, clamp01(k)),
        rot: side * 1.1,
        a: 1.0 - ease::square(clamp01((k - 0.9) / 0.8)),
        ..Put::default()
    };
    g.put_as("turf-0", x + side * 46.0, y + 26.0 - (k * 150.0 - k * k * 72.0), how);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_pays_is_said_as_it_is() {
        assert_eq!([111, 2320, 99_999, 123_456].map(times), ["x1.11", "x23.20", "x999.99", "x1,234"]);
    }
}
