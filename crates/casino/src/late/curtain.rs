//! The curtain in front of the screen: two halves that gather in folds at the sides, and the lamps of
//! the cars on it.

use aim_ui::prelude::*;

use super::layout::{GLASS, car_x};
use crate::book::book;
use crate::pen::{Pen, Put, rgba};
use crate::spring::{clamp01, ease, lerp, soon};

const SLICES: usize = 30;

#[derive(Default)]
pub struct Curtain {
    /// 0 is away, 1 closed.
    at: f32,
    from: f32,
    to: f32,
    t: f32,
    dur: f32,
    v: f32,
    sway: f32,
    pub lamps: [f32; 5],
}

impl Curtain {
    pub fn draws(&mut self, to: f32, dur: f32) {
        (self.from, self.to, self.t, self.dur) = (self.at, to, 0.0, dur);
    }

    pub fn there(&self) -> bool {
        self.at > 0.004
    }

    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        let was = self.at;
        self.at = if self.dur > 0.0 { lerp(self.from, self.to, ease::in_out(clamp01(self.t / self.dur))) } else { 0.0 };
        let v = if dt > 0.0 { (self.at - was) / dt } else { 0.0 };
        self.v = lerp(self.v, v, soon(9.0, dt));
        self.sway += dt * (1.1 + self.v.abs() * 5.0);
    }

    pub fn draw(&self, g: &mut Painter) {
        if !self.there() {
            return;
        }
        for side in [-1.0, 1.0] {
            self.half(g, side);
        }
        // Dark at the top, and wherever no lamp reaches.
        let lit = self.lamps.iter().copied().fold(0.0, f32::max);
        let dark = |a: f32| rgba(0x180422, a * self.at);
        g.down(GLASS, &[(0.0, dark(0.62)), (0.45, dark(0.34)), (1.0, dark(0.5 - lit * 0.36))]);
        for (i, on) in self.lamps.iter().enumerate().filter(|(_, on)| **on >= 0.01) {
            for s in [-38.0, 38.0] {
                g.shine(0xFFD48A, car_x(i) + s, GLASS.bottom() - 74.0, 168.0, on * 0.34 * self.at);
                g.shine(0xFFF0C8, car_x(i) + s, GLASS.bottom() - 62.0, 84.0, on * 0.4 * self.at);
            }
        }
        let down = (1.0 - ease::out(clamp01(self.at * 1.6))) * 70.0;
        g.put_as("valance", 724.0, GLASS.y - 5.0 - down, Put { s: 0.965, ..Put::default() });
    }

    /// `side`: -1 for the left one.
    fn half(&self, g: &mut Painter, side: f32) {
        let Some(own) = book().pic("curtain").map(|p| p.whole) else { return };
        let (top, h) = (GLASS.y - 10.0, GLASS.h + 12.0);
        let wide = self.at * (GLASS.w / 2.0 + 9.0);
        let left = side < 0.0;
        let edge = if left { GLASS.x - 4.0 } else { GLASS.right() + 4.0 };
        let mut a = 0.0;
        for i in 0..SLICES {
            let f = (i + 1) as f32 / SLICES as f32;
            // The cloth follows the hand that pulls it: the inner edge first.
            let b = wide * (f + (f * 15.0 - self.sway * 5.0).sin() * 0.012 - self.v * (1.0 - f) * f * 0.09);
            let lift = (self.sway * 1.7 + f * 8.0).sin() * 1.4 + self.v.abs() * f * 5.0;
            let (x, w) = (if left { edge + a } else { edge - b }, (b - a).max(0.5) + 0.7);
            // The whole cloth as wide as it has to be for this slice of it to fit.
            let n = if left { i } else { SLICES - 1 - i };
            g.at(x, top - lift, 0.0, (1.0, 1.0), |g| {
                g.clipped(rect(0.0, 0.0, w, h), Corners::SQUARE, |g| {
                    let scale = (w * SLICES as f32 / own.w, h / own.h);
                    g.at(-(n as f32) * w, 0.0, 0.0, scale, |g| {
                        g.sheet("curtain", rect(0.0, 0.0, own.w, own.h), 1.0);
                    });
                });
            });
            a = b;
        }
        // Its inner edge throws a shadow on what is behind.
        if self.at < 0.99 {
            let x = edge - side * wide;
            let (dark, none) = (rgba(0x100418, 0.55), rgba(0x100418, 0.0));
            let (from, to) = if left { (dark, none) } else { (none, dark) };
            let x = if left { x } else { x - 46.0 };
            g.across(rect(x, GLASS.y, 46.0, GLASS.h), &[(0.0, from), (1.0, to)]);
        }
    }
}
