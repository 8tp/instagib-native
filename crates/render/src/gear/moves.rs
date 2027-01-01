//! How what somebody wears moves: on springs, in circles, up and down, out of each other's way.

use std::f32::consts::{PI, TAU};

use super::cape::{Ball, Cape};
use super::{Gear, Item, Move, PARTS, Place, wardrobe};
use crate::math::{
    Mat4, Quat, STILL, V3, about, both, cross, dot, eased, long, minus, mul, plus, set, turned, undone, unit,
};
use crate::robot::{Bones, bone, people};

const STEP: f32 = 1.0 / 60.0;
/// Further away than this nothing swings.
const SEEN: f32 = 30.0;

/// Who wears it, where, and who looks.
#[derive(Clone, Copy, Debug)]
pub struct Air<'a> {
    pub root: (V3, Quat),
    pub bones: &'a Bones,
    pub body: u8,
    pub eye: V3,
    /// How fast they go besides what their bones do.
    pub going: V3,
    pub calm: bool,
    pub dt: f32,
}

#[derive(Clone, Copy, Debug)]
struct Loose {
    /// Of a spring: its end, how fast that is, and where it hung last.
    tip: V3,
    vel: V3,
    hung: V3,
    fresh: bool,
    angle: f32,
    time: f32,
    /// As it is now, from where the whole thing is worn.
    at: V3,
    turn: Quat,
}

/// One thing that somebody has on.
#[derive(Clone, Debug)]
pub struct Worn {
    pub gear: Gear,
    item: &'static Item,
    loose: [Loose; PARTS - 1],
    cape: Option<Box<Cape>>,
    /// Where it is, and its loose parts, in the world.
    pub places: [Mat4; PARTS],
}

fn on(air: &Air, bone: usize, from_rest: V3) -> Mat4 {
    let off = minus(from_rest, people().rest[bone]);
    let turn = both(air.root.1, air.bones.turn[bone]);
    let at = plus(air.root.0, turned(air.root.1, air.bones.at[bone]), 1.0);
    set(plus(at, turned(turn, off), 1.0), turn, 1.0)
}

fn from_to(a: V3, b: V3) -> Quat {
    let along = dot(a, b) + 1.0;
    let [x, y, z] = if along > 1e-6 { cross(a, b) } else { [-a[1], a[0], 0.0] };
    let q = [x, y, z, along.max(0.0)];
    let size = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    q.map(|v| v / size)
}

impl Worn {
    /// `seed`, 0 to 1: where in its swing it begins. `rough`: on a slow machine.
    pub fn new(gear: Gear, body: u8, seed: f32, rough: bool) -> Option<Worn> {
        let item = wardrobe().item(gear.item)?;
        let loose = |i: usize| Loose {
            tip: [0.0; 3],
            vel: [0.0; 3],
            hung: [0.0; 3],
            fresh: true,
            angle: 0.0,
            time: seed * 10.0,
            at: item.pivots[usize::from(body)].get(i).copied().unwrap_or_default(),
            turn: STILL,
        };
        let cape = item.cape.as_ref().map(|cuts| Box::new(Cape::new(&cuts[usize::from(rough)], body, rough)));
        let places = [set([0.0; 3], STILL, 1.0); PARTS];
        Some(Worn { gear, item, loose: std::array::from_fn(loose), cape, places })
    }

