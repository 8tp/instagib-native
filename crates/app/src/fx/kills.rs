//! What a kill throws about (`src/game/fx/finishers.ts`, the finisher everybody has). A star and a
//! flare of light for the first 80 ms, then only solid paper and paint, thrown wide across the shot:
//! the place where the robot stood is open again at once, whoever stands behind it.

use ig_render::{Clips, Fallen, Flash, Shape};

use super::wreck::Wreckage;
use super::{
    AMBER, DOWN, Fx, INK, Killed, Kind, Scrap, Struck, TAU, UP, V3, WHITE, across, add, floor_under, length, meets,
    mix, quick, sub, times, unit,
};
use crate::world::World;

const GOLD: V3 = [1.0, 0.434, 0.0];
const PALE_GOLD: V3 = [1.0, 0.745, 0.195];
const STEEL: V3 = [0.0685, 0.0782, 0.0976];
const EMBER: V3 = [1.0, 0.28, 0.04];
const HOT: V3 = [1.0, 0.86, 0.62];

/// How large a kill is drawn: the further away the larger, so that at 20 m it is still two and a
/// half robots high. On the screen it is never larger than at 8 m.
fn scale(far: f32) -> f32 {
    let t = ((far - 17.0) / 7.0).clamp(0.0, 1.0);
    (0.63 + far * 0.047).clamp(0.8, 2.3) * (1.0 + 0.33 * t * t * (3.0 - 2.0 * t))
}

/// Every rail bursts equally bright: to full strength, and then to the brightness of the blue one.
fn even(c: V3) -> V3 {
    const KEY: f32 = 0.35;
    let c = times(c, 1.0 / c.iter().fold(1e-3f32, |m, v| m.max(*v)));
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    if light > KEY { times(c, KEY / light) } else { mix(c, WHITE, (KEY - light) / (1.0 - light)) }
}

/// The kill that is being drawn.
struct Blast<'a> {
    fx: &'a mut Fx,
    at: V3,
    /// The height of the splash: the body, also when the head was hit.
    mid: V3,
    /// The way the rail went.
    dir: V3,
    size: f32,
    /// How many more parts.
    more: f32,
    head: bool,
    lit: f32,
    floor: f32,
    rail: V3,
    heart: V3,
    body: V3,
    /// Stands out against the body.
    mate: V3,
}

impl Fx {
    /// Somebody was shot. What is drawn of it starts with the next step, when more is known.
    pub fn killed(&mut self, body: Fallen, rail: V3, head: bool, us: bool) {
        self.kills.push(Killed { body, rail, head, us, grade: 0 });
    }

    /// Our last kill was more than a plain one: 1 to 3.
    pub fn graded(&mut self, grade: u8) {
        if let Some(k) = self.kills.last_mut() {
            k.grade = k.grade.max(grade.min(3));
        }
    }

    pub(super) fn kill(&mut self, world: &World, clips: &Clips, k: &Killed) {
        let middle = add(k.body.feet, UP, 0.9);
        let hit = self.struck(middle);
        let size = scale(length(sub(middle, self.eye)));
        let floor = floor_under(world, middle);
        let wreck = Wreckage::new(self, clips, k, hit, size, floor);
        self.wreckage.push(wreck);
        if k.us {
            return;
        }
        // Nobody's rail: away from whoever looks.
        let hit = hit.unwrap_or_else(|| {
            let way = sub(middle, self.eye);
            Struck { at: add(middle, UP, 0.2), dir: unit([way[0], 0.0, way[2]]) }
        });
        let lit = world.map.head.lit;
        let body = k.body.dress.paint.color;
        let rail = even(k.rail);
        let grade = f32::from(k.grade);
        let at = hit.at;
        let mut blast = Blast {
            at,
            mid: if k.head { add(at, UP, -0.35) } else { at },
            dir: hit.dir,
            size: size * (1.0 + 0.09 * grade) * if k.head { 1.1 } else { 1.0 },
            more: 1.0 + 0.3 * grade + if k.head { 0.2 } else { 0.0 },
            head: k.head,
            lit,
            floor: floor_under(world, at),
            rail,
            heart: mix(if k.head { AMBER } else { rail }, WHITE, 0.6),
            body,
            mate: if lit > 0.65 { mix(times(body, 0.16), INK, 0.3) } else { [0.9, 0.88, 0.82] },
            fx: self,
        };
        blast.splash(world, k.grade);
    }
}

