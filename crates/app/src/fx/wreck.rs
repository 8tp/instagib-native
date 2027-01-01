//! A robot that was shot comes apart (`src/game/character/gibs.ts`): every part goes its own way, and
//! whoever got it has picked which. Torn by the rail it stands and flares up for two frames, then the
//! parts leave along the shot, the nearer to where it struck the harder.

use std::sync::OnceLock;

use ig_render::moments::{Dying, Motion, tables};
use ig_render::{BONES, Dress, Pose, Wreck, people};

use super::hat::Hat;
use super::held::{self, Joints};
use super::{Finisher, Fx, Killed, Struck, Turn, V3, about, add, dot, length, rows, smooth, sub, then, times, unit};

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
/// Hit this far above the feet, or higher, it was the head.
const HEAD_AT: f32 = 1.38;

#[derive(Clone, Copy, Default)]
pub(super) struct Part {
    /// Its middle, when it died, when it flew off and now.
    first: V3,
    from: V3,
    pub at: V3,
    pub vel: V3,
    turn: Turn,
    axis: V3,
    spin: f32,
    reach: f32,
    shrinks_at: f32,
    landed: Option<f32>,
    /// Too high for too long: away with it.
    ended: Option<f32>,
    size: f32,
    /// What it was made smaller to.
    whole: f32,
}

impl Part {
    /// Something hangs there, and it goes its own way.
    pub fn flies(&self) -> bool {
        self.whole > 0.0
    }
}

pub(super) struct Wreckage {
    pub how: Finisher,
    pub motion: Motion,
    /// As they stood, and as they stood when the parts flew off.
    first: Pose,
    pose: Pose,
    /// As they are now.
    pub bones: Pose,
    pub dress: Dress,
    hat: Option<Hat>,
    pub parts: [Part; BONES],
    /// Which part each bone goes with.
    with: [usize; BONES],
    pub age: f32,
    flown: bool,
    popped: bool,
    pub floor: f32,
    pub feet: V3,
    pub knee: f32,
    pub large: f32,
    pub calm: bool,
    /// The way the shot went.
    pub dir: V3,
    /// Their right, their back, and which way they keel over.
    pub side: V3,
    back: V3,
    roll: f32,
    /// What everything else goes round.
    pub middle: V3,
    pub look: held::Looks,
    pub sheds: super::sheds::Sheds,
}

pub(super) fn through(pose: &Pose, bone: usize, p: V3) -> V3 {
    let m = &pose[bone * 12..];
    std::array::from_fn(|r| m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3])
}

/// Which bone goes with which, whole and rough.
fn leads(rough: bool) -> [usize; BONES] {
    static BOTH: OnceLock<[[usize; BONES]; 2]> = OnceLock::new();
    BOTH.get_or_init(|| {
        [&[][..], &ROUGH].map(|more| {
            let mut with = std::array::from_fn(|i| i);
            for (bone, lead) in WITH.iter().chain(more) {
                if let (Some(bone), Some(lead)) = (people().bone(bone), people().bone(lead)) {
                    with[bone] = lead;
                }
            }
            with
        })
    })[usize::from(rough)]
}

