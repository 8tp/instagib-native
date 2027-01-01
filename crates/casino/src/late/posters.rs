//! Two painted posters on ropes: tonight's films.

use aim_ui::prelude::*;

use super::layout::GLASS;
use crate::bits::{Bits, Burst};
use crate::pen::{Pen, hex, rgba};
use crate::spring::{Spring, clamp01, ease};
use crate::wire::Film;

pub const SIZE: Vec2 = vec2(318.0, 432.0);
const Y: f32 = 384.0;
/// Over the screen: the ropes hang from it, below every word of the sign.
const BAR: f32 = GLASS.y - 42.0;

pub fn x_of(f: Film) -> f32 {
    match f {
        Film::Western => 494.0,
        Film::Monster => 946.0,
    }
}

/// Where somebody presses.
pub fn place(f: Film) -> Rect {
    rect(x_of(f) - SIZE.x / 2.0, Y - SIZE.y / 2.0, SIZE.x, SIZE.y)
}

/// Which way the first swings, the other one does not.
fn side(f: Film) -> f32 {
    if f == Film::Western { 1.0 } else { -1.0 }
}

struct Sheet {
    y: Spring,
    swing: Spring,
    near: Spring,
    x: Spring,
    /// Seconds since its rope was let go.
    loose: Option<f32>,
    vy: f32,
    /// Seconds since it is pulled up.
    up: Option<f32>,
}

impl Sheet {
    fn new(f: Film) -> Sheet {
        Sheet {
            y: Spring::new(-640.0, 2.5, 0.52),
            swing: Spring::new(0.0, 1.15, 0.13),
            near: Spring::new(0.0, 4.4, 0.5),
            x: Spring::new(x_of(f), 2.2, 0.72),
            loose: None,
            vy: 0.0,
            up: None,
        }
    }
}

#[derive(Default)]
pub struct Posters {
    sheets: Option<[Sheet; 2]>,
    /// Under the mouse, or where the keys are.
    at: Option<Film>,
    took: Option<Film>,
    t: f32,
}

fn index(f: Film) -> usize {
    usize::from(f == Film::Monster)
}

impl Posters {
    pub fn drop(&mut self, f: Film) {
        (self.took, self.at) = (None, None);
        let s = &mut self.sheets.get_or_insert_with(|| Film::ALL.map(Sheet::new))[index(f)];
        s.y.to = 0.0;
        s.swing.kick(0.62 * side(f));
    }

    /// True: it is another one now.
    pub fn look(&mut self, f: Option<Film>) -> bool {
        let Some(sheets) = self.sheets.as_mut().filter(|_| self.took.is_none() && f != self.at) else { return false };
        self.at = f;
        for o in Film::ALL {
            sheets[index(o)].near.to = if f == Some(o) {
                1.0
            } else if f.is_some() {
                -0.5
            } else {
                0.0
            };
        }
        if let Some(f) = f {
            sheets[index(f)].swing.kick(0.16 * side(f));
        }
        f.is_some()
    }

    pub fn take(&mut self, f: Film) {
        let Some(sheets) = &mut self.sheets else { return };
        (self.took, self.at) = (Some(f), None);
        for (i, s) in sheets.iter_mut().enumerate() {
            if i == index(f) {
                s.near.to = 1.3;
                s.near.kick(-16.0);
            } else {
                s.near.to = 0.0;
                (s.loose, s.vy) = (Some(0.0), -120.0);
            }
        }
    }

    fn taken(&mut self) -> Option<&mut Sheet> {
        Some(&mut self.sheets.as_mut()?[index(self.took?)])
    }

    pub fn center(&mut self) {
        if let Some(s) = self.taken() {
            s.x.to = 720.0;
        }
    }

