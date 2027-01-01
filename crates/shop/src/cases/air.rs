//! Small things in the air of the street: dust where something heavy came down, paper for what is
//! rare, and the star behind the thing. `src/juice/stage/{puffs,confetti}.ts`, `case/burst.ts`.

use std::f32::consts::{FRAC_PI_3, TAU};
use std::sync::LazyLock;

use aim_ui::draw::{Ink, Painter};
use aim_ui::prelude::*;

use super::eye::{V3, View, add, times};
use super::solid::{lay, of, shaded, turn};
use super::spring::{Dice, Spring};

/// What is drawn of paths, made once.
struct Shapes {
    ball: Path,
    /// The sides of it that the light falls on.
    top: Path,
    small: Path,
    large: Path,
}

static SHAPES: LazyLock<Shapes> = LazyLock::new(|| {
    let at = |i: usize| vec2((i as f32 * FRAC_PI_3).cos(), (i as f32 * FRAC_PI_3).sin()) * 64.0;
    Shapes {
        ball: Path::polygon((0..6).map(at)),
        top: Path::polygon([at(3), at(4), at(5), at(0), vec2(8.0, 10.0)]),
        small: star(9, 0.74),
        large: star(12, 0.62),
    }
});

struct Puff {
    at: V3,
    v: V3,
    t: f32,
    long: f32,
    r: f32,
    spin: f32,
}

/// Dust: small solid balls that swell and shrink.
#[derive(Default)]
pub struct Puffs(Vec<Puff>);

impl Puffs {
    /// `n` of them along the ground, `w` metres across.
    pub fn ring(&mut self, at: V3, n: usize, w: f32, power: f32, dice: &mut Dice) {
        for k in 0..n {
            let (sin, cos) = (k as f32 / n as f32 * TAU + dice.one() * 0.5).sin_cos();
            let s = (0.9 + dice.one() * 0.9) * power * 1.5;
            self.0.push(Puff {
                at: add(at, [cos * w * 0.5, 0.04, sin * w * 0.5]),
                v: [cos * s, 0.35 + dice.one() * 0.7 * power, sin * s],
                t: 0.0,
                long: 0.45 + dice.one() * 0.3,
                r: (0.035 + dice.one() * 0.045) * (0.6 + 0.4 * power),
                spin: dice.one() * 6.0,
            });
        }
    }

    pub fn step(&mut self, dt: f32) {
        let slower = (-4.5 * dt).exp();
        for p in &mut self.0 {
            p.t += dt;
            p.v = times(p.v, slower);
            p.at = add(p.at, times(p.v, dt));
        }
        self.0.retain(|p| p.t < p.long);
    }

    pub fn show(&self, p: &mut Painter, view: &View) {
        if self.0.is_empty() {
            return;
        }
        for d in &self.0 {
            let k = d.t / d.long;
            let (at, metre) = view.on(d.at);
            let size = d.r * (k * 6.0).min(1.0) * (1.0 - k * k) * 1.6 * metre / 64.0;
            let m = Affine::translate(at.x, at.y) * Affine::rotate((d.spin + k) * 0.15) * Affine::scale(size, size);
            p.transformed(m, |p| {
                p.path(&SHAPES.ball, vec2(0.0, 0.0), Ink::Fill, Color::hex(0xA58F9E));
                p.path(&SHAPES.top, vec2(0.0, 0.0), Ink::Fill, Color::hex(0xD9C6CC));
            });
        }
    }
}

struct Paper {
    at: V3,
    v: V3,
    turn: [f32; 4],
    left: f32,
    color: Color,
    /// Its own number: none sways as another.
    n: f32,
}

/// Paper squares thrown up once, tumbling down, gone when they reach the ground.
#[derive(Default)]
pub struct Confetti(Vec<Paper>);