impl Wreckage {
    pub(super) fn new(fx: &mut Fx, k: &Killed, hit: Option<Struck>, large: f32, floor: f32) -> Wreckage {
        let (pose, people, joints) = (k.body.bones, people(), Joints::get());
        let (much, motion, kind) = (fx.much, k.how.motion(), k.body.dress.body);
        let with = leads(much.calm || !much.fine);
        let middle = through(&pose, joints.chest, people.rest[joints.chest]);
        let slower = if much.calm { 0.55 } else { 1.0 };
        let feet = k.body.feet;
        let high = k.head || hit.is_some_and(|h| h.at[1] > feet[1] + HEAD_AT);
        let mut parts = [Part::default(); BONES];
        for (i, p) in parts.iter_mut().enumerate() {
            let (rest, reach) = people.part(kind, i);
            if with[i] != i || (reach == 0.0 && i != joints.chest) {
                continue;
            }
            let at = through(&pose, i, rest);
            let mut off = sub(at, add(middle, [0.0, -0.05, 0.0], 1.0));
            if length(off) < 0.12 {
                let (sin, cos) = (fx.roll() * super::TAU).sin_cos();
                off = [cos * 0.3, 1.0, sin * 0.3];
            }
            let out = unit(off);
            let speed = motion.speed + fx.roll() * motion.speed_r;
            let up = motion.up + fx.roll() * motion.up_r + if i == joints.head { 0.9 } else { 0.0 };
            let any = |fx: &mut Fx, k: f32| (fx.roll() - 0.5) * k;
            let vel = [out[0] * speed + any(fx, 1.2), out[1] * speed * motion.vert + up, out[2] * speed + any(fx, 1.2)];
            let (axis, spin) = (fx.any_way(), motion.spin + fx.roll() * motion.spin_r);
            *p = Part {
                first: at,
                from: at,
                at,
                vel,
                axis,
                spin,
                reach,
                turn: [0.0, 0.0, 0.0, 1.0],
                shrinks_at: motion.shrink_at + fx.roll() * motion.shrink_at_r,
                landed: None,
                ended: None,
                size: 1.0,
                whole: 1.0,
            };
            if let Some(hit) = hit.filter(|_| k.how.torn()) {
                p.tear(fx, hit, high && i == joints.head);
            }
            p.vel = times(add(p.vel, k.body.vel, 0.35), slower * large);
            p.spin *= slower;
        }
        let hat = k.body.hat.filter(|_| k.how.torn()).map(|at| {
            let strong = if hit.is_some() && high { 1.0 } else { 0.55 };
            let way = hit.map_or_else(
                || [(fx.roll() - 0.5) * 3.0, 0.0, (fx.roll() - 0.5) * 3.0],
                |h| times(h.dir, 2.5 + 2.0 * strong),
            );
            let mut any = |k: f32| (fx.roll() - 0.5) * k;
            let vel = [way[0] + any(1.4), (3.4 + 1.8 * strong) * slower, way[2] + any(1.4)];
            Hat::new(&at, vel, any(1.0) + 0.5, any(9.0))
        });
        let flat = |x: f32, z: f32| unit([x, 0.0, z]);
        Wreckage {
            how: k.how,
            motion,
            first: pose,
            pose,
            bones: pose,
            dress: k.body.dress,
            hat,
            parts,
            with,
            age: 0.0,
            flown: false,
            popped: false,
            floor,
            feet,
            knee: if floor.is_finite() { floor } else { feet[1] } + 0.5,
            large,
            calm: much.calm,
            dir: hit.map_or([0.0; 3], |h| h.dir),
            side: flat(pose[0], pose[8]),
            back: flat(pose[2], pose[10]),
            roll: if fx.roll() < 0.5 { -1.0 } else { 1.0 },
            middle,
            look: held::Looks::new(fx, much.calm),
            sheds: super::sheds::Sheds::default(),
        }
    }

    /// Whether anything is left of it.
    pub(super) fn step(&mut self, fx: &mut Fx, dt: f32) -> bool {
        self.age += dt;
        let (t, hold) = (self.age, self.motion.hold);
        if t >= self.motion.duration {
            return false;
        }
        if t >= hold {
            if !self.flown {
                self.fly();
            }
            if self.how == Finisher::Singularity && t < tables().timing().singularity_pop {
                self.fall_in(t / tables().timing().singularity_pop, dt);
            } else {
                if self.how == Finisher::Singularity && !self.popped {
                    self.pop(fx);
                }
                self.fall(t, dt);
            }
            self.place();
        } else if let Some(buckle) = held::buckle(self.how, t, self.calm) {
            self.bones = held::crumple(&self.first, buckle, [self.side, self.back], self.roll);
            if buckle.twitches {
                self.look.twitch(fx, &mut self.bones, t);
            }
        }
        if let Some(hat) = self.hat.as_mut().filter(|_| t >= hold) {
            hat.step(dt, self.floor);
        }
        self.look.step(fx, t);
        self.shed(fx, dt);
        true
    }

