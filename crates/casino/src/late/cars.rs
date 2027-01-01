//! Five cars watch the screen, with heads that nod and lamps that shine on it.

use aim_ui::prelude::*;

use super::layout::{CARS_Y, GLASS, car_x};
use crate::pen::{Pen, Put, light_between, rgba};
use crate::spring::{Spring, lerp, soon};

const CARS: [(&str, &str); 5] =
    [("car-1", "fan-1"), ("car-2", "fan-2"), ("car-3", "fan-3"), ("car-4", "fan-4"), ("car-5", "fan-5")];
/// How far a lamp shines, and half of how wide.
const FAR: f32 = 430.0;
const WIDE: f32 = 0.09;

pub struct Car {
    pub drop: Spring,
    pub head: Spring,
    pub look: Spring,
    pub brake: f32,
    beam: f32,
    pub beam_to: f32,
}

impl Default for Car {
    fn default() -> Car {
        Car {
            drop: Spring::new(0.0, 5.5, 0.26),
            head: Spring::new(0.0, 4.2, 0.34),
            look: Spring::new(0.0, 3.0, 0.7),
            brake: 0.0,
            beam: 0.0,
            beam_to: 0.0,
        }
    }
}

impl Car {
    pub fn step(&mut self, dt: f32) {
        for s in [&mut self.drop, &mut self.head, &mut self.look] {
            s.step(dt);
        }
        self.brake *= (-5.0 * dt).exp();
        self.beam = lerp(self.beam, self.beam_to, soon(10.0, dt));
    }

    /// `dark`: how much of this colour lies over it. `dances`: it blinks with the music.
    pub fn draw(&self, g: &mut Painter, i: usize, t: f32, (dark, shade): (f32, u32), dances: bool) {
        let (x, y, n, dy) = (car_x(i), CARS_Y, i as f32, self.drop.x);
        if self.beam > 0.01 {
            let sway = (t * 2.1 + n).sin() * 0.1 + (2.0 - n) * 0.05;
            for s in [-1.0, 1.0] {
                let turn = -std::f32::consts::FRAC_PI_2 + s * 0.12 + sway;
                beam(g, vec2(x + s * 36.0, y - 60.0), turn, 0.24 * self.beam.min(1.0));
            }
        }
        // On the road: a soft shadow that stays.
        g.oval(x, y + 1.0, (66.0, 7.0), 0.0, rgba(0x1B0C2A, 0.32));
        let (car, fan) = CARS[i];
        let up = dy * 0.5 + self.head.x * 0.62 + (t * 1.6 + n * 1.7).sin() * 0.8;
        let rot = self.look.x * 0.02 + (t * 1.1 + n).sin() * 0.02;
        g.put_as(fan, x + self.look.x * 1.2, y - 93.0 + up, Put { rot, dark, shade, ..Put::default() });
        let sq = dy * 0.0035;
        let how = Put { sx: 1.0 + sq * 0.5, sy: 1.0 - sq, dark, shade, ..Put::default() };
        g.put_as(car, x, y + dy * 0.36, how);
        let on = self.brake + if dances { 0.4 + 0.4 * (t * 15.0 + n * 2.0).sin() } else { 0.0 };
        if on > 0.02 {
            for s in [-47.0, 47.0] {
                g.shine(0xFF3A22, x + s, y - 36.0 + dy * 0.36, 30.0, on * 0.95);
            }
        }
    }
}

/// On the screen it is added to what runs there; on the baked picture of the lot it lies over it.
fn beam(g: &mut Painter, at: Vec2, turn: f32, a: f32) {
    thread_local! {
        static CONE: Path = Path::polygon([vec2(0.0, 0.0), vec2(FAR, -FAR * WIDE), vec2(FAR, FAR * WIDE)]);
    }
    let (near, far) = (rgba(0xFFCD78, a), rgba(0xFFAA5A, 0.0));
    let (from, to) = (vec2(10.0 / FAR, 0.0), vec2(1.0, 0.0));
    CONE.with(|cone| {
        let mut draw = |part: Rect, fill: Fill| {
            g.clipped(part, Corners::SQUARE, |g| {
                g.at(at.x, at.y, turn, (1.0, 1.0), |g| g.path(cone, Vec2::ZERO, Ink::Fill, fill));
            });
        };
        draw(GLASS, light_between(from, to, &[(0.0, near), (1.0, far)]));
        let below = rect(-200.0, GLASS.bottom(), 1840.0, 300.0);
        draw(below, Fill::Linear { from, to, stops: Stops::two(near, far) });
    });
}