impl Confetti {
    /// From here, mostly this way.
    pub fn throw(&mut self, at: V3, dir: V3, n: usize, colors: &[Color], dice: &mut Dice) {
        const SPREAD: f32 = 3.0;
        for i in 0..n {
            let s = 0.55 + dice.one() * 0.75;
            let off = [dice.off(), dice.one() - 0.3, dice.off()];
            self.0.push(Paper {
                at,
                v: add(times(dir, s), times(off, SPREAD)),
                turn: [dice.one() * 6.0, dice.one() * 6.0, dice.off() * 9.0, dice.off() * 9.0],
                left: 5.0 + dice.one() * 2.0,
                color: dice.pick(colors),
                n: i as f32,
            });
        }
    }

    pub fn step(&mut self, dt: f32) {
        let drag = (-2.1 * dt).exp();
        for p in &mut self.0 {
            p.left -= dt;
            p.v = [p.v[0] * drag, p.v[1] * drag - 3.1 * dt, p.v[2] * drag]; // Paper falls slowly.
            p.at = add(p.at, times(p.v, dt));
            p.at[0] += (p.left * 3.1 + p.n).sin() * 0.22 * dt;
            p.turn[0] += p.turn[2] * dt;
            p.turn[1] += p.turn[3] * dt;
        }
        self.0.retain(|p| p.left > 0.0 && p.at[1] > 0.02);
    }

    pub fn show(&self, p: &mut Painter, view: &View) {
        for one in self.0.iter().filter(|o| view.deep(o.at) > 0.3) {
            let t = turn([one.turn[0], one.turn[1], 0.0]);
            let k = (one.left * 2.0).min(1.0);
            let on = |x: f32, y: f32| view.on(of(one.at, &t, [x * 0.055 * k, y * 0.0375 * k, 0.0])).0;
            let m = lay(on(-1.0, 1.0), on(1.0, 1.0), on(-1.0, -1.0), 16.0, 12.0);
            p.transformed(m, |p| p.fill(rect(0.0, 0.0, 16.0, 12.0), one.color));
        }
    }
}

/// The colour behind the item: a cut-out star in the colour of its rarity. A small one for Common,
/// two turning against each other for the rare ones. It grows and shrinks; it never flashes.
pub struct Star {
    size: Spring,
    t: f32,
    two: bool,
    color: Color,
}

impl Default for Star {
    fn default() -> Star {
        Star { size: Spring::new(0.0, 2.6, 0.55), t: 0.0, two: false, color: Color::WHITE }
    }
}

fn star(points: usize, inner: f32) -> Path {
    Path::polygon((0..points * 2).map(|i| {
        let (s, c) = (i as f32 / (points * 2) as f32 * TAU).sin_cos();
        vec2(c, s) * if i % 2 == 1 { inner * 256.0 } else { 256.0 }
    }))
}

impl Star {
    pub fn show_up(&mut self, color: Color, rank: f32) {
        (self.color, self.two) = (color, rank >= 2.0);
        self.size.to = 0.5 + rank * 0.035;
        self.size.v = 2.0;
    }

    pub fn hide(&mut self, now: bool) {
        self.size.to = 0.0;
        if now {
            self.size.snap(0.0);
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.t += dt;
        self.size.step(dt);
    }

    /// Behind what is at `at`.
    pub fn show(&self, p: &mut Painter, view: &View, at: V3) {
        let s = self.size.x;
        if s < 0.01 {
            return;
        }
        let away = add(at, times(view.pos, -1.0));
        let far = away.iter().map(|x| x * x).sum::<f32>().sqrt().max(0.1);
        let (at, metre) = view.on(add(at, times(away, 0.35 / far)));
        let mut one = |path: &Path, size: f32, turn: f32, c: Color| {
            let k = size * metre / 256.0;
            let m = Affine::translate(at.x, at.y) * Affine::rotate(turn) * Affine::scale(k, k);
            p.transformed(m, |p| p.path(path, vec2(0.0, 0.0), Ink::Fill, c));
        };
        if self.two {
            one(&SHAPES.large, s * 1.32, self.t * 0.24, shaded(self.color, 0.66));
        }
        one(&SHAPES.small, s, -self.t * 0.35, shaded(self.color, 0.94));
    }
}
