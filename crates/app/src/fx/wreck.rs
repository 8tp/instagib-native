//! A robot that was shot comes apart (`src/game/character/gibs.ts`): for two frames it stands and
//! flares up, then every part leaves along the shot, the nearer to where it struck the harder.

use ig_render::{BONES, Clips, Dress, Mat4, Pose, Shape, Wreck, people};

use super::{
    Fx, Killed, Kind, Scrap, Struck, Turn, V3, WHITE, about, add, dot, length, mix, rows, smooth, sub, then, times,
    unit,
};

const HOLD: f32 = 0.034;
const LASTS: f32 = 2.1;
const GRAVITY: f32 = 20.0;
const DRAG: f32 = 1.5;
const BOUNCE: f32 = 0.38;
/// Seconds until a part has shrunk away.
const SHRINKS: f32 = 0.35;
const FLARE: f32 = 0.085;

/// What goes along with something else: the shoulders with the chest, the crest with the head.
const WITH: [(&str, &str); 3] = [("clavicle.L", "chest"), ("clavicle.R", "chest"), ("crest", "head")];
/// And where less is drawn, whole limbs.
const ROUGH: [(&str, &str); 10] = [
    ("spine", "chest"),
    ("neck", "head"),
    ("foreArm.L", "upperArm.L"),
    ("hand.L", "upperArm.L"),
    ("foreArm.R", "upperArm.R"),
    ("hand.R", "upperArm.R"),
    ("shin.L", "thigh.L"),
    ("foot.L", "thigh.L"),
    ("shin.R", "thigh.R"),
    ("foot.R", "thigh.R"),
];

#[derive(Clone, Copy, Default)]
struct Part {
    /// Its middle, when it died and now.
    from: V3,
    at: V3,
    vel: V3,
    turn: Turn,
    axis: V3,
    spin: f32,
    reach: f32,
    shrinks_at: f32,
    landed: Option<f32>,
    /// Too high for too long: away with it.
    ended: Option<f32>,
    size: f32,
}

/// The hat comes off, turns over in the air, bounces, and rolls away on its brim.
struct Hat {
    at: V3,
    vel: V3,
    turn: Turn,
    spin: V3,
}

pub struct Wreckage {
    pose: Pose,
    dress: Dress,
    hat: Option<Hat>,
    parts: [Part; BONES],
    /// Which part each bone goes with.
    with: [usize; BONES],
    age: f32,
    floor: f32,
    knee: f32,
    large: f32,
    calm: bool,
    sheds: f32,
}

fn through(pose: &Pose, bone: usize, p: V3) -> V3 {
    let m = &pose[bone * 12..];
    std::array::from_fn(|r| m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3])
}