    /// The parts leave from where the body is by now, not from where it was hit.
    fn fly(&mut self) {
        self.flown = true;
        self.pose = self.bones;
        let kind = self.dress.body;
        for (i, p) in self.parts.iter_mut().enumerate().filter(|(_, p)| p.flies()) {
            p.at = through(&self.pose, i, people().part(kind, i).0);
            p.from = p.at;
        }
    }

    /// Everything that is on its way, falls, bounces and is gone.
    fn fall(&mut self, t: f32, dt: f32) {
        let (m, floor, knee) = (self.motion, self.floor, self.knee);
        // From 0.3 s on whatever is above the knee is pulled down hard: nothing hangs on the
        // crosshair's line half a second later.
        let late = smooth(0.28, 0.4, t);
        let drag = (-m.drag * dt).exp();
        let bounce = if self.calm { 0.0 } else { m.bounce };
        for p in self.parts.iter_mut().filter(|p| p.size > 0.0) {
            let high = p.at[1] > knee;
            p.vel[1] -= m.gravity * if high { 1.0 + 3.0 * late } else { 1.0 } * dt;
            if high && p.vel[1] > 0.0 {
                p.vel[1] *= (-12.0 * late * dt).exp();
            }
            (p.vel[0], p.vel[2]) = (p.vel[0] * drag, p.vel[2] * drag);
            if self.how == Finisher::Starburst && late < 0.5 {
                p.vel[1] *= drag;
            }
            p.at = add(p.at, p.vel, dt);
            p.turn = then(about(p.axis, p.spin * dt), p.turn);
            // They land, and fade a beat after that; of some hardly anything is there to land.
            let at = match p.landed {
                _ if m.shrink_at < 0.2 => p.shrinks_at,
                Some(landed) => p.shrinks_at.max(landed + 0.45),
                None if floor == f32::NEG_INFINITY => p.shrinks_at,
                None => f32::INFINITY,
            };
            let mut size = p.whole * (1.0 - smooth(0.0, 1.0, (t - at) / m.shrink_dur));
            // Far away they are larger than they were on the body, as soon as they part.
            size *= 1.0 + (self.large - 1.0).max(0.0) * 0.8 * smooth(m.hold, m.hold + 0.07, t);
            if t >= 0.42 && p.landed.is_none() && high {
                p.ended.get_or_insert(t);
            }
            size *= p.ended.map_or(1.0, |at| (1.0 - (t - at) / 0.06).max(0.0));
            p.size = size;
            let low = floor + p.reach * 0.45 * size;
            if p.at[1] < low {
                p.at[1] = low;
                p.landed.get_or_insert(t);
                if p.vel[1] < 0.0 {
                    let keeps = if bounce > 0.0 { 0.55 } else { 0.0 };
                    p.vel = [p.vel[0] * keeps, -p.vel[1] * bounce, p.vel[2] * keeps];
                    p.spin *= keeps;
                }
                let rests = (-5.0 * dt).exp();
                (p.vel[0], p.vel[2], p.spin) = (p.vel[0] * rests, p.vel[2] * rests, p.spin * rests);
            }
        }
    }

    /// Where a black hole would be.
    fn hole(&self) -> V3 {
        add(self.middle, [0.0, 0.07, 0.0], 1.0)
    }

    /// They spiral into a point, ever faster and smaller. `u`: 0 to 1.
    fn fall_in(&mut self, u: f32, dt: f32) {
        let (e, hole) = (u.powf(1.25), self.hole());
        let (sin, cos) = (5.5 * e).sin_cos();
        let near = 1.0 - e * 0.96;
        for p in self.parts.iter_mut().filter(|p| p.flies()) {
            let [x, y, z] = sub(p.first, hole);
            p.at = add(hole, [x * cos - z * sin, y, x * sin + z * cos], near);
            p.turn = then(about(p.axis, p.spin * (1.0 + 5.0 * u) * dt), p.turn);
            p.size = 1.0 - 0.75 * e;
        }
    }