    pub fn away(&mut self) {
        if let Some(s) = self.taken() {
            s.up = Some(0.0);
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        for (s, f) in self.sheets.iter_mut().flatten().zip(Film::ALL) {
            for spring in [&mut s.y, &mut s.swing, &mut s.near, &mut s.x] {
                spring.step(dt);
            }
            if s.loose.is_some() {
                s.vy += 2600.0 * dt;
                s.y.x += s.vy * dt;
                s.y.to = s.y.x;
                s.swing.x -= 1.5 * side(f) * dt;
                s.swing.to = s.swing.x;
            }
            s.up = s.up.map(|t| t + dt);
        }
        if self.taken().and_then(|s| s.up).is_some_and(|t| t > 0.6) {
            self.sheets = None;
        }
    }

    pub fn draw(&self, g: &mut Painter) {
        let Some(sheets) = &self.sheets else { return };
        // The one that is looked at last.
        let first = if self.at == Some(Film::Western) { Film::Monster } else { Film::Western };
        let second = if first == Film::Western { Film::Monster } else { Film::Western };
        for f in [first, second] {
            self.draw_one(g, f, &sheets[index(f)]);
        }
    }

    fn draw_one(&self, g: &mut Painter, f: Film, s: &Sheet) {
        let (w, h) = (SIZE.x, SIZE.y);
        let all = rect(-w / 2.0, -h / 2.0, w, h);
        let rise = s.up.map_or(0.0, |t| ease::square(clamp01(t / 0.55)) * 760.0);
        let sway = (self.t * 1.1 + if f == Film::Western { 0.0 } else { 2.0 }).sin() * 0.007;
        let (top, turn) = (Y - h / 2.0 - 26.0, s.swing.x * 0.16 + sway);
        let hangs = s.y.x - rise - s.near.x * 5.0;
        let nails = [-w * 0.36, w * 0.36];
        if s.loose.is_none() {
            g.clipped(rect(-600.0, BAR, 2640.0, 1400.0), Corners::SQUARE, |g| {
                g.at(s.x.x, top, turn, (1.0, 1.0), |g| {
                    for x in nails {
                        g.slab(rect(x - 2.0, hangs - 900.0, 4.0, 936.0), 2.0, hex(0xCAA27A));
                    }
                });
            });
        }
        g.at(s.x.x, top, turn, (1.0, 1.0), |g| {
            let k = 1.0 + s.near.x * 0.055;
            g.at(0.0, hangs + 26.0 + h / 2.0, 0.0, (k, k), |g| {
                g.slab(all.translate(vec2(5.0, 12.0 + s.near.x * 5.0)), 6.0, rgba(0x0E041A, 0.42));
                if self.at == Some(f) || self.took == Some(f) {
                    g.slab(all.inset(-6.0), 9.0, hex(0xFFC71F));
                }
                let name = if f == Film::Western { "poster-western" } else { "poster-monster" };
                g.sheet(name, all, 1.0);
                let dim = (-s.near.x).max(0.0) * 0.7;
                if dim > 0.01 {
                    g.fill(all, rgba(0x140622, dim));
                }
                let lit = clamp01(s.near.x);
                if lit > 0.01 {
                    self.shines(g, all, lit);
                }
                for x in nails {
                    g.disc(x, -h / 2.0 + 9.0, 6.0, hex(0x6D5262));
                    g.disc(x - 1.0, -h / 2.0 + 7.5, 4.0, hex(0xE9DCC8));
                }
            });
        });
    }

    /// Light runs over the one that is looked at.
    fn shines(&self, g: &mut Painter, all: Rect, lit: f32) {
        let q = (self.t * 0.55) % 1.6 * 1.5 - 0.7;
        let (none, bright) = (rgba(0xFFFAE6, 0.0), rgba(0xFFFAE6, 0.26 * lit));
        let stops = Stops::new(&[(0.0, none), (0.5, bright), (1.0, none)]);
        let (from, to) = (vec2(q, 0.0), vec2(q + 110.0 / all.w, 60.0 / all.h));
        g.fill(all, Fill::Linear { from, to, stops });
    }
}

/// Dust from the bar when one of them drops.
pub fn dust(bits: &mut Bits, x: f32) {
    bits.burst(Burst {
        n: 10.0,
        x,
        y: 172.0,
        spread: 150.0,
        speed: (20.0, 90.0),
        angle: std::f32::consts::FRAC_PI_2,
        cone: 1.0,
        colors: &[0xFFE9C4, 0xE9C9A0],
        size: (2.0, 4.0),
        life: (0.4, 0.8),
        g: 160.0,
        ..Burst::default()
    });
}