impl Wreckage {
    pub(super) fn new(fx: &mut Fx, _: &Clips, k: &Killed, hit: Option<Struck>, large: f32, floor: f32) -> Wreckage {
        let (pose, people, kind) = (k.body.bones, people(), k.body.dress.body);
        let much = fx.much;
        let mut with: [usize; BONES] = std::array::from_fn(|i| i);
        let rough: &[_] = if much.calm || !much.fine { &ROUGH } else { &[] };
        for (bone, lead) in WITH.iter().chain(rough) {
            if let (Some(bone), Some(lead)) = (people.bone(bone), people.bone(lead)) {
                with[bone] = lead;
            }
        }
        let (head, chest) = (people.bone("head"), people.bone("chest").unwrap_or(0));
        let middle = add(through(&pose, chest, people.part(kind, chest).0), [0.0, -0.05, 0.0], 1.0);
        let slower = if much.calm { 0.55 } else { 1.0 };
        let drift = times(k.body.vel, 0.35);
        let feet = k.body.feet;
        let high = hit.is_some_and(|h| h.at[1] > feet[1] + 1.38);
        let mut parts = [Part::default(); BONES];
        for (i, p) in parts.iter_mut().enumerate() {
            let (rest, reach) = people.part(kind, i);
            if with[i] != i || (reach == 0.0 && i != chest) {
                continue;
            }
            let at = through(&pose, i, rest);
            let mut off = sub(at, middle);
            if length(off) < 0.12 {
                let (sin, cos) = (fx.roll() * super::TAU).sin_cos();
                off = [cos * 0.3, 1.0, sin * 0.3];
            }
            let out = unit(off);
            let speed = 2.8 + fx.roll() * 3.6;
            let up = 2.0 + fx.roll() * 2.8 + if Some(i) == head { 0.9 } else { 0.0 };
            let any = |fx: &mut Fx, k: f32| (fx.roll() - 0.5) * k;
            let mut vel = [out[0] * speed + any(fx, 1.2), out[1] * speed * 0.6 + up, out[2] * speed + any(fx, 1.2)];
            let mut axis = fx.any_way();
            let mut spin = 5.0 + fx.roll() * 9.0;
            if let Some(Struck { at: hit, dir }) = hit {
                let r = sub(at, hit);
                let aside = add(r, dir, -dot(r, dir));
                let off = length(aside);
                // How close to the hit it was.
                let near = (-(off / 0.5).powi(2)).exp();
                let away = times(aside, 1.0 / off.max(0.08));
                let push = (2.4 + 7.5 * near) * (0.75 + fx.roll() * 0.5);
                // Whoever fired looks down the rail, so this is what they see of it.
                let out = (3.8 + 7.0 * near) * (0.6 + fx.roll() * 0.8);
                let up = (2.8 + 2.6 * near) * (0.5 + fx.roll() * 0.8);
                vel = [
                    dir[0] * push + away[0] * out + any(fx, 1.6),
                    dir[1] * push * 0.6 + away[1] * out * 0.7 + up,
                    dir[2] * push + away[2] * out + any(fx, 1.6),
                ];
                // A head that was hit goes up, not along.
                if (k.head || high) && Some(i) == head {
                    vel = [vel[0] * 0.4, 6.2, vel[2] * 0.4];
                }
                // It turns over the way it was pushed: about the line across the shot.
                let flat = dir[0].hypot(dir[2]);
                if flat > 0.2 {
                    axis = unit([dir[2] / flat + any(fx, 0.9), any(fx, 0.9), -dir[0] / flat + any(fx, 0.9)]);
                    spin = 6.0 + 16.0 * near + fx.roll() * 6.0;
                }
            }
            *p = Part {
                from: at,
                at,
                vel: times(add(vel, drift, 1.0), slower * large),
                turn: [0.0, 0.0, 0.0, 1.0],
                axis,
                spin: spin * slower,
                reach,
                shrinks_at: 1.15 + fx.roll() * 0.35,
                landed: None,
                ended: None,
                size: 1.0,
            };
        }
        let knee = if floor.is_finite() { floor } else { feet[1] } + 0.5;
        let hat = k.body.hat.map(|at| {
            let strong = if hit.is_some() && (k.head || high) { 1.0 } else { 0.55 };
            let way = hit.map_or_else(
                || [(fx.roll() - 0.5) * 3.0, 0.0, (fx.roll() - 0.5) * 3.0],
                |h| times(h.dir, 2.5 + 2.0 * strong),
            );
            let mut any = |k: f32| (fx.roll() - 0.5) * k;
            let vel = [way[0] + any(1.4), (3.4 + 1.8 * strong) * slower, way[2] + any(1.4)];
            Hat::new(&at, vel, any(1.0) + 0.5, any(9.0))
        });
        let dress = k.body.dress;
        Wreckage { pose, dress, hat, parts, with, age: 0.0, floor, knee, large, calm: much.calm, sheds: 0.0 }
    }

