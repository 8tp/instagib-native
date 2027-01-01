//! What every finisher throws into the world (`src/game/fx/finishers.ts`; the robot's own parts are
//! in `wreck.rs`). Each is a shape, a set of colours and one idea of its own.

use ig_render::moments::{Form, tables};
use ig_render::{Shape, turn_of};

use super::kills::{Blast, GOLD};
use super::{
    Finisher, Ground, INK, Kind, Scrap, TAU, Turn, UP, V3, WHITE, across, add, cross, quick, sub, times, unit,
};

/// Turns what points along z to point along `to`.
pub(super) fn toward(to: V3) -> Turn {
    let w = 1.0 + to[2];
    if w < 1e-4 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let long = (to[0] * to[0] + to[1] * to[1] + w * w).sqrt();
    [-to[1] / long, to[0] / long, 0.0, w / long]
}

impl Blast<'_> {
    pub(super) fn finish(&mut self, how: Finisher, world: Ground) {
        match how {
            Finisher::Pulse => self.pulse(world),
            Finisher::Nova => self.nova(world),
            Finisher::Starburst => self.starburst(world),
            Finisher::Voxel => self.voxel(world),
            Finisher::Ember => self.ember(world),
            Finisher::Gibstorm => self.gibstorm(world),
            Finisher::Singularity => self.singularity(world),
            Finisher::Shatter => self.shatter(world),
            Finisher::Confetti => self.confetti(world),
            Finisher::Derez => self.derez(world),
            Finisher::Vaporize => self.vaporize(world),
            Finisher::Overload => self.overload(world),
            Finisher::Prism => self.prism(world),
            Finisher::Strike => self.strike(world),
        }
    }

    fn two(&self) -> [V3; 2] {
        [self.body, self.mate]
    }

    fn plain(&self) -> [V3; 4] {
        [self.mate, self.heart, self.rail, self.body]
    }

    /// From the middle, everywhere along the shot.
    fn wide(&self) -> (V3, V3, f32) {
        (self.mid, self.dir, 1.0)
    }

    /// The one everybody has: a splash of its own colour.
    fn pulse(&mut self, world: Ground) {
        let gold = [self.body, GOLD];
        let own = if self.head { &gold[..] } else { &gold[..1] };
        let (plain, wide) = (self.plain(), self.wide());
        self.open(self.rail, None, 1.75);
        self.drops(own, 26.0, wide, 2.1, 1.6, 1.0);
        self.darts(&plain, 16.0, wide, 2.4, 1.0, 0.0);
        self.darts(&plain, 4.0, (self.mid, times(self.dir, -1.0), 0.9), 1.2, 1.0, 0.0);
        self.tongues(own, 13.0, [1.0, 1.0, 0.0], false);
        self.clouds(&self.two(), 6.0, [1.0, 1.0, 0.0]);
        self.parts(11.0, 1.0);
        self.paint(world, &[self.body], 1.0);
    }

    /// Everything goes up: broad spears leaving the floor, the middle ones first and highest, and a
    /// crown of paper round their feet.
    fn nova(&mut self, world: Ground) {
        let (k, mid) = (self.size, self.mid);
        let spears = [self.body, self.rail, self.body, self.mate, self.heart];
        self.open(self.rail, Some(self.body), 1.5);
        let all = self.fx.some(17.0 * self.more, 7);
        for i in 1..=all {
            let ring = (i % 3) as f32;
            let (sin, cos) = (i as f32 / all as f32 * TAU + self.fx.roll() * 0.4).sin_cos();
            let (r, out) = ((0.1 + 0.3 * ring) * k, 0.8 + 2.2 * ring);
            let up = quick((2.6 - 0.65 * ring + self.fx.roll() * 0.5) * k, 5.5);
            let at = [mid[0] + cos * r, mid[1] - 0.55, mid[2] + sin * r];
            let p = Scrap::new(Kind::Solid(Shape::Dart), at, [cos * out, up, sin * out]);
            let size = [0.27 * k, 0.27 * k, (1.9 - 0.3 * ring) * k];
            let (life, color) = (0.26 + self.fx.roll() * 0.08, self.tint(&spears, i, 0.95));
            self.fx.throw(Scrap { drag: 5.5, along: true, size, life, delay: ring * 0.022, color, ..p });
        }
        self.drops(&[self.body], 30.0, (mid, UP, 0.5), 3.1, 1.5, 1.25);
        self.floor_ring(&self.two(), 14.0, 1.75, 0.0);
        self.parts(11.0, 1.0);
        self.paint(world, &[self.body], 0.95);
    }

    /// Broad rays that stop dead, each with a star of paper where it ends. The stars drop.
    fn starburst(&mut self, world: Ground) {
        let k = self.size;
        let rays = [self.rail, self.heart, self.mate];
        self.open(self.rail, Some(self.mate), 1.6);
        let all = self.fx.some(16.0 * self.more, 8);
        for i in 1..=all {
            let long = i % 2 == 1;
            let p = self.ringed(Kind::Solid(Shape::Dart), (i, all), if long { 1.75 } else { 1.05 }, 16.0, 0.15);
            let wide = if long { 0.3 } else { 0.24 } * k;
            let size = [wide, wide, if long { 1.6 } else { 1.0 } * k];
            let color = if long { self.tint(&rays, i >> 1, 0.95) } else { self.tint(&[self.body], 0, 0.95) };
            self.fx.throw(Scrap { along: true, size, life: 0.26, color, ..p });
            if long {
                let (delay, large) = (0.07 + self.fx.roll() * 0.03, (0.6 + self.fx.roll() * 0.25) * k);
                let color = if (i >> 1) % 2 == 0 { self.body } else { self.heart };
                self.star(add(p.at, p.vel, 1.0 / 16.0), delay, large, color);
            }
        }
        self.drops(&[self.body], 16.0, self.wide(), 1.9, 1.0, 1.1);
        self.parts(9.0, 1.0);
        self.paint(world, &[self.body], 0.95);
    }

    /// Six points: three spikes across one another, flat to the shot.
    fn star(&mut self, at: V3, delay: f32, large: f32, color: V3) {
        let [u, v] = across(self.dir);
        let (turn, bright) = (self.fx.roll() * TAU, 0.85 + self.fx.roll() * 0.15);
        for j in 0..3 {
            let (sin, cos) = (turn + j as f32 * TAU / 6.0).sin_cos();
            let to: V3 = std::array::from_fn(|r| u[r] * cos + v[r] * sin);
            let p = Scrap::new(Kind::Solid(Shape::Dart), add(at, self.dir, -0.05 * j as f32), [0.0; 3]);
            let size = [large * 0.36, large * 0.36, large];
            let color = times(color, bright);
            self.fx.throw(Scrap { turn: toward(to), size, gravity: 7.0, life: 0.34, delay, color, ..p });
        }
    }

    /// Cubes: a square of them runs out, the rest drop and pile up.
    fn voxel(&mut self, world: Ground) {
        let cubes = [self.heart, self.rail, self.mate];
        self.open(self.rail, None, 1.4);
        self.tongues(&self.two(), 8.0, [0.85, 0.9, 0.0], false);
        let all = self.fx.some(32.0 * self.more, 12);
        for i in 1..=all {
            let (odd, small) = (i % 2 == 1, self.size);
            let p = self.ringed(Kind::Thing(Form::Cube), (i, all), 1.0, 8.0, 0.0);
            let (sin, cos) = (i as f32 / all as f32 * TAU).sin_cos();
            let out = if odd { 1.5 } else { 0.95 } / sin.abs().max(cos.abs());
            let vel = add(times(p.vel, out), UP, 1.5);
            let size = [if odd { 0.2 } else { 0.3 } * small; 3];
            let (axis, life) = (self.fx.any_way(), 0.5 + self.fx.roll() * 0.5);
            let color = if odd { self.tint(&cubes, i >> 1, 0.75) } else { self.tint(&[self.body], 0, 0.75) };
            let p = self.bounces(p, 0.35);
            self.fx.throw(Scrap { vel, size, gravity: 12.0, axis, spin: 3.0, life, color, ..p });
        }
        self.parts(8.0, 1.0);
        self.paint(world, &[self.body], 0.95);
    }

    /// Pyre: paper flames that run out over the floor and stand up, soot behind them.
    fn ember(&mut self, world: Ground) {
        let (fire, soot) = (Self::set("fire"), Self::set("soot"));
        let (k, mid, low) = (self.size, self.mid, self.ground());
        self.open(fire[0], Some(fire[2]), 1.75);
        let all = self.fx.some(26.0 * self.more, 9);
        for i in 1..=all {
            let near = i % 3 == 0;
            let (sin, cos) = ((i as f32 + self.fx.roll() * 0.6) / all as f32 * TAU).sin_cos();
            let speed = quick(if near { 0.45 } else { 1.25 } * (0.7 + self.fx.roll() * 0.6) * k, 6.0);
            let up = if near { 6.5 } else { 3.0 } + self.fx.roll() * 3.0;
            let at = [mid[0] + cos * 0.15, low + 0.12, mid[2] + sin * 0.15];
            let p = Scrap::new(Kind::Solid(Shape::Drop), at, [cos * speed, up, sin * speed]);
            let s = (0.18 + self.fx.roll() * 0.15) * k;
            let size = [s, s, s * (2.4 + self.fx.roll() * 1.8)];
            let (life, color) = (0.26 + self.fx.roll() * 0.16, self.tint(fire, i, 0.95));
            // It keeps climbing, so it ends upright.
            self.fx.throw(Scrap { drag: 6.0, gravity: -9.0, along: true, size, life, color, ..p });
        }
        self.tongues(fire, 10.0, [0.9, 1.0, 0.0], false);
        self.clouds(soot, 5.0, [1.1, 1.0, 0.0]);
        self.parts(8.0, 1.0);
        self.paint(world, soot, 0.95);
    }

    /// The heavy one: twice the paint, in lumps that rain down hard.
    fn gibstorm(&mut self, world: Ground) {
        let two = [self.body, self.body, self.shade];
        self.open(self.body, Some(self.shade), 1.7);
        self.drops(&two, 38.0, self.wide(), 2.4, 3.2, 1.6);
        self.tongues(&[self.body], 20.0, [1.2, 1.5, 0.0], false);
        self.darts(&self.plain(), 10.0, self.wide(), 2.2, 1.0, 0.0);
        self.clouds(&two, 6.0, [1.0, 1.0, 0.0]);
        self.parts(22.0, 1.35);
        self.paint(world, &[self.body], 1.25);
    }

    /// Paper falls into a black hole, then all of it comes back out at once. The release has no
    /// flash: by then somebody else may stand there.
    fn singularity(&mut self, world: Ground) {
        let (deep, pop) = (Self::set("deep"), tables().timing().singularity_pop);
        let (k, mid, d) = (self.size, self.mid, self.dir);
        self.open(deep[1], Some(deep[0]), 1.35);
        let [u, v] = across(d);
        let all = self.fx.some(28.0 * self.more, 10);
        for i in 1..=all {
            // In along a curve: aimed a little past the middle.
            let a = i as f32 / all as f32 * TAU + self.fx.roll() * 0.2;
            let (r, life) = ((1.4 + self.fx.roll() * 0.9) * k, pop * (0.7 + self.fx.roll() * 0.3));
            let on = |a: f32, r: f32| -> V3 { std::array::from_fn(|i| (u[i] * a.cos() + v[i] * a.sin()) * r) };
            let (from, past) = (on(a, r), on(a + 1.9, 0.12 * r));
            let p = Scrap::new(Kind::Solid(Shape::Dart), add(mid, from, 1.0), times(sub(past, from), 1.0 / life));
            let color = self.tint(deep, i, 0.95);
            self.fx.throw(Scrap { along: true, size: [0.17 * k, 0.17 * k, 0.8 * k], life, color, ..p });
        }
        for (i, large, color) in [(0.0, 0.88, deep[0]), (1.0, 0.6, INK)] {
            let p = Scrap::new(Kind::Cloud, add(mid, [d[0], 0.0, d[2]], -0.2 * i), [0.0; 3]);
            self.fx.throw(Scrap { size: [large * k; 3], swell: [0.35, 12.0], spin: 14.0, life: pop, color, ..p });
        }
        // Two rings, one behind the other, and the robot's own colour among them.
        let body = [deep[0], self.body, deep[1], INK];
        self.darts(deep, 30.0, self.wide(), 3.1, 1.8, pop);
        self.tongues(&body, 26.0, [1.45, 1.5, pop], false);
        self.clouds(deep, 9.0, [1.2, 1.2, pop]);
        self.floor_ring(deep, 12.0, 1.8, pop);
        self.parts(11.0, 1.0);
        self.paint(world, deep, 1.0);
    }

    /// Glass Jaw: it cracks from the hole outward and drops as flat splinters.
    fn shatter(&mut self, world: Ground) {
        let cold = Self::set("ice");
        let ice = [cold[0], cold[1], cold[2], self.body];
        let (k, crack) = (self.size, [WHITE, self.mate]);
        self.open(ice[1], Some(ice[2]), 1.75);
        let all = self.fx.some(10.0 * self.more, 5);
        for i in 1..=all {
            let reach = 1.1 + self.fx.roll() * 0.7;
            let p = self.ringed(Kind::Solid(Shape::Dart), (i, all), reach, 18.0, 0.5);
            let color = if i % 3 > 0 { self.tint(&crack, i, 0.95) } else { self.tint(&ice, i, 0.95) };
            self.fx.throw(Scrap { along: true, size: [0.05 * k, 0.05 * k, 1.9 * k], life: 0.12, color, ..p });
        }
        for i in 0..self.fx.some(46.0 * self.more, 14) {
            let at = add(self.mid, UP, (self.fx.roll() - 0.5) * 0.9);
            let speed = quick((0.35 + 1.3 * self.fx.roll()) * k, 5.0);
            let p = self.fx.thrown(Shape::Dart, at, self.dir, 1.0, speed);
            let s = (0.2 + self.fx.roll() * self.fx.roll() * 0.34) * k;
            let size = [s, s * 0.12, s * (1.3 + self.fx.roll())];
            let spin = 6.0 + self.fx.roll() * 12.0;
            let p = self.fx.tumbling(self.bounces(p, 0.18), spin);
            let (life, color) = (0.6 + self.fx.roll() * 0.5, self.tint(&ice, i, 0.85));
            self.fx.throw(Scrap { drag: 2.5, gravity: 18.0, size, life, color, ..p });
        }
        self.tongues(&ice, 10.0, [1.05, 0.9, 0.0], false);
        self.clouds(&ice, 6.0, [1.0, 1.0, 0.0]);
        self.paint(world, &ice, 0.85);
    }

    /// Party Foul: a cracker. Paper, ribbons, and no robot.
    fn confetti(&mut self, world: Ground) {
        let candy = Self::set("candy");
        self.open(candy[0], Some(candy[1]), 1.75);
        self.scraps(candy, 52.0 * self.more, (self.dir, 1.0), 1.8, 1.5, 7.0);
        // Ribbons, longer than anything else in here.
        self.darts(candy, 16.0, (self.mid, UP, 0.95), 2.7, 1.6, 0.0);
        self.tongues(candy, 16.0, [1.1, 1.05, 0.0], true);
        self.clouds(candy, 8.0, [1.0, 1.0, 0.0]);
        self.paint(world, candy, 0.8);
    }

    /// Unspool: cut into broad slices that are pulled out sideways, one after the other from the top,
    /// each as wide as the robot was there.
    fn derez(&mut self, world: Ground) {
        let (k, mid) = (self.size, self.mid);
        let slices = [self.body, self.rail, self.body, self.mate, self.body, self.heart];
        self.open(self.rail, Some(self.mate), 1.4);
        // `u` lies flat across the shot; the slices lean, so that their face is seen.
        let u = across(self.dir)[0];
        let n = unit(add(UP, self.dir, -0.75));
        let of = |v: V3| [v[0], v[1], v[2], 0.0];
        let turn = turn_of(&[of(unit(cross(n, u))), of(n), of(u), [0.0, 0.0, 0.0, 1.0]]);
        let all = self.fx.some(13.0 * self.more, 7);
        for i in 0..all {
            let side = if i % 2 == 1 { 1.0 } else { -1.0 };
            let speed = quick((1.15 + self.fx.roll() * 1.1) * k, 8.0) * side;
            let high = (0.95 - 1.9 * (i as f32 + 0.5) / all as f32) * k.min(1.5);
            let at = [mid[0] + u[0] * side * 0.25, mid[1] + high, mid[2] + u[2] * side * 0.25];
            let p = Scrap::new(Kind::Solid(Shape::Dart), at, [u[0] * speed, 0.0, u[2] * speed]);
            let size = [0.6 * k, 0.03 * k, (1.5 + self.fx.roll() * 0.9) * k];
            let (life, color) = (0.26 + self.fx.roll() * 0.12, self.tint(&slices, i >> 1, 0.9));
            self.fx.throw(Scrap { drag: 8.0, turn, size, life, delay: 0.01 * i as f32, color, ..p });
        }
        let all = self.fx.some(24.0 * self.more, 8);
        for i in 1..=all {
            let reach = 0.6 + self.fx.roll() * 1.3;
            let p = self.ringed(Kind::Thing(Form::Cube), (i, all), reach, 8.0, 0.8);
            let size = [(0.07 + self.fx.roll() * 0.1) * k; 3];
            let (life, color) = (0.35 + self.fx.roll() * 0.3, self.tint(&self.two(), i, 0.7));
            self.fx.throw(Scrap { gravity: 9.0, size, life, color, ..p });
        }
        self.parts(9.0, 1.0);
        self.paint(world, &[self.body], 0.95);
    }

    /// Burnt black where it stands, and gone from the feet up: flames lick up it, and all that is left
    /// is black paper going up.
    fn vaporize(&mut self, world: Ground) {
        let (fire, soot, ash) = (Self::set("fire"), Self::set("soot"), Self::set("ash"));
        let (k, mid, low) = (self.size, self.mid, self.ground());
        self.open(fire[1], Some(INK), 1.5);
        let all = self.fx.some(24.0 * self.more, 9);
        for i in 1..=all {
            let late = i as f32 / all as f32;
            let (sin, cos) = (self.fx.roll() * TAU).sin_cos();
            let r = (0.15 + self.fx.roll() * 0.6) * k;
            let at = [mid[0] + cos * r, low + 0.15 + late * 1.1, mid[2] + sin * r];
            let up = quick((0.55 + self.fx.roll() * 0.75) * k, 5.0);
            let p = Scrap::new(Kind::Solid(Shape::Drop), at, [cos * 0.7, up, sin * 0.7]);
            let s = (0.24 + self.fx.roll() * 0.16) * k;
            let size = [s, s, s * (3.0 + self.fx.roll() * 1.6)];
            let (life, color) = (0.2 + self.fx.roll() * 0.1, self.tint(fire, i, 0.95));
            self.fx.throw(Scrap { drag: 5.0, along: true, size, life, delay: late * 0.16, color, ..p });
        }
        self.scraps(ash, 46.0 * self.more, (UP, 0.75), 2.2, 2.5, -1.5);
        let all = self.fx.some(9.0 * self.more, 4);
        for i in 1..=all {
            let late = i as f32 / all as f32;
            let mut aside = || (self.fx.roll() - 0.5) * 1.3 * k;
            let at = [mid[0] + aside(), mid[1] + 0.3 + (1.0 - late) * 0.6, mid[2] + aside()];
            let up = quick((0.8 + self.fx.roll() * 0.9) * k, 4.0);
            let p = Scrap::new(Kind::Cloud, at, [0.0, up, 0.0]);
            let size = [(0.5 + self.fx.roll() * 0.4) * k; 3];
            let (life, turned) = (0.24 + self.fx.roll() * 0.14, self.fx.roll() * TAU);
            let (delay, color) = (0.03 + late * 0.14, self.tint(soot, i, 0.85));
            self.fx.throw(Scrap { drag: 4.0, size, swell: [0.6, 12.0], life, turned, delay, color, ..p });
        }
        self.floor_ring(ash, 9.0, 1.3, 0.0);
        self.paint(world, soot, 1.0);
    }

    /// Bolts cut out of paper jump off it, then the armour bursts.
    fn overload(&mut self, world: Ground) {
        let (volt, blast) = (Self::set("volt"), tables().timing().overload_blast);
        self.open(volt[1], Some(volt[2]), 1.75);
        if !self.fx.much.calm {
            let all = self.fx.some(10.0 * self.more, 4);
            for i in 1..=all {
                let angle = (i as f32 + self.fx.roll() * 0.6) / all as f32 * TAU;
                let long = (1.3 + self.fx.roll() * 0.8) * self.size;
                self.zigzag(angle, long, i as f32 / all as f32 * (blast - 0.02), i);
            }
        }
        let body = [self.body, volt[1], self.body, volt[0]];
        self.darts(volt, 26.0, self.wide(), 2.8, 1.5, blast);
        self.tongues(&body, 22.0, [1.25, 1.3, blast], false);
        self.clouds(volt, 7.0, [1.1, 1.0, blast]);
        self.floor_ring(volt, 11.0, 1.7, blast);
        self.drops(&[self.body], 16.0, self.wide(), 1.9, 1.6, 1.0);
        self.parts(13.0, 1.0);
        self.paint(world, &[self.body], 1.0);
    }

    /// One bolt from the middle outward, there for 75 ms.
    fn zigzag(&mut self, angle: f32, long: f32, delay: f32, i: u32) {
        let (volt, [u, v]) = (Self::set("volt"), across(self.dir));
        let (mut at, each) = (self.mid, long / 4.0);
        for s in 0..4 {
            let (sin, cos) = (angle + if s % 2 == 1 { -0.65 } else { 0.65 }).sin_cos();
            let to: V3 = std::array::from_fn(|r| u[r] * cos + v[r] * sin);
            let p = Scrap::new(Kind::Solid(Shape::Dart), add(at, to, each * 0.5), [0.0; 3]);
            at = add(at, to, each);
            let w = 0.24 * self.size * (1.0 - s as f32 * 0.18);
            let (size, color) = ([w, w, each * 1.45], self.tint(volt, i, 0.95));
            let delay = delay + s as f32 * 0.006;
            self.fx.throw(Scrap { turn: toward(to), size, life: 0.075, delay, color, ..p });
        }
    }

    /// The whole wheel of colours, once round the shot, and all of them on the wall.
    fn prism(&mut self, world: Ground) {
        let (hues, k) = (Self::set("hues"), self.size);
        self.open(WHITE, Some(self.mate), 1.75);
        self.tongues(hues, 30.0, [1.3, 1.25, 0.0], true);
        let all = self.fx.some(24.0 * self.more, 12);
        for i in 1..=all {
            let odd = i % 2 == 1;
            let p = self.ringed(Kind::Solid(Shape::Dart), (i, all), if odd { 1.75 } else { 1.2 }, 10.0, 0.2);
            let size = [0.17 * k, 0.17 * k, if odd { 1.4 } else { 0.9 } * k];
            let (life, color) = (0.2 + self.fx.roll() * 0.08, self.tint(hues, i * hues.len() as u32 / all, 0.95));
            self.fx.throw(Scrap { along: true, size, life, color, ..p });
        }
        for i in 1..=self.fx.some(22.0 * self.more, 8) {
            let speed = quick((0.5 + self.fx.roll() * 1.1) * k, 5.0);
            let mut p = self.fx.thrown(Shape::Dart, self.mid, self.dir, 1.0, speed);
            p.vel[1] += 2.0;
            let s = (0.18 + self.fx.roll() * 0.16) * k;
            let spin = 8.0 + self.fx.roll() * 14.0;
            let p = self.fx.tumbling(self.bounces(p, 0.3), spin);
            let (life, color) = (0.7 + self.fx.roll() * 0.4, self.tint(hues, i * 5, 0.85));
            self.fx.throw(Scrap { drag: 2.5, gravity: 16.0, size: [s, s * 0.35, s * 1.5], life, color, ..p });
        }
        self.parts(8.0, 1.0);
        self.paint(world, &[hues[0], hues[7], hues[4], hues[2], hues[9], hues[1]], 1.0);
    }

    /// Ten pins stand where the robot stood, and the rail is the ball. White, with rings in the
    /// robot's colour; they fly, knock over and roll out.
    fn strike(&mut self, world: Ground) {
        let (d, mid, big) = (self.dir, self.mid, self.size.min(1.5));
        let pins = [Self::set("pins")[0], self.body, Self::set("pins")[0]];
        self.open(self.rail, None, 1.5);
        let flat = d[0].hypot(d[2]).max(1e-3);
        let (ahead, aside) = (d[0] / flat, d[2] / flat);
        // Three floors of them, as tall as the robot.
        let mut i = 0;
        for (row, of) in [4, 3, 3].into_iter().enumerate() {
            let row = row as f32;
            for j in 0..of {
                i += 1;
                if i % 2 == 0 && self.fx.levels.kills < 0.5 {
                    continue;
                }
                let (sin, cos) = ((j as f32 + row * 0.5) / of as f32 * TAU).sin_cos();
                let (x, z) = (cos * 0.21 * big, sin * 0.21 * big);
                let at = [mid[0] + x, mid[1] + (0.52 * row - 0.62) * big, mid[2] + z];
                // Along the shot, and apart from one another across it.
                let (out, on) = ((z * ahead - x * aside) * 17.0, 3.2 + self.fx.roll() * 4.2);
                let mut any = |k: f32| (self.fx.roll() - 0.5) * k;
                let vel = [ahead * on - aside * (out + any(3.0)), 0.0, aside * on + ahead * (out + any(3.0))];
                // Over backwards, the way they were hit, each with a twist of its own.
                let axis = unit([aside + any(0.8), any(0.8), any(0.8) - ahead]);
                let up = 2.2 + self.fx.roll() * 3.4 + row * 0.5;
                let p = Scrap::new(Kind::Thing(Form::Pin), at, times(add(vel, UP, up), big));
                let (spin, life) = (9.0 + self.fx.roll() * 12.0, 1.15 + self.fx.roll() * 0.4);
                let (size, color) = ([0.56 * big; 3], times(self.body, 0.92));
                let p = self.bounces(p, 0.42);
                self.fx.throw(Scrap { gravity: 19.0, size, axis, spin, life, color, ..p });
            }
        }
        self.tongues(&pins, 11.0, [1.05, 0.95, 0.0], false);
        self.clouds(&pins, 5.0, [1.0, 1.0, 0.0]);
        self.darts(&self.plain(), 9.0, self.wide(), 2.2, 1.0, 0.0);
        self.paint(world, &[self.body], 0.85);
    }
}
