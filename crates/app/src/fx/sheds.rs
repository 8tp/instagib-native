//! What leaves a dying robot where its armour was (`particles` in `src/game/character/gibs.ts`).
//! Nothing that glows is there half a second after the hit.

use ig_render::Shape;
use ig_render::moments::{Form, Made, SPOTS, Spot, tables};

use super::held::{Looks, SLAB, burnt_away, ember_line};
use super::wreck::{Wreckage, through};
use super::{Finisher, Fx, Kind, Scrap, TAU, V3, WHITE, add, length, mix, sub, times, unit};

#[derive(Default)]
pub(super) struct Sheds {
    /// Of what comes a few at a time: how much is due.
    due: f32,
    /// It came all at once, and has.
    done: bool,
    /// Until when they have come.
    until: f32,
}

/// How early a spot goes when somebody is burnt from the feet up, 0 to 1: the sum the shader does.
fn key(i: usize, s: &Spot) -> f32 {
    let any = (i as f32 * 0.618_034).fract();
    let up = (0.5 + (s.at[1] - 1.0) * 0.36 / 0.7).clamp(0.0, 1.0) * 0.85 + any * 0.15;
    any + (up - any) * 0.85
}

impl Wreckage {
    /// Fewer on a slow machine and with calm effects.
    fn share(&self, fx: &Fx) -> f32 {
        let fine = if fx.much.fine { 1.0 } else { 0.3 };
        fine * if self.calm { 0.5 } else { 1.0 }
    }

    fn spot(&self, i: usize) -> (V3, &'static Spot) {
        let s = &tables().spots(self.dress.body)[i % SPOTS];
        (through(&self.bones, s.bone, s.at), s)
    }

    fn any_spot(&self, fx: &mut Fx) -> V3 {
        self.spot((fx.roll() * SPOTS as f32) as usize).0
    }

    /// Away from the middle, flat.
    fn outward(&self, at: V3) -> V3 {
        let off = sub(at, self.middle);
        if off[0].hypot(off[2]) < 1e-3 { [0.0; 3] } else { unit([off[0], 0.0, off[2]]) }
    }

    fn base(&self) -> f32 {
        if self.floor.is_finite() { self.floor } else { self.feet[1] }
    }

    fn left(&self, life: f32) -> f32 {
        life.min((0.5 - self.age).max(0.04))
    }

    pub(super) fn shed(&mut self, fx: &mut Fx, dt: f32) {
        let t = self.age;
        match self.how {
            Finisher::Pulse => self.drip(fx, dt, 90.0, 1.0),
            Finisher::Gibstorm => self.drip(fx, dt, 170.0, 1.6),
            Finisher::Nova => self.drip(fx, dt, 60.0, 1.0),
            Finisher::Ember => self.embers(fx, dt),
            Finisher::Derez => self.debris(fx),
            Finisher::Vaporize => self.flakes(fx),
            Finisher::Overload => self.arcs(fx, dt),
            Finisher::Singularity | Finisher::Prism | Finisher::Strike => {}
            // And these all at once.
            _ if t < self.motion.hold || std::mem::replace(&mut self.sheds.done, true) => {}
            Finisher::Starburst => self.spikes(fx),
            Finisher::Voxel => self.cubes(fx),
            Finisher::Shatter => self.splinters(fx),
            Finisher::Confetti => self.cracker(fx),
        }
        self.sheds.until = t;
    }

    /// The parts drip paint while they fly.
    fn drip(&mut self, fx: &mut Fx, dt: f32, rate: f32, large: f32) {
        if self.age < self.motion.hold || self.age > 0.42 {
            return;
        }
        self.sheds.due += dt * rate * self.share(fx) * fx.levels.kills;
        while self.sheds.due >= 1.0 {
            self.sheds.due -= 1.0;
            let at = self.any_spot(fx);
            let vel = [(fx.roll() - 0.5) * 1.6, fx.roll() * 1.2, (fx.roll() - 0.5) * 1.6];
            let s = (0.03 + fx.roll() * 0.05) * large * self.large;
            let (size, color) = ([s, s, s * 1.7], times(self.dress.paint.color, 0.8));
            let drop = Scrap::new(Kind::Solid(Shape::Drop), at, vel);
            fx.throw(Scrap { along: true, gravity: 15.0, size, life: self.left(0.3), color, ..drop });
        }
    }

    /// A flat spike along the way of every part.
    fn spikes(&mut self, fx: &mut Fx) {
        for (i, p) in self.parts.iter().enumerate().filter(|(_, p)| p.flies()) {
            let vel = times(unit(p.vel), (13.0 + fx.roll() * 5.0) * self.large);
            let color = mix(self.dress.paint.color, WHITE, if i % 2 == 1 { 0.0 } else { 0.7 });
            let size = [0.08, 0.08, 0.8].map(|v| v * self.large);
            let dart = Scrap::new(Kind::Solid(Shape::Dart), p.at, vel);
            fx.throw(Scrap { drag: 8.0, along: true, size, life: 0.2, color, ..dart });
        }
    }