    pub fn item(&self) -> &'static Item {
        self.item
    }

    pub fn corners(&self) -> &[[[f32; 4]; 2]] {
        self.cape.as_ref().map_or(&[], |c| &c.corners)
    }

    pub fn parts(&self) -> usize {
        self.item.parts()
    }

    pub fn rough(&self) -> bool {
        self.cape.as_ref().is_some_and(|c| c.rough())
    }

    pub fn forget(&mut self) {
        self.loose.iter_mut().for_each(|l| l.fresh = true);
        if let Some(cape) = &mut self.cape {
            cape.forget();
        }
    }

    /// The whole thing as it is now at `place`, its loose parts where they are on it.
    pub fn carried(&self, place: &Mat4) -> [Mat4; PARTS] {
        std::array::from_fn(|i| match i {
            0 => *place,
            _ => mul(place, &set(self.loose[i - 1].at, self.loose[i - 1].turn, 1.0)),
        })
    }

    /// Everything somebody has on, a moment later. `speed` is how fast they go, smoothed.
    pub fn step_all(all: &mut [Option<Worn>; 3], air: &Air, speed: f32) {
        let list = wardrobe();
        let far = long(minus(air.root.0, air.eye)) > SEEN;
        let has_back = all[2].as_ref().is_some_and(|b| b.cape.is_none());
        let mut hat: Option<(Mat4, &'static Item)> = None;
        for (slot, place) in [Place::Hat, Place::Face, Place::Back].into_iter().enumerate() {
            let Some(worn) = &mut all[slot] else { continue };
            let origin = *list.origins.of(place);
            let socket = on(air, *list.bones.of(place), origin);
            let mut whole = socket;
            if place == Place::Hat {
                if has_back {
                    whole = mul(&socket, &tipped(worn.item, air));
                }
                hat = Some((whole, worn.item));
            }
            if far {
                worn.forget();
            } else {
                let turn = both(air.root.1, air.bones.turn[*list.bones.of(place)]);
                worn.step(air, (&socket, turn), origin, speed, hat);
            }
            worn.places = worn.carried(&whole);
        }
    }

    fn step(&mut self, air: &Air, on: (&Mat4, Quat), origin: V3, speed: f32, hat: Option<(Mat4, &Item)>) {
        if let (Some(cape), Some(cuts)) = (&mut self.cape, &self.item.cape) {
            let cut = &cuts[usize::from(cape.rough())];
            cape.step(cut, air.body, (on.0, origin), &legs(air), (air.going, air.calm), air.dt);
        }
        let dt = air.dt * if air.calm { 0.5 } else { 1.0 };
        for (i, how) in self.item.moves.iter().enumerate() {
            let pivot = self.item.pivots[usize::from(air.body)][i];
            let part = &mut self.loose[i];
            part.at = pivot;
            match *how {
                Move::Spin { axis, rate, faster, clear } => {
                    part.angle = (part.angle + (rate + faster * speed.min(14.0)) * dt) % TAU;
                    part.turn = about(unit(axis), part.angle);
                    if let Some((place, hat)) = hat.filter(|_| clear > 0.0) {
                        part.at[2] += gives_way(pivot, clear, on, &place, &hat.behind[usize::from(air.body)]);
                    }
                }
                Move::Bob { amp, freq, spin } => {
                    part.time += dt;
                    part.at[1] += amp * (part.time * TAU * freq).sin();
                    part.angle = (part.angle + spin * dt) % TAU;
                    part.turn = about([0.0, 1.0, 0.0], part.angle);
                }
                Move::Swing { dir, len, stiff, damp, grav } => {
                    swing(part, pivot, on, (unit(dir), len), [stiff, damp, grav], air.going, air.dt);
                }
            }
        }
    }
}

/// A spring on its end: pulled back to where it points at rest, and down.
fn swing(part: &mut Loose, pivot: V3, on: (&Mat4, Quat), (dir, len): (V3, f32), spring: [f32; 3], going: V3, dt: f32) {
    let [stiff, damp, grav] = spring;
    let m = on.0;
    let hung: V3 = std::array::from_fn(|r| m[0][r] * pivot[0] + m[1][r] * pivot[1] + m[2][r] * pivot[2] + m[3][r]);
    let rest = turned(on.1, dir);
    let jumped = minus(hung, part.hung);
    if part.fresh || dot(jumped, jumped) > 4.0 {
        (part.fresh, part.tip, part.vel, part.hung) = (false, plus(hung, rest, len), [0.0; 3], hung);
    }
    if dt > 0.0 {
        let steps = (dt / STEP - 1e-6).ceil().max(1.0);
        let h = dt / steps;
        let way = minus(hung, part.hung);
        for s in 1..=steps as u32 {
            let from = plus(part.hung, way, s as f32 / steps);
            let goal = plus(from, rest, len);
            for i in 0..3 {
                let v = part.vel[i];
                let fall = if i == 1 { 9.8 * grav } else { 0.0 };
                let pull = stiff * (goal[i] - part.tip[i]) - damp * (v - way[i] / dt) - 0.8 * (v + going[i]) - fall;
                part.vel[i] += pull * h;
                part.tip[i] += part.vel[i] * h;
            }
            let out = minus(part.tip, from);
            let out = out.map(|v| v / long(out).max(1e-6));
            part.tip = plus(from, out, len);
            part.vel = plus(part.vel, out, -dot(part.vel, out));
        }
        part.hung = hung;
    }
    let now = unit(minus(part.tip, hung));
    part.turn = both(both(undone(on.1), from_to(rest, now)), on.1);
}

