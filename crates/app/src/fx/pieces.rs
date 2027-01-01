//! What finishers are put together from: paper and paint, cut out with hard edges.

use ig_render::{Flash, Shape};

use super::kills::Blast;
use super::{AMBER, DOWN, Ground, Kind, Scrap, TAU, UP, V3, WHITE, across, add, meets, quick, times, unit};

const STEEL: V3 = [0.0685, 0.0782, 0.0976];
const EMBER: V3 = [1.0, 0.28, 0.04];
const HOT: V3 = [1.0, 0.86, 0.62];

impl Blast<'_> {
    pub fn tint(&mut self, set: &[V3], i: u32, low: f32) -> V3 {
        times(set[i as usize % set.len()], low + self.fx.roll() * 0.3)
    }

    /// The star in front of the body, and the body flaring up as it breaks: light, for as long as
    /// light may be there. `back`: a darker star behind it.
    pub fn open(&mut self, color: V3, back: Option<V3>, size: f32) {
        if self.fx.much.calm {
            return;
        }
        let (d, k) = (self.dir, self.size);
        let at = add(self.at, d, -0.45);
        let size = size * k * if self.head { 1.25 } else { 1.0 };
        // On something pale white can't be seen: there the gold star lies on a dark one.
        let under = match (self.head, back) {
            (true, _) if self.lit > 0.65 => Some((self.mate, 1.0)),
            (true, _) => Some((WHITE, 1.3)),
            (_, Some(back)) => Some((back, 1.0)),
            _ => (self.grade > 0).then_some((self.body, 1.0)),
        };
        if let Some((color, gain)) = under {
            self.fx.star(add(at, d, 0.1), size * 1.36, 0.078, color, gain);
        }
        let color = if self.head { AMBER } else { color };
        self.fx.star(at, size, 0.066, color, 2.6);
        self.fx.glow(Flash::Burst, at, 1.15 * k, 0.075, times(self.heart, 2.2), 0.3);
        self.fx.glow(Flash::Glow, self.mid, 1.7 * k, 0.08, times(self.body, 1.5), -0.2);
        for i in 0..self.fx.some(12.0 * self.more, 4) {
            let speed = quick((0.8 + self.fx.roll() * 1.4) * k, 7.0);
            let p = self.fx.thrown(Shape::Streak, self.mid, d, 1.0, speed);
            let size = [0.03 * k, 0.03 * k, 0.5 * k * (0.5 + self.fx.roll() * 0.8)];
            let c = if i % 2 == 0 { self.body } else { HOT };
            let color = [(c[0] + 0.24) * 1.8, (c[1] + 0.22) * 1.8, (c[2] + 0.18) * 1.8];
            let life = 0.08 + self.fx.roll() * 0.07;
            let ramp = Some(times(EMBER, 0.9));
            self.fx.throw(Scrap { along: true, size, drag: 7.0, life, color, ramp, shrinks: false, ..p });
        }
        self.fx.light(1, add(self.at, UP, 0.2), color, 10.0, 0.13, 7.0);
    }

    /// Paint, thrown from a point within `wide` of an axis, to `reach` metres in a tenth of a second.
    pub fn drops(
        &mut self,
        set: &[V3],
        count: f32,
        (from, axis, wide): (V3, V3, f32),
        reach: f32,
        lift: f32,
        size: f32,
    ) {
        for i in 0..self.fx.some(count * self.more, 5) {
            let speed = quick((0.35 + 0.65 * self.fx.roll()) * reach * self.size, 7.0);
            let mut p = self.fx.thrown(Shape::Drop, from, axis, wide, speed);
            p.vel[1] += lift;
            let s = (0.1 + self.fx.roll() * self.fx.roll() * 0.17) * self.size * size;
            let size = [s, s, s * (1.5 + self.fx.roll() * 1.6)];
            let (life, color) = (0.34 + self.fx.roll() * 0.3, self.tint(set, i, 0.72));
            self.fx.throw(Scrap { along: true, size, gravity: 17.0, drag: 7.0, life, floor: self.floor, color, ..p });
        }
    }

    /// Flat spikes.
    pub fn darts(
        &mut self,
        set: &[V3],
        count: f32,
        (from, axis, wide): (V3, V3, f32),
        reach: f32,
        size: f32,
        delay: f32,
    ) {
        for i in 0..self.fx.some(count * self.more, 3) {
            let speed = quick((0.5 + self.fx.roll() * 0.6) * reach * self.size, 9.0);
            let p = self.fx.thrown(Shape::Dart, from, axis, wide, speed);
            let k = self.size * size;
            let size = [0.075 * k, 0.075 * k, 0.75 * k * (0.6 + self.fx.roll() * 0.7)];
            let (life, color) = (0.16 + self.fx.roll() * 0.1, self.tint(set, i, 0.95));
            self.fx.throw(Scrap { along: true, size, drag: 9.0, life, delay, color, ..p });
        }
    }

    /// Number `i` of `of` in a ring round the line of the shot. `loose`: how uneven the ring is.
    pub fn ringed(&mut self, kind: Kind, (i, of): (u32, u32), reach: f32, drag: f32, loose: f32) -> Scrap {
        let [u, v] = across(self.dir);
        let (sin, cos) = ((i as f32 + self.fx.roll() * loose) / of as f32 * TAU).sin_cos();
        let out: V3 = std::array::from_fn(|k| u[k] * cos + v[k] * sin);
        let vel = add(times(out, quick(reach * self.size, drag)), self.dir, 2.0);
        Scrap { drag, ..Scrap::new(kind, add(self.mid, out, 0.2), vel) }
    }

    /// The splash itself: tongues of paint round the middle, not one blot over it. `wheel`: the
    /// colours run once round it.
    pub fn tongues(&mut self, set: &[V3], count: f32, [reach, size, delay]: [f32; 3], wheel: bool) {
        let all = self.fx.some(count * self.more, 5);
        for i in 1..=all {
            let reach = (0.55 + self.fx.roll() * 1.15) * reach;
            let p = self.ringed(Kind::Solid(Shape::Drop), (i, all), reach, 9.0, 0.8);
            let s = (0.15 + self.fx.roll() * 0.17) * self.size * size;
            let size = [s, s, s * (2.6 + self.fx.roll() * 2.4)];
            let which = if wheel { i * set.len() as u32 / all } else { i };
            let (life, color) = (0.24 + self.fx.roll() * 0.14, self.tint(set, which, 0.8));
            self.fx.throw(Scrap { along: true, size, gravity: 9.0, life, delay, color, ..p });
        }
    }

    /// And paper clouds that pop behind it.
    pub fn clouds(&mut self, set: &[V3], count: f32, [reach, size, delay]: [f32; 3]) {
        let all = self.fx.some(count * self.more, 2);
        for i in 1..=all {
            let reach = (0.4 + self.fx.roll() * 0.7) * reach;
            let p = self.ringed(Kind::Cloud, (i, all), reach, 9.0, 0.8);
            let size = [(0.34 + self.fx.roll() * 0.3) * self.size * size; 3];
            let (life, turned) = (0.12 + self.fx.roll() * 0.1, self.fx.roll() * TAU);
            let color = self.tint(set, i, 0.85);
            self.fx.throw(Scrap { size, swell: [0.7, 22.0], life, delay, turned, color, ..p });
        }
    }

    /// A crown of paper running out over the floor.
    pub fn floor_ring(&mut self, set: &[V3], count: f32, reach: f32, delay: f32) {
        let all = self.fx.some(count * self.more, 5);
        let (k, low) = (self.size, self.ground());
        for i in 1..=all {
            let (sin, cos) = ((i as f32 + self.fx.roll() * 0.6) / all as f32 * TAU).sin_cos();
            let speed = quick(reach * (0.8 + self.fx.roll() * 0.4) * k, 7.0);
            let at = [self.mid[0] + cos * 0.2, low + 0.16 * k, self.mid[2] + sin * 0.2];
            let p = Scrap::new(Kind::Cloud, at, [cos * speed, 0.5, sin * speed]);
            let size = [(0.26 + self.fx.roll() * 0.16) * k; 3];
            let (life, turned) = (0.2 + self.fx.roll() * 0.12, self.fx.roll() * TAU);
            let color = self.tint(set, i, 0.85);
            self.fx.throw(Scrap { drag: 7.0, size, swell: [0.5, 18.0], life, delay, turned, color, ..p });
        }
    }

    /// The floor, or where the feet are if there is none.
    pub fn ground(&self) -> f32 {
        if self.floor == f32::NEG_INFINITY { self.mid[1] - 0.85 } else { self.floor }
    }

    /// Bounces off the floor, where there is one.
    pub fn bounces(&self, scrap: Scrap, keeps: f32) -> Scrap {
        Scrap { floor: self.floor, bounce: Some(keeps), ..scrap }
    }

    /// Screws and plates that bounce.
    pub fn parts(&mut self, count: f32, size: f32) {
        for i in 0..self.fx.some(count * self.more, 4) {
            let speed = (4.0 + self.fx.roll() * 8.0) * self.size;
            let mut p = self.fx.thrown(Shape::Chip, self.mid, self.dir, 1.0, speed);
            p.vel[1] += 2.6;
            let s = (0.06 + self.fx.roll() * 0.095) * self.size * size;
            let size = [s, s * 0.55, s * (1.0 + self.fx.roll())];
            let spin = 10.0 + self.fx.roll() * 24.0;
            let p = self.fx.tumbling(p, spin);
            let life = 1.0 + self.fx.roll() * 0.7;
            let color = if i % 2 == 1 { times(self.body, 0.85) } else { times(STEEL, 0.6 + self.lit) };
            self.fx.throw(Scrap { size, gravity: 19.0, floor: self.floor, bounce: Some(0.42), life, color, ..p });
        }
    }

    /// Paper that comes down slowly.
    pub fn scraps(&mut self, set: &[V3], count: f32, (axis, wide): (V3, f32), reach: f32, large: f32, gravity: f32) {
        for i in 0..self.fx.some(count, 4) {
            let speed = quick((0.4 + self.fx.roll()) * reach * self.size, 5.0);
            let p = self.fx.thrown(Shape::Flake, add(self.mid, UP, 0.2), axis, wide, speed);
            let spin = 8.0 + self.fx.roll() * 12.0;
            let p = self.fx.tumbling(p, spin);
            let (life, color) = (0.55 + self.fx.roll() * 0.4, self.tint(set, i, 0.8));
            let size = [0.1 * self.size * large, 0.17 * self.size * large, 1.0];
            self.fx.throw(Scrap { drag: 5.0, gravity, size, life, floor: self.floor, color, ..p });
        }
    }

    /// Paint on whatever stands behind it, and on the floor past it. It lands when it would have got
    /// there.
    pub fn paint(&mut self, world: Ground, set: &[V3], large: f32) {
        if self.fx.levels.kills <= 0.0 {
            return;
        }
        let d = self.dir;
        let [u, v] = across(d);
        let fine = self.fx.much.fine && self.fx.levels.kills >= 1.0;
        let dim = 0.3 + 0.55 * self.lit;
        let color = |i: usize| times(set[i % set.len()], dim);
        for i in 0..if fine { 3 } else { 1 } {
            let mut to = d;
            if i > 0 {
                let aside = if i == 1 { 1.0 } else { -1.0 } * (0.45 + self.fx.roll() * 0.3);
                to = unit(add(add(d, u, aside), v, (self.fx.roll() - 0.4) * 0.35));
            }
            let Some(w) = meets(world, self.at, to, if i > 0 { 4.0 } else { 8.0 }) else { continue };
            if w.normal[1] > 0.7 {
                continue;
            }
            let size = 1.5 * large * if i > 0 { 0.65 } else { 1.0 } * (0.85 + self.fx.roll() * 0.3);
            self.fx.mark(&w, size, color(i), false, Some(to), w.far / 14.0);
        }
        let ground = d[0].hypot(d[2]);
        if self.floor == f32::NEG_INFINITY || ground < 0.05 {
            return;
        }
        for i in 0..if fine { 6 } else { 2 } {
            // One large one behind it, the rest in a fan.
            let (mut reach, mut turn, mut size) = (0.9, 0.0f32, 1.9 * large);
            if i > 0 {
                (reach, turn) = (0.3 + self.fx.roll() * 2.9, (self.fx.roll() - 0.5) * 2.6);
                size *= 0.3 + self.fx.roll() * 0.35;
            }
            let (sin, cos) = turn.sin_cos();
            let to = [(d[0] * cos - d[2] * sin) / ground, 0.0, (d[0] * sin + d[2] * cos) / ground];
            let Some(f) = meets(world, add(self.at, to, reach), DOWN, 6.0) else { continue };
            if f.normal[1] >= 0.7 {
                self.fx.mark(&f, size, color(i), false, Some(to), 0.1 + reach * 0.06);
            }
        }
    }
}
