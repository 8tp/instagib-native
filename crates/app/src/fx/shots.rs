//! What leaves a muzzle, what comes off a wall, and the dust of our own feet
//! (`src/game/fx/shot-fx.ts`).

use ig_render::moments::tables;
use ig_render::{Beam, Rail, Shape};

use super::{
    Fx, Ground, INK, Kind, Meets, Scrap, TAU, UP, V3, WHITE, across, add, dot, floor_under, length, meets, mix, sub,
    times, unit,
};

/// A rail, as it is seen.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// Where it was aimed from, and where it is seen to start.
    pub eye: V3,
    pub muzzle: V3,
    pub to: V3,
    /// It ended on a wall, not in the air.
    pub wall: bool,
    pub ours: bool,
    /// The colours of the shooter's rail: its heart, and the rest.
    pub rail: Rail,
}

/// What a wall is made of says what comes off it: how many darts, how many chips, how long those
/// are, and how much dust. In the order the pack has them.
const MADE_OF: [[f32; 4]; 6] = [
    [10.0, 10.0, 1.0, 6.0],
    [10.0, 13.0, 1.2, 5.0],
    [8.0, 13.0, 3.6, 4.0],
    [16.0, 4.0, 1.0, 2.0],
    [7.0, 9.0, 1.6, 6.0],
    [6.0, 14.0, 1.4, 5.0],
];
/// Of water, white against dark, so that it shows on a bright pool.
const FOAM: u32 = 0x00f2_fbff;
const DEEP: u32 = 0x0014_6f8a;
const SOFT: usize = 4;
const GRASS: usize = 5;