    /// And out again, small.
    fn pop(&mut self, fx: &mut Fx) {
        self.popped = true;
        let (hole, pop) = (self.hole(), tables().timing().singularity_pop);
        let slower = if self.calm { 0.55 } else { 1.0 };
        for p in self.parts.iter_mut().filter(|p| p.flies()) {
            let off = sub(p.first, hole);
            let out = if length(off) < 0.05 { fx.any_way() } else { unit(off) };
            p.at = add(hole, out, 0.05);
            p.vel = times(out, (6.0 + fx.roll() * 4.0) * slower * self.large);
            p.vel[1] += 1.5 * slower;
            (p.size, p.whole) = (0.45, 0.45);
            p.shrinks_at = pop + 0.1 + fx.roll() * 0.2;
            p.spin *= 2.0;
        }
    }

    /// Each bone as it was, about the middle of the part it goes with.
    fn place(&mut self) {
        for (i, bone) in self.bones.as_chunks_mut::<12>().0.iter_mut().enumerate() {
            let p = &self.parts[self.with[i]];
            let turn = rows(p.turn);
            let old = &self.pose[i * 12..];
            for r in 0..3 {
                for c in 0..4 {
                    let of = |k: usize| old[k * 4 + c] - if c == 3 { p.from[k] } else { 0.0 };
                    let v = (0..3).map(|k| turn[r][k] * of(k)).sum::<f32>() * p.size;
                    bone[r * 4 + c] = v + if c == 3 { p.at[r] } else { 0.0 };
                }
            }
        }
    }

    /// Among those who only fall apart, or among those to whom more is done.
    pub(super) fn draw(&self, wrecks: &mut Vec<Wreck>, dying: &mut Vec<Dying>) {
        let (glow, burnt) = self.glows();
        let hat = self.hat.as_ref().map(|h| h.place(((self.motion.duration - self.age) / 0.22).clamp(0.001, 1.0)));
        let body = Wreck { dress: self.dress, bones: self.bones, hat, glow, burnt };
        match self.fate() {
            Some(fate) => dying.push(Dying { body, fate }),
            None => wrecks.push(body),
        }
    }
}

impl Part {
    /// How it leaves a body that the rail tore. `up`: it is a head that was hit, and goes up, not along.
    fn tear(&mut self, fx: &mut Fx, Struck { at: hit, dir }: Struck, up: bool) {
        let tear = tables().tear();
        let any = |fx: &mut Fx, k: f32| (fx.roll() - 0.5) * k;
        let r = sub(self.at, hit);
        let aside = add(r, dir, -dot(r, dir));
        let off = length(aside);
        // How close to the hit it was.
        let near = (-(off / tear.reach).powi(2)).exp();
        let away = times(aside, 1.0 / off.max(0.08));
        let push = (tear.along + tear.along_near * near) * (0.75 + fx.roll() * 0.5);
        // Whoever fired looks down the rail, so this is what they see of it.
        let out = (tear.out + tear.out_near * near) * (0.6 + fx.roll() * 0.8);
        let rise = (tear.up + tear.up_near * near) * (0.5 + fx.roll() * 0.8);
        self.vel = [
            dir[0] * push + away[0] * out + any(fx, 1.6),
            dir[1] * push * 0.6 + away[1] * out * 0.7 + rise,
            dir[2] * push + away[2] * out + any(fx, 1.6),
        ];
        if up {
            self.vel = [self.vel[0] * 0.4, tear.head_up, self.vel[2] * 0.4];
        }
        // It turns over the way it was pushed: about the line across the shot.
        let flat = dir[0].hypot(dir[2]);
        if flat > 0.2 {
            self.axis = unit([dir[2] / flat + any(fx, 0.9), any(fx, 0.9), -dir[0] / flat + any(fx, 0.9)]);
            self.spin = 6.0 + 16.0 * near + fx.roll() * 6.0;
        }
    }
}