/// Looking far up, the back of a hat meets what is worn on the back, and that pushes it up. It turns
/// about its front edge, so that never comes down over the eyes.
fn tipped(hat: &Item, air: &Air) -> Mat4 {
    let none = set([0.0; 3], STILL, 1.0);
    let Some(h) = hat.hat.as_ref().filter(|h| h.nape != 0.0) else { return none };
    let up = turned(air.bones.turn[bone::HEAD], [0.0, 1.0, 0.0]);
    let chest = air.bones.turn[bone::CHEST];
    let lean = dot(up, turned(chest, [0.0, 0.0, 1.0])).atan2(dot(up, turned(chest, [0.0, 1.0, 0.0])));
    let angle = -h.nape * PI / 180.0 * ((lean - 0.15) / 0.38).clamp(0.0, 1.0);
    let [y, z] = h.edge[usize::from(air.body)];
    let (sin, cos) = angle.sin_cos();
    set([0.0, y - y * cos + z * sin, z - y * sin - z * cos], about([1.0, 0.0, 0.0], angle), 1.0)
}

/// How far what hovers at `at` goes back for the hat to pass.
fn gives_way(at: V3, wide: f32, on: (&Mat4, Quat), hat: &Mat4, behind: &[V3]) -> f32 {
    let back = undone(on.1);
    let from = [on.0[3][0], on.0[3][1], on.0[3][2]];
    let seen = |v: [f32; 4]| turned(back, [v[0], v[1], v[2]]);
    let (x, y, z) = (seen(hat[0]), seen(hat[1]), seen(hat[2]));
    let off = turned(back, minus([hat[3][0], hat[3][1], hat[3][2]], from));
    behind.iter().fold(0.0, |most, p| {
        let c = plus(plus(plus(off, x, p[0]), y, p[1]), z, p[2]);
        let out = ((c[0] - at[0]).hypot(c[1] - at[1]) - wide).max(0.0);
        most.max(c[2] + 0.015 - at[2] - out * 4.0)
    })
}

/// What a cape stays out of: the head, which leans back when its owner looks up; waist and seat,
/// which move against the chest; and the legs.
fn legs(air: &Air) -> [Ball; 11] {
    let b = air.bones;
    let world = |p: V3| plus(air.root.0, turned(air.root.1, p), 1.0);
    let of = |i: usize, off: V3| world(plus(b.at[i], turned(b.turn[i], off), 1.0));
    let rest = &people().rest;
    let [waist, seat] = wardrobe().lower[usize::from(air.body)];
    let low = |i: usize, y: f32, z: f32| (of(i, [-rest[i][0], y - rest[i][1], z + 0.016 - 0.26 - rest[i][2]]), 0.26);
    let leg = |s: usize| {
        let [hip, knee, ankle] = [bone::THIGH[s], bone::SHIN[s], bone::FOOT[s]].map(|i| world(b.at[i]));
        let middle = |a: V3, b: V3| crate::math::mixed(a, b, 0.5);
        [
            (middle(hip, knee), 0.136),
            (knee, 0.105),
            (middle(knee, ankle), 0.075),
            (plus(ankle, [0.0, 0.05, 0.0], 1.0), 0.07),
        ]
    };
    let ([a, b, c, d], [e, f, g, h]) = (leg(0), leg(1));
    let head = (of(bone::HEAD, [0.0, 0.11, 0.03]), 0.165);
    [head, low(bone::SPINE, 1.06, waist), low(bone::HIPS, 0.96, seat), a, b, c, d, e, f, g, h]
}

/// How fast somebody goes, smoothed, for what turns faster then.
pub fn pace(speed: &mut f32, before: V3, now: V3, dt: f32) {
    let far = long(minus(now, before));
    if dt > 0.0 {
        let fast = if far > 2.0 { 0.0 } else { far / dt };
        *speed += (fast - *speed) * eased(6.0, dt);
    }
}