/// A colour of the screen in linear light.
pub fn light_of(hex: u32) -> V3 {
    [16, 8, 0].map(|shift| {
        let v = ((hex >> shift) & 255) as f32 / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

/// A strong colour, by where it is in the rainbow (`setHSL(hue, 1, 0.55)`).
fn hue(at: f32) -> V3 {
    let one = |shift: f32| {
        let v = (at * 6.0 + shift).rem_euclid(6.0);
        let v = (2.0 - (v - 3.0).abs()).clamp(0.0, 1.0);
        ((0.1 + 0.9 * (1.0 - v) + 0.055) / 1.055).powf(2.4)
    };
    [one(0.0), one(4.0), one(2.0)]
}

impl Fx {
    pub fn shot<'a>(&mut self, world: impl Into<Ground<'a>>, s: Shot) {
        let world = world.into();
        let way = sub(s.to, s.muzzle);
        let long = length(way);
        if long < 1e-3 {
            return;
        }
        let dir = times(way, 1.0 / long);
        let seed = self.roll();
        let life = Beam::lasts(s.ours, self.much.calm) * if s.ours { self.levels.time } else { 1.0 };
        let glow = s.rail.glow;
        self.beams.push(Beam { from: s.muzzle, to: s.to, age: 0.0, look: s.rail, ours: s.ours, life, seed });
        self.noted(s.eye, s.to);
        self.muzzle(world, s.muzzle, dir, glow, s.ours);
        self.crumbs(s.muzzle, dir, long, &s.rail, s.ours);
        let aim = sub(s.to, s.eye);
        let hit = meets(world, s.eye, unit(aim), length(aim) + 0.3).filter(|m| s.wall && m.far > length(aim) - 0.3);
        if let Some(hit) = hit {
            self.wall(
                world,
                &hit,
                unit(aim),
                [s.rail.core, s.rail.glow],
                if s.ours { 1.0 } else { self.levels.others },
            );
        }
    }

    /// Somebody else's shot that nobody aimed: only the beam, and what leaves the muzzle.
    pub fn beam(&mut self, from: V3, to: V3, rail: Rail) {
        let (life, seed) = (Beam::lasts(false, self.much.calm), self.roll());
        self.beams.push(Beam { from, to, age: 0.0, look: rail, ours: false, life, seed });
        self.muzzle(Ground::PAGE, from, unit(sub(to, from)), rail.glow, false);
    }

    /// The gun carries its own flare; this is what it throws into the world. Of our own all is small
    /// and stays low.
    fn muzzle(&mut self, world: Ground, at: V3, dir: V3, color: V3, ours: bool) {
        let k = if ours { 0.42 } else { 1.0 };
        let pale = mix(color, WHITE, 0.55);
        if !ours {
            self.star(at, 0.42, 0.055, color, 2.6);
        }
        for i in 0..self.some(if ours { 5.0 } else { 7.0 }, 2) {
            let speed = (6.0 + self.roll() * 7.0) * if ours { 0.8 } else { 1.0 };
            let p = self.thrown(Shape::Dart, at, dir, 0.55, speed);
            let size = [0.03 * k, 0.03 * k, 0.34 * k * (0.7 + self.roll() * 0.6)];
            let life = 0.1 + self.roll() * 0.05;
            let color = times(if i % 3 == 0 { pale } else { color }, 1.2);
            self.throw(Scrap { along: true, size, drag: 9.0, life, color, ..p });
        }
        // A wisp off the hot barrel.
        if !self.much.calm {
            let (k, lit) = (if ours { 0.3 } else { 1.0 }, world.lit);
            for i in 0..3u8 {
                let i = f32::from(i);
                let mut vel = self.way(dir, 0.5, (1.2 + i * 0.9) * k);
                vel[1] += 0.35 * k;
                let (turned, life) = (self.roll() * TAU, 0.16 + self.roll() * 0.12);
                let (size, color) = ([0.108 * k; 3], times([0.8, 0.82, 0.86], lit));
                let p = Scrap::new(Kind::Cloud, at, vel);
                self.throw(Scrap { drag: 5.0, size, swell: [0.8, 7.0], turned, life, delay: i * 0.015, color, ..p });
            }
        }
        // It sits behind the muzzle: a wall right in front of it would burn out white.
        let back = add(add(at, dir, if ours { -0.55 } else { -0.25 }), UP, 0.1);
        self.light(0, back, color, 3.4, 0.07, 5.0);
    }

    /// What a rail sheds along its way: scraps of paper that flutter, cut like the rail.
    fn crumbs(&mut self, from: V3, dir: V3, long: f32, rail: &Rail, ours: bool) {
        if long < 5.0 || !self.much.fine || self.much.calm {
            return;
        }
        let cut = tables().cut(rail.cut);
        let other = match cut {
            "" => rail.glow,
            "twotone" => rail.core,
            "flame" => light_of(0xff_c21f),
            "slash" => light_of(0x12_0a2a),
            "foil" | "gilded" => light_of(0xff_f0c0),
            _ => mix(rail.glow, WHITE, 0.6),
        };
        let wet = matches!(cut, "drip" | "flame");
        let sharp = matches!(cut, "slash" | "zigzag" | "foil");
        let gravity = match cut {
            "flame" => -4.0,
            "drip" => 12.0,
            _ => 3.0,
        };
        let reach = long.min(45.0);
        let count = if ours { 16.0 } else { 9.0 * self.levels.others };
        for i in 0..self.some(count, 2) {
            let s = 3.5 + (reach - 4.0) * self.roll().powf(1.4);
            let speed = 0.8 + self.roll();
            let shape = if wet { Shape::Drop } else { Shape::Flake };
            let p = self.thrown(if sharp { Shape::Dart } else { shape }, add(from, dir, s), dir, 1.0, speed);
            let far = (s / 14.0).clamp(1.0, 2.0);
            let spin = 9.0 + self.roll() * 12.0;
            let p = if wet { Scrap { along: true, ..p } } else { self.tumbling(p, spin) };
            let size = match (wet, sharp) {
                (true, _) => [0.045 * far, 0.045 * far, 0.12 * far],
                // A dart is a flat diamond when it is this short.
                (_, true) => [0.045 * far, 0.02 * far, 0.11 * far],
                _ => [0.05 * far, 0.09 * far, 1.0],
            };
            let color = match cut {
                "spectrum" => hue(self.roll()),
                _ => times(if i % 2 == 0 { rail.glow } else { other }, 0.9),
            };
            let life = 0.3 + self.roll() * 0.4;
            self.throw(Scrap { life, delay: 0.05, gravity, drag: 3.0, size, color, ..p });
        }
    }

    fn wall(&mut self, world: Ground, hit: &Meets, dir: V3, [core, glow]: [V3; 2], less: f32) {
        let n = hit.normal;
        let side = (0..3).find(|i| n[*i].abs() > 0.5).unwrap_or(1);
        let side = side * 2 + usize::from(n[side] < 0.0);
        let found = world.surfaces.get(hit.which).map_or(0x00b0_aca4, |s| s[side]);
        let stuff = ((found >> 24) as usize).min(MADE_OF.len() - 1);
        let [darts, chips, long, dust] = MADE_OF[stuff];
        let at = add(hit.at, n, 0.04);
        // A miss has to be felt too, so what comes off a wall is drawn larger than it would be.
        let far = (1.05 + length(sub(at, self.eye)) / 15.0).min(2.6);
        // It comes back off the face, leaning the way a ball would bounce.
        let back = add(dir, n, -2.0 * dot(dir, n));
        let way = unit(add(n, back, 0.55));
        let heart = mix(core, WHITE, 0.5);
        let plain = times(light_of(found & 0xff_ffff), world.lit);
        // What stands out against it: ink on a pale wall, paper on a dark one.
        let pale = 0.3 * plain[0] + 0.59 * plain[1] + 0.11 * plain[2] > 0.17;
        let mate = if pale { mix(times(plain, 0.16), INK, 0.35) } else { mix(plain, WHITE, 0.62) };
        let floor = if n[1] > 0.7 { hit.at[1] } else { floor_under(world, at) };

        if !self.much.calm {
            self.star(add(at, n, 0.06), 1.16 * far, 0.075, mate, 1.0);
            self.star(add(at, n, 0.14), 0.85 * far, 0.062, glow, 2.6);
        }
        for i in 0..self.some(darts * less, 4) {
            let speed = (9.0 + self.roll() * 8.0) * far;
            let p = self.thrown(Shape::Dart, at, way, 0.97, speed);
            let size = [0.062 * far, 0.062 * far, 0.62 * far * (0.6 + self.roll() * 0.7)];
            let color = times([heart, glow, mate, glow][i as usize % 4], 1.15);
            let life = 0.15 + self.roll() * 0.09;
            self.throw(Scrap { along: true, size, drag: 8.0, life, color, ..p });
        }
        for i in 0..self.some(chips * less, 2) {
            let speed = (2.6 + self.roll() * 5.0) * far.sqrt();
            let mut p = self.thrown(Shape::Chip, at, way, 0.92, speed);
            p.vel[1] += 1.4;
            let size = (0.045 + self.roll() * self.roll() * 0.085) * 1.45 * far;
            let size = [size * if long > 2.0 { 0.5 } else { 1.0 }, size * 0.6, size * long];
            let k = 0.75 + self.roll() * 0.45;
            let color = match i % 2 {
                1 if stuff == GRASS => [0.12, 0.24, 0.05],
                1 => mate,
                _ => plain,
            };
            let bounce = Some(if stuff == SOFT { 0.05 } else { 0.34 });
            let spin = 8.0 + self.roll() * 22.0;
            let p = self.tumbling(p, spin);
            let life = 0.75 + self.roll() * 0.6;
            self.throw(Scrap { size, gravity: 17.0, floor, bounce, life, color: times(color, k), ..p });
        }
        let dust = if self.much.fine { (dust * less).round() } else { dust.min(2.0) };
        for i in 0..dust as u32 {
            let speed = 2.6 + self.roll() * 1.8;
            let mut vel = self.way(way, 0.75, speed);
            vel[1] += 0.4;
            // Between the wall's color and what stands out on it, or it can't be seen there.
            let color = mix(plain, mate, if i % 2 == 1 { 0.75 } else { 0.15 } + self.roll() * 0.15);
            let size = [(0.22 + self.roll() * 0.12) * far; 3];
            let (turned, spin) = (self.roll() * TAU, (self.roll() - 0.5) * 1.6);
            let life = 0.17 + self.roll() * 0.13;
            let p = Scrap::new(Kind::Cloud, add(at, n, 0.1), vel);
            self.throw(Scrap { drag: 7.0, size, swell: [0.9, 16.0], turned, spin, life, color, ..p });
        }
        let size = (0.78 + self.roll() * 0.2) * far.sqrt().min(1.5);
        self.mark(hit, size, glow, true, None, 0.0);
        self.light(1, add(hit.at, n, 0.35), glow, 7.0, 0.11, 5.0);
    }

    /// A rail goes into water: a column thrown up on the way it was going, and a crown round it. Drops
    /// and rings of the water itself are the map's.
    pub fn splash(&mut self, at: V3, [x, z]: [f32; 2]) {
        let far = (1.05 + length(sub(at, self.eye)) / 15.0).min(2.6);
        let (up, [foam, deep]) = (unit([x * 0.35, 1.0, z * 0.35]), [FOAM, DEEP].map(light_of));
        for [wide, from, by, size] in [[0.17, 5.5, 6.5, 0.1], [0.85, 2.8, 3.2, 0.09]] {
            for i in 0..self.some(18.0, 4) {
                let speed = (from + self.roll() * by) * far.sqrt();
                let p = self.thrown(Shape::Drop, add(at, UP, 0.05), up, wide, speed);
                let s = size * (0.6 + self.roll() * 0.8) * far;
                let size = [s, s, s * (1.6 + self.roll() * 1.4)];
                let (life, color) = (0.5 + self.roll() * 0.35, if i % 3 == 0 { deep } else { foam });
                self.throw(Scrap { along: true, size, gravity: 17.0, drag: 1.2, floor: at[1], life, color, ..p });
            }
        }
        for i in 0..self.some(6.0, 2) {
            let speed = 2.0 + self.roll() * 2.0;
            let vel = self.way(up, 0.9, speed);
            // One dark one, low and behind the rest.
            let (on, color) = if i == 0 { (0.4 * far, deep) } else { (0.0, foam) };
            let size = [(0.24 + self.roll() * 0.16) * far; 3];
            let (life, turned) = (0.2 + self.roll() * 0.16, self.roll() * TAU);
            let p = Scrap::new(Kind::Cloud, [at[0] + x * on, at[1] + 0.12, at[2] + z * on], vel);
            self.throw(Scrap { drag: 5.0, size, swell: [0.9, 14.0], turned, life, color, ..p });
        }
    }

    // --- our own feet: somebody else's dust round a corner would give them away

    /// Thrown out over a surface with this normal.
    fn dust(&mut self, world: Ground, at: V3, n: V3, count: f32, reach: f32, size: f32) {
        let [u, v] = across(n);
        let all = self.some(count, 3);
        for i in 0..all {
            let (sin, cos) = ((i as f32 + self.roll() * 0.7) / all as f32 * TAU).sin_cos();
            let speed = reach * (6.0 + self.roll() * 3.0);
            let vel = std::array::from_fn(|k| (u[k] * cos + v[k] * sin) * speed + n[k] * 0.7);
            let size = [size * (0.7 + self.roll() * 0.6); 3];
            let (life, turned) = (0.2 + self.roll() * 0.12, self.roll() * TAU);
            let grey = if i % 2 == 1 { 0.8 } else { 0.5 } * world.lit;
            let color = times([1.0, 0.98, 0.94], grey);
            let p = Scrap::new(Kind::Cloud, add(at, n, 0.08), vel);
            self.throw(Scrap { drag: 7.0, size, swell: [0.6, 12.0], life, turned, color, ..p });
        }
    }

    /// The rail throws us off a wall or the floor at `at`.
    pub fn kicked_off<'a>(&mut self, world: impl Into<Ground<'a>>, at: V3, body: V3, color: V3) {
        let world = world.into();
        let n = unit(sub(body, at));
        self.dust(world, at, n, 10.0, 1.0, 0.2);
        let [u, v] = across(n);
        let pale = mix(color, WHITE, 0.6);
        let all = self.some(14.0, 5);
        for i in 0..all {
            let (sin, cos) = ((i as f32 + self.roll() * 0.4) / all as f32 * TAU).sin_cos();
            let speed = if i % 2 == 1 { 11.0 } else { 7.0 };
            let vel = std::array::from_fn(|k| (u[k] * cos + v[k] * sin) * speed);
            let p = Scrap::new(Kind::Solid(Shape::Dart), add(at, n, 0.05), vel);
            let life = 0.18 + self.roll() * 0.06;
            let color = if i % 3 == 0 { pale } else { color };
            self.throw(Scrap { along: true, drag: 9.0, size: [0.05, 0.05, 0.42], life, color, ..p });
        }
    }

    /// We came down this fast.
    pub fn landed<'a>(&mut self, world: impl Into<Ground<'a>>, feet: V3, speed: f32) {
        let world = world.into();
        let hard = ((speed - 9.0) / 9.0).min(1.0);
        if hard > 0.0 {
            self.dust(world, feet, UP, 5.0 + 8.0 * hard, 0.8 + 0.7 * hard, 0.13 + 0.1 * hard);
        }
    }

    /// We left in a dash, this way.
    pub fn dashed<'a>(&mut self, world: impl Into<Ground<'a>>, feet: V3, way: V3) {
        let world = world.into();
        self.dust(world, feet, unit([-way[0], 0.35, -way[2]]), 6.0, 0.45, 0.13);
    }
}
