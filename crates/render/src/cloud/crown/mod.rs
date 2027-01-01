//! An unusual effect: particles over the crown of a hat. What is fastened to it is placed anew each
//! time; what is free begins there and then goes its own way.

mod bolts;
mod drift;
mod fire;
mod rings;

use serde::Deserialize;

use super::{Cloud, Dice, Form, GOLDEN, Mood, P3, PI, Seen, Spark, TAU, hash, mix, read, smooth};
use crate::math::Mat4;

/// As much of the head's way do those take along that belong over it. The rest is their trail.
const CARRY: f64 = 0.7;
/// Seconds after which an effect that nobody sees rests.
const RESTS: f64 = 0.25;
/// Nobody walks that far in one picture.
const TELEPORT: f64 = 2.5;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Embers,
    Orbit,
    Halo,
    Storm,
    Aura,
    Plasma,
    Prism,
    Galaxy,
    Ghostfire,
    Hearts,
    Binary,
    Sunbeams,
    Bubbles,
    Frostbite,
    Voidrift,
    Fireflies,
    Cosmic,
    Lightning,
    Sakura,
}

#[derive(Debug, Deserialize)]
pub(super) struct CrownHead {
    pub id: String,
    kind: Kind,
    /// Which part of the effect, and how many of it.
    roles: Vec<(u8, usize)>,
    dark: usize,
    strips: [usize; 2],
    pub gain: f64,
    /// From where to where it fades, in metres.
    pub far: [f64; 2],
    lift: f64,
    /// How much it covers what is behind it.
    pub covers: f64,
    pub aura: super::aura::Style,
}

/// A particle.
#[derive(Clone, Copy, Debug)]
struct Bit {
    at: P3,
    vel: P3,
    /// Below 0: begins anew, somewhere in the middle of its life.
    age: f64,
    life: f64,
    seed: f64,
    /// It is there while this is below the share that is shown.
    rank: f64,
    on: bool,
    role: u8,
    /// Which of its role.
    n: usize,
    own: f64,
}

/// How a free particle begins.
struct Start {
    y: f64,
    /// Up, and by chance as much more.
    up: [f64; 2],
    life: [f64; 2],
    /// How much of the head's speed it takes with it.
    takes: f64,
}

/// Up to four flashes, each with a fork, as they are now.
#[derive(Clone, Debug, Default)]
struct Bolts {
    path: [[P3; 10]; 4],
    fork: [[P3; 6]; 4],
    from: [P3; 4],
    to: [P3; 4],
    /// Seconds until each goes another way, and until it has another end.
    next: [f64; 4],
    left: [f64; 4],
    flick: [f64; 4],
    way: [[f64; 2]; 4],
    gap: [bool; 4],
}

/// The one flash of a storm.
#[derive(Clone, Copy, Debug)]
struct Strike {
    age: f64,
    next: f64,
    again: bool,
    forked: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct Crown {
    pub which: u8,
    head: &'static CrownHead,
    pub cloud: Cloud,
    bits: Vec<Bit>,
    dice: Dice,
    /// Seconds, slower when calm.
    t: f64,
    place: [[f64; 4]; 4],
    /// Its middle, and the head's speed and the way it went.
    pub at: P3,
    vel: P3,
    moved: P3,
    /// How it was when somebody last saw it.
    pub seen: Seen,
    unseen: f64,
    fresh: bool,
    bolts: Bolts,
    strike: Strike,
    /// Ghostfire's cold flicker, and when it changes.
    flick: [f64; 2],
}

impl Crown {
    pub fn new(which: u8, mut dice: Dice) -> Crown {
        let all = &read().head.crowns;
        let head = &all[usize::from(which) % all.len()];
        let roles = head.roles.iter().flat_map(|(role, many)| (0..*many).map(|n| (*role, n)));
        let bits: Vec<Bit> = roles
            .enumerate()
            .map(|(i, (role, n))| Bit {
                at: [0.0; 3],
                vel: [0.0; 3],
                age: -1.0,
                life: 1.0,
                seed: dice.roll(),
                rank: rank(head.kind, role, n).unwrap_or((i as f64 * GOLDEN).fract()),
                on: false,
                role,
                n,
                own: 0.0,
            })
            .collect();
        Crown {
            which,
            head,
            cloud: Cloud::new(bits.len(), head.strips),
            bits,
            dice,
            t: 0.0,
            place: [[0.0; 4]; 4],
            at: [0.0; 3],
            vel: [0.0; 3],
            moved: [0.0; 3],
            seen: Seen::NEAR,
            unseen: 0.0,
            fresh: true,
            bolts: Bolts::default(),
            strike: Strike { age: 9.0, next: 0.6, again: false, forked: false },
            flick: [1.0, 0.0],
        }
    }

    /// How bright it is from there, and how bright any of it may be and has to be.
    pub fn light(&self, metre: f64, far: f64) -> [f64; 3] {
        let near = 1.0 - smooth(self.head.far[0], self.head.far[1], far);
        [
            (0.5 + 0.5 * smooth(8.0, 60.0, metre)) * self.head.gain * near,
            1.0 + 1.4 * smooth(10.0, 80.0, metre),
            0.85 * (1.0 - smooth(25.0, 90.0, metre)) * near,
        ]
    }

