//! Over the desk while a film runs: the rolls that are left, what the show has brought, and the coins
//! that fly there.

use aim_ui::prelude::*;
use ig_items::count;

use super::feature::{Feature, Note};
use super::monster::CLOUD;
use crate::pen::{Pen, Put, Ticket, hex, letters, number_wide};
use crate::spring::{clamp01, ease, lerp};

/// On the desk: the rolls that are left, and what the show has brought.
pub const ROLLS: Vec2 = vec2(300.0, 750.0);
pub const TOTAL: Vec2 = vec2(716.0, 748.0);
pub const NOTE: Vec2 = vec2(720.0, 560.0);
/// The number from the clouds meets the coins.
pub const HIT: f32 = 0.42;
/// A note flies to the desk.
pub const FLY: f32 = 0.26;

impl Feature {
    /// Over the desk, the cars and what flies.
    pub fn draw(&self, g: &mut Painter) {
        if self.desk.x > 0.01 {
            g.clipped(rect(160.0, 560.0, 1120.0, 236.0), Corners::SQUARE, |g| self.draw_desk(g));
        }
        if let Some(note) = &self.note {
            draw_note(g, note);
        }
        if let Some((n, t)) = self.plus.filter(|p| p.1 < 0.92) {
            let come = ease::back(clamp01(t / 0.22));
            let q = ease::cube(clamp01((t - 0.62) / 0.3));
            let (x, y) = (lerp(720.0, ROLLS.x + 90.0, q), lerp(385.0, ROLLS.y, q));
            g.shine(0xFFD48A, x, y, 300.0 * come * (1.0 - q), 0.8);
            g.figures(&format!("+{n}"), x, y, lerp(210.0, 70.0, q) * come, &[]);
        }
    }

    fn draw_desk(&self, g: &mut Painter) {
        let down = (1.0 - self.desk.x) * 120.0;
        let (x, y) = (ROLLS.x, ROLLS.y + down);
        let rot = -self.reel_turn.x * 0.63;
        g.put_as("film-reel", x, y, Put { s: 0.74, rot, ..Put::default() });
        let text = self.rolls.to_string();
        let w = number_wide(&text, 72.0);
        g.figures(&text, x + 58.0 + w / 2.0, y + 1.0, 72.0 * (1.0 + self.rolls_s.x * 0.05), &[]);
        let word = if self.rolls == 1 { "roll left" } else { "rolls left" };
        // Moved by parts of a pixel while it comes.
        g.at(x + 70.0 + w, y + 19.0, 0.0, (1.0, 1.0), |g| {
            g.words(word, letters(27.0), 0.0, 0.0, 0.0, hex(0xFFF0DC));
        });
        let size = 62.0 * (1.0 + self.total_s.x * 0.04);
        g.ticket(TOTAL.x, TOTAL.y + down, Ticket { rot: -0.015, ..Ticket::new(&count(self.total as u64), size) });
    }
}

fn draw_note(g: &mut Painter, note: &Note) {
    let hill = |k: f32| (k * std::f32::consts::PI).sin();
    let q = ease::square(clamp01((note.t - note.go) / FLY));
    let at = NOTE + (TOTAL - NOTE) * q - vec2(0.0, hill(q) * 46.0);
    let coins = if note.hit { note.coins } else { note.base };
    let size = if note.hit && note.times > 1 { 88.0 } else { 74.0 };
    let size = size * note.s.x.max(0.0) * (1.0 - q * 0.5);
    g.ticket(at.x, at.y, Ticket { rot: -0.03, ..Ticket::new(&format!("+{}", count(coins as u64)), size) });
    // The number comes from the clouds.
    let f = clamp01((note.t - HIT + 0.24) / 0.24);
    if !note.hit && f > 0.0 {
        let e = ease::square(f);
        let at = CLOUD + (NOTE + vec2(20.0, -10.0) - CLOUD) * e - vec2(0.0, hill(e) * 60.0);
        g.glow(0xDCFF8A, at.x, at.y, 130.0, 0.7);
        g.figures(&format!("x{}", note.times), at.x, at.y, 96.0 + hill(e) * 50.0, &[]);
    }
}