impl Blast<'_> {
    fn splash(&mut self, world: &World, grade: u8) {
        let (d, mid, up) = (self.dir, self.mid, self.at);
        let own: &[V3] = if self.head { &[self.body, GOLD] } else { &[self.body] };
        let plain = [self.mate, self.heart, self.rail, self.body];
        self.open(grade);
        self.drops(own, 26.0, (mid, d, 1.0), 2.1, 1.6, 1.0);
        self.darts(&plain, 16.0, (mid, d, 1.0), 2.4, 1.0);
        self.darts(&plain, 4.0, (mid, times(d, -1.0), 0.9), 1.2, 1.0);
        self.tongues(own, 13.0);
        self.clouds(&[self.body, self.mate], 6.0);
        self.parts(11.0);
        self.paint(world);
        if self.head {
            // Straight up, like a cork: gold.
            let gold = [GOLD, GOLD, PALE_GOLD, self.mate];
            let way = unit([d[0] * 0.25, 1.0, d[2] * 0.25]);
            self.darts(&gold, 14.0, (up, way, 0.36), 3.1, 1.2);
            self.drops(&gold, 14.0, (up, way, 0.32), 2.9, 2.5, 1.15);
        }
        // First blood, a chain, a streak: scraps of paper in the rail's colour come down.
        if grade > 0 && self.fx.much.fine && !self.fx.much.calm {
            self.scraps(&[WHITE, self.rail, AMBER], 9.0 * f32::from(grade));
        }
    }

    fn tint(&mut self, set: &[V3], i: u32, low: f32) -> V3 {
        times(set[i as usize % set.len()], low + self.fx.roll() * 0.3)
    }

    /// The star in front of the body, and the body flaring up as it breaks: light, for as long as
    /// light may be there.
    fn open(&mut self, grade: u8) {
        if self.fx.much.calm {
            return;
        }
        let (d, k) = (self.dir, self.size);
        let at = add(self.at, d, -0.45);
        let size = 1.75 * k * if self.head { 1.25 } else { 1.0 };
        // On something pale white can't be seen: there the gold star lies on a dark one.
        let under = match (self.head, grade) {
            (true, _) if self.lit > 0.65 => Some((self.mate, 1.0)),
            (true, _) => Some((WHITE, 1.3)),
            (false, 1..) => Some((self.body, 1.0)),
            _ => None,
        };
        if let Some((color, gain)) = under {
            self.fx.star(add(at, d, 0.1), size * 1.36, 0.078, color, gain);
        }
        let color = if self.head { AMBER } else { self.rail };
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
    fn drops(&mut self, set: &[V3], count: f32, (from, axis, wide): (V3, V3, f32), reach: f32, lift: f32, size: f32) {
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
    fn darts(&mut self, set: &[V3], count: f32, (from, axis, wide): (V3, V3, f32), reach: f32, size: f32) {
        for i in 0..self.fx.some(count * self.more, 3) {
            let speed = quick((0.5 + self.fx.roll() * 0.6) * reach * self.size, 9.0);
            let p = self.fx.thrown(Shape::Dart, from, axis, wide, speed);
            let k = self.size * size;
            let size = [0.075 * k, 0.075 * k, 0.75 * k * (0.6 + self.fx.roll() * 0.7)];
            let (life, color) = (0.16 + self.fx.roll() * 0.1, self.tint(set, i, 0.95));
            self.fx.throw(Scrap { along: true, size, drag: 9.0, life, color, ..p });
        }
    }

    /// Number `i` of `of` in a ring round the line of the shot.
    fn ringed(&mut self, kind: Kind, i: u32, of: u32, reach: f32) -> Scrap {
        let [u, v] = across(self.dir);
        let (sin, cos) = ((i as f32 + self.fx.roll() * 0.8) / of as f32 * TAU).sin_cos();
        let out: V3 = std::array::from_fn(|k| u[k] * cos + v[k] * sin);
        let vel = add(times(out, quick(reach * self.size, 9.0)), self.dir, 2.0);
        Scrap { drag: 9.0, ..Scrap::new(kind, add(self.mid, out, 0.2), vel) }
    }

    /// The splash itself: tongues of paint round the middle, not one blot over it.
    fn tongues(&mut self, set: &[V3], count: f32) {
        let all = self.fx.some(count * self.more, 5);
        for i in 0..all {
            let reach = 0.55 + self.fx.roll() * 1.15;
            let p = self.ringed(Kind::Solid(Shape::Drop), i, all, reach);
            let s = (0.15 + self.fx.roll() * 0.17) * self.size;
            let size = [s, s, s * (2.6 + self.fx.roll() * 2.4)];
            let (life, color) = (0.24 + self.fx.roll() * 0.14, self.tint(set, i, 0.8));
            self.fx.throw(Scrap { along: true, size, gravity: 9.0, life, color, ..p });
        }
    }

    /// And paper clouds that pop behind it.
    fn clouds(&mut self, set: &[V3], count: f32) {
        let all = self.fx.some(count * self.more, 2);
        for i in 0..all {
            let reach = 0.4 + self.fx.roll() * 0.7;
            let p = self.ringed(Kind::Cloud, i, all, reach);
            let size = [(0.34 + self.fx.roll() * 0.3) * self.size; 3];
            let (life, turned) = (0.12 + self.fx.roll() * 0.1, self.fx.roll() * TAU);
            let color = self.tint(set, i, 0.85);
            self.fx.throw(Scrap { size, swell: [0.7, 22.0], life, turned, color, ..p });
        }
    }

    /// Screws and plates that bounce.
    fn parts(&mut self, count: f32) {
        for i in 0..self.fx.some(count * self.more, 4) {
            let speed = (4.0 + self.fx.roll() * 8.0) * self.size;
            let mut p = self.fx.thrown(Shape::Chip, self.mid, self.dir, 1.0, speed);
            p.vel[1] += 2.6;
            let s = (0.06 + self.fx.roll() * 0.095) * self.size;
            let size = [s, s * 0.55, s * (1.0 + self.fx.roll())];
            let spin = 10.0 + self.fx.roll() * 24.0;
            let p = self.fx.tumbling(p, spin);
            let life = 1.0 + self.fx.roll() * 0.7;
            let color = if i % 2 == 1 { times(self.body, 0.85) } else { times(STEEL, 0.6 + self.lit) };
            self.fx.throw(Scrap { size, gravity: 19.0, floor: self.floor, bounce: Some(0.42), life, color, ..p });
        }
    }

    /// Paper that comes down slowly.
    fn scraps(&mut self, set: &[V3], count: f32) {
        for i in 0..self.fx.some(count, 4) {
            let speed = quick((0.4 + self.fx.roll()) * self.size, 5.0);
            let p = self.fx.thrown(Shape::Flake, add(self.mid, UP, 0.2), UP, 0.95, speed);
            let spin = 8.0 + self.fx.roll() * 12.0;
            let p = self.fx.tumbling(p, spin);
            let (life, color) = (0.55 + self.fx.roll() * 0.4, self.tint(set, i, 0.8));
            let size = [0.1 * self.size, 0.17 * self.size, 1.0];
            self.fx.throw(Scrap { drag: 5.0, gravity: 4.5, size, life, floor: self.floor, color, ..p });
        }
    }

    /// Paint on whatever stands behind it, and on the floor past it. It lands when it would have got
    /// there.
    fn paint(&mut self, world: &World) {
        let d = self.dir;
        let [u, v] = across(d);
        let fine = self.fx.much.fine;
        let color = times(self.body, 0.3 + 0.55 * self.lit);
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
            let size = 1.5 * if i > 0 { 0.65 } else { 1.0 } * (0.85 + self.fx.roll() * 0.3);
            self.fx.mark(&w, size, color, false, Some(to), w.far / 14.0);
        }
        let ground = d[0].hypot(d[2]);
        if self.floor == f32::NEG_INFINITY || ground < 0.05 {
            return;
        }
        for i in 0..if fine { 6 } else { 2 } {
            // One large one behind it, the rest in a fan.
            let (mut reach, mut turn, mut size) = (0.9, 0.0f32, 1.9);
            if i > 0 {
                (reach, turn) = (0.3 + self.fx.roll() * 2.9, (self.fx.roll() - 0.5) * 2.6);
                size *= 0.3 + self.fx.roll() * 0.35;
            }
            let (sin, cos) = turn.sin_cos();
            let to = [(d[0] * cos - d[2] * sin) / ground, 0.0, (d[0] * sin + d[2] * cos) / ground];
            let Some(f) = meets(world, add(self.at, to, reach), DOWN, 6.0) else { continue };
            if f.normal[1] >= 0.7 {
                self.fx.mark(&f, size, color, false, Some(to), 0.1 + reach * 0.06);
            }
        }
    }
}