    pub fn covers(&self) -> f64 {
        self.head.covers
    }

    /// `seen`: how it was in the last picture, if it was there.
    pub fn step(&mut self, crown: &Mat4, seen: Option<Seen>, mood: Mood, dt: f64) {
        let dt = dt.clamp(0.0, 0.1);
        self.t += dt * if mood.calm { 0.6 } else { 1.0 };
        self.go(crown, dt);
        match seen {
            Some(seen) => (self.seen, self.unseen) = (seen, 0.0),
            None => self.unseen += dt,
        }
        self.cloud.clear();
        if self.unseen > RESTS {
            // When it comes back, nothing stands where it was left.
            self.fresh = true;
            return;
        }
        if self.fresh {
            self.fresh = false;
            self.bits.iter_mut().for_each(|b| b.on = false);
        }
        let metre = self.seen.metre;
        let mut share = match metre {
            70.0.. => 1.0,
            30.0.. => mix(0.6, 1.0, (metre - 30.0) / 40.0),
            12.0.. => mix(0.4, 0.6, (metre - 12.0) / 18.0),
            _ => 0.25,
        };
        share *= if mood.low { 0.55 } else { 1.0 } * if mood.calm { 0.7 } else { 1.0 };
        let (share, calm) = (share.max(0.2), mood.calm);
        match self.head.kind {
            Kind::Embers => self.embers(dt, share),
            Kind::Aura => self.aura(dt, share),
            Kind::Orbit => self.orbit(share, calm),
            Kind::Halo => self.halo(dt, share),
            Kind::Storm => self.storm(dt, share, calm),
            Kind::Plasma => self.plasma(dt, share, calm),
            Kind::Prism => self.prism(share),
            Kind::Galaxy => self.galaxy(share),
            Kind::Ghostfire => self.ghostfire(dt, share),
            Kind::Hearts => self.hearts(dt, share, calm),
            Kind::Binary => self.binary(share, calm),
            Kind::Sunbeams => self.sunbeams(dt, share),
            Kind::Bubbles => self.bubbles(dt, share, calm),
            Kind::Frostbite => self.frostbite(dt, share),
            Kind::Voidrift => self.voidrift(dt, share, calm),
            Kind::Fireflies => self.fireflies(share),
            Kind::Cosmic => self.cosmic(share),
            Kind::Lightning => self.lightning(dt, share, calm),
            Kind::Sakura => self.sakura(dt, share),
        }
    }

    /// Follows the head.
    fn go(&mut self, crown: &Mat4, dt: f64) {
        self.place = crown.map(|c| c.map(f64::from));
        self.place[3] = {
            let [x, y, z] = self.spot([0.0, self.head.lift, 0.0]);
            [x, y, z, 1.0]
        };
        let [x, y, z, _] = self.place[3];
        let way: P3 = [x - self.at[0], y - self.at[1], z - self.at[2]];
        let far = way.iter().map(|v| v * v).sum::<f64>() > TELEPORT * TELEPORT;
        self.at = [x, y, z];
        self.moved = [0.0; 3];
        if self.fresh || far {
            self.vel = [0.0; 3];
            self.fresh = true;
        } else if dt > 0.0 {
            self.moved = way;
            let k = 1.0 - (-12.0 * dt).exp();
            self.vel = std::array::from_fn(|i| self.vel[i] + (way[i] / dt - self.vel[i]) * k);
        }
    }

    /// A spot over the head, in the world.
    fn spot(&self, [x, y, z]: P3) -> P3 {
        let m = &self.place;
        std::array::from_fn(|r| m[0][r] * x + m[1][r] * y + m[2][r] * z + m[3][r])
    }

    /// On a level circle around the crown.
    fn around(&self, angle: f64, radius: f64, y: f64) -> P3 {
        self.spot([angle.cos() * radius, y, angle.sin() * radius])
    }

    /// Goes through all particles that are shown now and keeps what becomes of them.
    fn each(&mut self, share: f64, mut f: impl FnMut(&mut Crown, &mut Bit)) {
        for i in 0..self.bits.len() {
            let mut b = self.bits[i];
            if b.rank >= share {
                self.bits[i].on = false;
                continue;
            }
            if !b.on {
                (b.on, b.age) = (true, -1.0);
            }
            f(self, &mut b);
            self.bits[i] = b;
        }
    }

    fn put(&mut self, at: P3, color: P3, alpha: f64, size: f64, cell: Form, turn: f64) {
        self.cloud.put(at, color, alpha, size, cell, turn);
    }

    fn put_dark(&mut self, at: P3, color: P3, alpha: f64, size: f64, cell: Form, turn: f64) {
        self.cloud.dark.push(Spark { at, color, alpha, size, cell, turn });
    }

    fn knot(&mut self, strip: usize, at: P3, color: P3, wide: f64) {
        self.cloud.strips.push(strip, at, color, wide);
    }