    /// The body becomes its own heap of cubes, which drop, bounce and pile up.
    fn cubes(&mut self, fx: &mut Fx) {
        for k in 0..(120.0 * self.share(fx)).round() as usize {
            let (at, spot) = self.spot(k * 5 + 3 + k / SPOTS);
            let out = times(self.outward(at), 0.5 + fx.roll() * 2.1);
            let vel = [out[0] + (fx.roll() - 0.5) * 0.9, fx.roll() * 1.6, out[2] + (fx.roll() - 0.5) * 0.9];
            let v = 0.8 + fx.roll() * 0.4;
            let color = match spot.made {
                Made::Armor => times(self.dress.paint.color, v * 0.7),
                Made::Glow => [0.75 * v; 3],
                Made::Suit => times([0.05, 0.055, 0.07], v),
            };
            let size = [(0.08 + fx.roll() * 0.03) * self.large; 3];
            let (axis, spin, life) = (fx.any_way(), 2.0 + fx.roll() * 7.0, 1.25 + fx.roll() * 0.3);
            let (floor, bounce) = (self.base(), Some(0.38));
            let cube = Scrap::new(Kind::Thing(Form::Cube), at, times(vel, self.large));
            fx.throw(Scrap { gravity: 18.0, floor, bounce, size, axis, spin, life, color, ..cube });
        }
    }

    /// Flat splinters where the body was: they drop, tip over once and lie there.
    fn splinters(&mut self, fx: &mut Fx) {
        for k in 0..(44.0 * self.share(fx)).round() as usize {
            let at = self.spot(k * 5).0;
            let mut vel = times(self.outward(at), (0.6 + fx.roll() * 2.0) * self.large);
            vel[1] = fx.roll() - 0.3;
            let s = (0.12 + fx.roll() * 0.12) * self.large;
            let size = [s, s * 0.12, s * (1.1 + fx.roll())];
            let spin = 4.0 + fx.roll() * 8.0;
            let dart = fx.tumbling(Scrap::new(Kind::Solid(Shape::Dart), at, vel), spin);
            let color = mix(self.dress.paint.color, [0.85, 0.95, 1.0], 0.25 + fx.roll() * 0.7);
            let (life, floor, bounce) = (0.8 + fx.roll() * 0.3, self.base(), Some(0.2));
            fx.throw(Scrap { gravity: 16.0, floor, bounce, size, life, color, ..dart });
        }
    }

    /// Paper fired hard out of the chest, which is down again after half a second, and three streamers.
    fn cracker(&mut self, fx: &mut Fx) {
        let (paper, large) = (tables().confetti(), self.large);
        for k in 0..(110.0 * self.share(fx)).round() as usize {
            let any = |fx: &mut Fx| (fx.roll() - 0.5) * 0.25;
            let at = add(self.middle, [any(fx), (fx.roll() - 0.3) * 0.3, any(fx)], 1.0);
            let (up, (sin, cos)) = (fx.roll() * 0.8 - 0.3, (fx.roll() * TAU).sin_cos());
            let (out, speed) = ((1.0 - up * up).sqrt(), (5.0 + fx.roll() * 6.0) * large);
            let vel = [cos * out * speed, (up * speed).min(4.0), sin * out * speed];
            let spin = 10.0 + fx.roll() * 14.0;
            let flake = fx.tumbling(Scrap::new(Kind::Solid(Shape::Flake), at, vel), spin);
            let size = [(0.08 + fx.roll() * 0.03) * large, (0.05 + fx.roll() * 0.02) * large, 1.0];
            let which = (fx.roll() * paper.len() as f32) as usize % paper.len();
            let color = if k % 8 == 0 { self.dress.paint.color.map(|v| (v * 1.3).min(1.0)) } else { paper[which] };
            let (life, floor) = (1.0 + fx.roll() * 0.35, self.base());
            fx.throw(Scrap { drag: 2.4, gravity: 24.0, floor, size, life, color, ..flake });
        }
        let all = if self.calm { 1 } else { 3 };
        for k in 0..all {
            let (sin, cos) = (k as f32 / all as f32 * TAU + fx.roll() * 0.8).sin_cos();
            let vel = [cos * 4.0 * large, 5.0 + fx.roll() * 2.0, sin * 4.0 * large];
            let p = Scrap::new(Kind::Thing(Form::Cube), add(self.middle, [0.0, 0.1, 0.0], 1.0), vel);
            let (size, life) = ([0.05 * large, 0.008, 0.7 * large], self.left(0.8));
            let color = paper[k * 2 % paper.len()];
            fx.throw(Scrap { drag: 2.2, gravity: 12.0, along: true, size, life, color, ..p });
        }
    }