    /// Whether anything is left of it.
    pub(super) fn step(&mut self, fx: &mut Fx, dt: f32) -> bool {
        self.age += dt;
        let t = self.age;
        if t >= LASTS {
            return false;
        }
        if t < HOLD {
            return true;
        }
        if let Some(hat) = &mut self.hat {
            hat.step(dt, self.floor);
        }
        // From 0.3 s on whatever is above the knee is pulled down hard: nothing hangs on the
        // crosshair's line half a second later.
        let late = smooth(0.28, 0.4, t);
        for p in self.parts.iter_mut().filter(|p| p.size > 0.0) {
            let high = p.at[1] > self.knee;
            p.vel[1] -= GRAVITY * if high { 1.0 + 3.0 * late } else { 1.0 } * dt;
            if high && p.vel[1] > 0.0 {
                p.vel[1] *= (-12.0 * late * dt).exp();
            }
            let drag = (-DRAG * dt).exp();
            (p.vel[0], p.vel[2]) = (p.vel[0] * drag, p.vel[2] * drag);
            p.at = add(p.at, p.vel, dt);
            p.turn = then(about(p.axis, p.spin * dt), p.turn);
            // They land, and fade a beat after that.
            let at = match p.landed {
                Some(landed) => p.shrinks_at.max(landed + 0.45),
                None if self.floor == f32::NEG_INFINITY => p.shrinks_at,
                None => f32::INFINITY,
            };
            let mut size = 1.0 - smooth(0.0, 1.0, (t - at) / SHRINKS);
            // Far away they are larger than they were on the body, as soon as they part.
            size *= 1.0 + (self.large - 1.0).max(0.0) * 0.8 * smooth(HOLD, HOLD + 0.07, t);
            if t >= 0.42 && p.landed.is_none() && high {
                p.ended.get_or_insert(t);
            }
            size *= p.ended.map_or(1.0, |at| (1.0 - (t - at) / 0.06).max(0.0));
            p.size = size;
            let low = self.floor + p.reach * 0.45 * size;
            if p.at[1] < low {
                p.at[1] = low;
                p.landed.get_or_insert(t);
                if p.vel[1] < 0.0 {
                    let keeps = if self.calm { 0.0 } else { 0.55 };
                    p.vel = [p.vel[0] * keeps, -p.vel[1] * if self.calm { 0.0 } else { BOUNCE }, p.vel[2] * keeps];
                    p.spin *= keeps;
                }
                let rests = (-5.0 * dt).exp();
                (p.vel[0], p.vel[2], p.spin) = (p.vel[0] * rests, p.vel[2] * rests, p.spin * rests);
            }
        }
        // They drip on their way.
        if t < 0.42 {
            self.sheds += dt * 90.0 * if fx.much.fine { 1.0 } else { 0.3 } * if self.calm { 0.5 } else { 1.0 };
            while self.sheds >= 1.0 {
                self.sheds -= 1.0;
                let p = self.parts[((fx.roll() * BONES as f32) as usize).min(BONES - 1)];
                if p.reach == 0.0 {
                    continue;
                }
                let at = add(p.at, fx.any_way(), p.reach * 0.5);
                let vel = [(fx.roll() - 0.5) * 1.6, fx.roll() * 1.2, (fx.roll() - 0.5) * 1.6];
                let s = (0.03 + fx.roll() * 0.05) * self.large;
                let (size, color) = ([s, s, s * 1.7], times(self.dress.paint.color, 0.8));
                let life = (0.5 - t).clamp(0.04, 0.3);
                let drop = Scrap::new(Kind::Solid(Shape::Drop), at, vel);
                fx.throw(Scrap { along: true, gravity: 15.0, size, life, color, ..drop });
            }
        }
        true
    }