    /// Older by `dt`. When it is new or at its end it begins again, in the first case somewhere in
    /// the middle of its life.
    fn lives(&mut self, b: &mut Bit, dt: f64, begin: impl Fn(&mut Crown, &mut Bit, bool)) {
        if b.age < 0.0 {
            begin(self, b, true);
        }
        b.age += dt;
        if b.age >= b.life {
            begin(self, b, false);
        }
    }

    /// From a level disc over the crown, along with some of the head's motion.
    fn rise(&mut self, b: &mut Bit, radius: f64, s: &Start, midway: bool) {
        let a = self.dice.roll() * TAU;
        let r = self.dice.roll().sqrt() * radius;
        let at = self.spot([0.0, s.y, 0.0]);
        b.at = [at[0] + a.cos() * r, at[1], at[2] + a.sin() * r];
        b.vel[0] = a.cos() * 0.03 + self.vel[0] * s.takes;
        b.vel[1] = s.up[0] + self.dice.roll() * s.up[1] + self.vel[1] * s.takes * 0.5;
        b.vel[2] = a.sin() * 0.03 + self.vel[2] * s.takes;
        b.life = s.life[0] + self.dice.roll() * s.life[1];
        b.seed = self.dice.roll();
        b.own = a;
        self.midway(b, midway);
    }

    /// From a ring around the crown, which it goes around at first.
    fn rise_ring(&mut self, b: &mut Bit, radius: f64, swirl: f64, s: &Start, midway: bool) {
        let a = self.dice.roll() * TAU;
        b.at = self.around(a, radius, s.y);
        b.vel[0] = -a.sin() * swirl + self.vel[0] * s.takes;
        b.vel[2] = a.cos() * swirl + self.vel[2] * s.takes;
        b.vel[1] = s.up[0] + self.dice.roll() * s.up[1] + self.vel[1] * s.takes * 0.5;
        b.life = s.life[0] + self.dice.roll() * s.life[1];
        b.seed = self.dice.roll();
        self.midway(b, midway);
    }

    fn midway(&mut self, b: &mut Bit, midway: bool) {
        b.age = if midway { self.dice.roll() * b.life } else { 0.0 };
        if midway {
            b.fly(b.age);
        }
    }

    /// Takes one along with the head.
    fn carry(&self, b: &mut Bit) {
        for i in 0..3 {
            b.at[i] += self.moved[i] * CARRY;
        }
    }

    /// The level way from there to whoever looks.
    fn to_eye(&self, from: P3) -> [f64; 2] {
        let (x, z) = (self.seen.eye[0] - from[0], self.seen.eye[2] - from[2]);
        let long = x.hypot(z);
        let long = if long == 0.0 { 1.0 } else { long };
        [x / long, z / long]
    }

    /// A burst that waits for its turn.
    fn waits(b: &mut Bit, dt: f64) -> bool {
        if b.age < 0.0 {
            (b.age, b.life) = (1.0, 0.0);
        }
        b.age += dt;
        b.age >= b.life
    }

    /// Where a glint that comes and goes is now, chosen anew each time it was gone.
    fn glint(&mut self, b: &mut Bit, beat: f64, times: f64) -> bool {
        if beat <= 0.0 {
            b.own = -1.0;
            return false;
        }
        if b.own < 0.0 {
            b.own = self.dice.roll() * times;
        }
        true
    }

    /// Away from `at` to all sides.
    fn burst(&mut self, b: &mut Bit, at: P3, speed: [f64; 2]) {
        let u = self.dice.roll() * 2.0 - 1.0;
        let a = self.dice.roll() * TAU;
        let (s, fast) = ((1.0 - u * u).sqrt(), speed[0] + self.dice.roll() * speed[1]);
        let [vx, vy, vz] = self.vel;
        b.at = at;
        b.vel = [a.cos() * s * fast + vx, u * fast + 0.2 + vy, a.sin() * s * fast + vz];
        b.age = 0.0;
        b.life = 0.15 + self.dice.roll() * 0.15;
    }
}

impl Bit {
    fn fly(&mut self, dt: f64) {
        for i in 0..3 {
            self.at[i] += self.vel[i] * dt;
        }
    }

    /// How much of its life is over.
    fn gone(&self) -> f64 {
        self.age / self.life
    }
}

/// Which go first when an effect is seen from far: whole groups, never one of a group. `None`: any.
fn rank(kind: Kind, role: u8, n: usize) -> Option<f64> {
    let group = |n: usize, more: f64| Some(((n as f64 + more) * GOLDEN).fract());
    match (kind, role) {
        (Kind::Orbit, 0 | 3) => group(n / 2, 0.5),
        (Kind::Binary, 0) => group(n / 7, 0.3),
        (Kind::Binary, 2) => group(n / 5, 0.6),
        (Kind::Prism, 0) => Some(((n % 8) as f64 * GOLDEN + 0.1).fract()),
        (Kind::Orbit | Kind::Aura, 2)
        | (Kind::Galaxy | Kind::Sunbeams | Kind::Cosmic | Kind::Frostbite, 0)
        | (Kind::Plasma | Kind::Lightning | Kind::Fireflies, 0 | 1)
        | (Kind::Voidrift, 1) => Some(0.0),
        _ => None,
    }
}