    /// Embers peel off where it turns to coal.
    fn embers(&mut self, fx: &mut Fx, dt: f32) {
        if self.age > 0.4 {
            return;
        }
        let (line, flames) = (ember_line(self.age, self.motion.hold), tables().flames());
        self.sheds.due += dt * 110.0 * self.share(fx);
        while self.sheds.due >= 1.0 {
            self.sheds.due -= 1.0;
            let mut i = 0;
            for _ in 0..7 {
                i = (fx.roll() * SPOTS as f32) as usize;
                if (self.spot(i).1.at[1] - line).abs() <= 0.25 {
                    break;
                }
            }
            let vel = [(fx.roll() - 0.5) * 0.6, 1.4 + fx.roll() * 1.8, (fx.roll() - 0.5) * 0.6];
            let w = (0.05 + fx.roll() * 0.07) * self.large;
            let size = [w, w, w * (2.2 + fx.roll() * 1.6)];
            let life = self.left(0.16 + fx.roll() * 0.14);
            let color = flames[(fx.roll() * flames.len() as f32) as usize % flames.len()];
            let drop = Scrap::new(Kind::Solid(Shape::Drop), self.spot(i).0, vel);
            fx.throw(Scrap { along: true, size, life, color, ..drop });
        }
    }

    /// Small cubes where a slice blinks out.
    fn debris(&mut self, fx: &mut Fx) {
        let (t, until, slid) = (self.age, self.sheds.until, Looks::slid(self.age, self.calm));
        for (i, [gone, far]) in self.look.bands.into_iter().enumerate() {
            if t < gone || until >= gone || fx.roll() > self.share(fx) + 0.15 {
                continue;
            }
            for _ in 0..if self.calm { 2 } else { 7 } {
                let mut any = |k: f32| (fx.roll() - 0.5) * k;
                let mut at = add(self.middle, self.side, far * slid);
                at = [at[0] + any(0.4), self.feet[1] + (i as f32 + 0.5 + any(0.6)) * SLAB, at[2] + any(0.4)];
                let vel = [any(0.4), any(0.6) - 0.5, any(0.4)];
                let size = [(0.05 + fx.roll() * 0.04) * self.large; 3];
                let (life, color) = (self.left(0.2 + fx.roll() * 0.12), times(self.dress.paint.color, 0.8));
                let cube = Scrap::new(Kind::Thing(Form::Cube), at, vel);
                fx.throw(Scrap { drag: 1.5, size, life, color, ..cube });
            }
        }
    }

    /// Black paper leaves where it is being burnt away, and rises.
    fn flakes(&mut self, fx: &mut Fx) {
        let (was, now) = (burnt_away(self.sheds.until), burnt_away(self.age));
        if now <= was {
            return;
        }
        let [black, pale] = tables().ashes();
        for i in 0..(220.0 * self.share(fx)).round() as usize {
            let k = key(i, &tables().spots(self.dress.body)[i % SPOTS]);
            if k >= now || (k < was && was > 0.0) {
                continue;
            }
            let any = |fx: &mut Fx| (fx.roll() - 0.5) * 2.6;
            let up = (5.0 + fx.roll() * 8.0) * self.large;
            let vel = [self.dir[0] * 1.5 + any(fx), up, self.dir[2] * 1.5 + any(fx)];
            let spin = 3.0 + fx.roll() * 7.0;
            let flake = fx.tumbling(Scrap::new(Kind::Solid(Shape::Flake), self.spot(i).0, vel), spin);
            let s = (0.18 + fx.roll() * 0.16) * self.large;
            let size = [s, s * (0.6 + fx.roll() * 0.5), 1.0];
            // Burnt black, orange where it still glows, a little of it pale.
            let color = match i {
                i if i % 6 == 0 => tables().flames()[1],
                i if i % 5 == 0 => pale,
                _ => black,
            };
            let life = 0.45 + fx.roll() * 0.4;
            fx.throw(Scrap { drag: 3.0, gravity: -2.0, size, life, color, ..flake });
        }
    }

    /// Short lightning from one place on it to another.
    fn arcs(&mut self, fx: &mut Fx, dt: f32) {
        if self.age >= self.motion.hold || self.calm {
            return;
        }
        self.sheds.due += dt / 0.024;
        while self.sheds.due >= 1.0 {
            self.sheds.due -= 1.0;
            let from = self.any_spot(fx);
            let way = sub(self.any_spot(fx), from);
            let to = add(from, way, (0.55 / length(way).max(1e-3)).min(1.0));
            fx.arc(from, to, [1.9, 2.5, 3.6], [0.028, 0.07, 0.06]);
        }
    }
}