    pub(super) fn draw(&self) -> Wreck {
        let mut bones = self.pose;
        for (i, bone) in bones.as_chunks_mut::<12>().0.iter_mut().enumerate() {
            let p = &self.parts[self.with[i]];
            let turn = rows(p.turn);
            let old = *bone;
            for r in 0..3 {
                for c in 0..4 {
                    // The bone as it was, about the middle of the part it goes with.
                    let of = |k: usize| old[k * 4 + c] - if c == 3 { p.from[k] } else { 0.0 };
                    let v = (0..3).map(|k| turn[r][k] * of(k)).sum::<f32>() * p.size;
                    bone[r * 4 + c] = v + if c == 3 { p.at[r] } else { 0.0 };
                }
            }
        }
        // Struck, it flares up white-hot and breaks apart glowing. Past 80 ms nothing of that is left.
        let (t, color) = (self.age, self.dress.paint.color);
        let (glow, burnt) = match t {
            t if self.calm || t >= FLARE => ([0.0; 3], 0.08),
            t if t < 0.054 => (times(mix(color, WHITE, 0.6), 2.3), 0.7),
            t => (times(mix(color, WHITE, 0.2), 1.7 * (1.0 - smooth(0.05, FLARE, t))), 0.35),
        };
        let hat = self.hat.as_ref().map(|h| h.place(((LASTS - t) / 0.22).clamp(0.001, 1.0)));
        Wreck { dress: self.dress, bones, hat, glow, burnt }
    }
}

/// About how large a hat is.
const BRIM: f32 = 0.17;

impl Hat {
    /// `dice`: 0 to 1, and how it turns like a plate.
    fn new(place: &Mat4, vel: V3, dice: f32, plate: f32) -> Hat {
        // Over backwards.
        let over = [vel[2], 0.0, -vel[0]];
        let over = if dot(over, over) < 0.1 { [1.0, 0.0, 0.0] } else { unit(over) };
        let spin = add(times(over, -(7.0 + dice * 5.0)), [0.0, 1.0, 0.0], plate);
        let m = place;
        let turn = ig_render::turn_of(m);
        Hat { at: [m[3][0], m[3][1], m[3][2]], vel, turn, spin }
    }

    fn up(&self) -> V3 {
        let m = rows(self.turn);
        [m[0][1], m[1][1], m[2][1]]
    }

    fn step(&mut self, dt: f32, floor: f32) {
        self.vel[1] -= 17.0 * dt;
        self.vel = times(self.vel, (-0.35 * dt).exp());
        self.at = add(self.at, self.vel, dt);
        // On its brim it stands higher than lying flat.
        let up = self.up();
        let low = floor + 0.02 + BRIM * (1.0 - up[1] * up[1]).max(0.0).sqrt();
        let mut falls = 0.0;
        if self.at[1] < low {
            self.at[1] = low;
            if self.vel[1] < 0.0 {
                self.vel[1] = if self.vel[1] < -1.2 { -self.vel[1] * 0.42 } else { 0.0 };
            }
            let fast = self.vel[0].hypot(self.vel[2]);
            let slower = (-1.5 * dt).exp();
            (self.vel[0], self.vel[2]) = (self.vel[0] * slower, self.vel[2] * slower);
            if fast > 0.5 {
                self.spin = times([self.vel[2], 0.0, -self.vel[0]], 1.0 / BRIM);
            } else {
                self.spin = times(self.spin, (-9.0 * dt).exp());
                falls = 1.0 - (-7.0 * dt).exp();
            }
        }
        let fast = length(self.spin);
        if fast > 1e-3 {
            self.turn = then(about(times(self.spin, 1.0 / fast), fast * dt), self.turn);
        }
        // At last it falls over onto its flat side.
        let up = self.up();
        let side = [-up[2] * up[1].signum(), 0.0, up[0] * up[1].signum()];
        let off = length(side);
        if falls > 0.0 && off > 1e-3 {
            self.turn = then(about(times(side, 1.0 / off), off.min(1.0).asin() * falls), self.turn);
        }
    }

    fn place(&self, size: f32) -> Mat4 {
        let m = rows(self.turn);
        let column = |c: usize| [m[0][c] * size, m[1][c] * size, m[2][c] * size, 0.0];
        [column(0), column(1), column(2), [self.at[0], self.at[1], self.at[2], 1.0]]
    }
}
