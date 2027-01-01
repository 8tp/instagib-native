//! One robot in motion (`character-anim.ts`). It is told where somebody is, and finds out by itself
//! how fast they go, whether they jumped or landed, and what their legs and arms do meanwhile.

use std::f32::consts::PI;

use super::clip::Clip;
use super::gait::{Gait, Motion, wrapped};
use super::posture::{HandTurn, Spec, solve};
use super::rig::{Bones, Rig, bone};
use super::{Hold, people};
use crate::math::{V3, both, eased, plus, smooth, turned, undone, yxz};

const LONGEST: f32 = 0.1;
/// Faster is not running but being put somewhere else.
const TELEPORT: f32 = 60.0;
const SNAP: f32 = 40.0;
const TAKEOFF: f32 = 2.0;
const STILL: f32 = 0.35;
const AIM_LIMIT: f32 = 70.0 * PI / 180.0;
/// How fast a taunt comes and goes.
const TAUNT: f32 = 7.0;
/// What a taunt with the gun calls the gun's place: a point just behind the trigger.
const TRIGGER: V3 = [0.0, 0.007, -0.066];

/// Where somebody is now.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub feet: V3,
    pub yaw: f32,
    pub pitch: f32,
    /// How the floor below them moves: x and z.
    pub floor: [f32; 2],
}

#[derive(Clone, Copy, Debug, Default)]
struct Taunt {
    clip: Option<u8>,
    t: f32,
    weight: f32,
    goal: f32,
    next: Option<u8>,
    /// Sitting, one goes over into the next: the one before, its time, and how far it is.
    seated: Option<(u8, f32, f32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Animator {
    gait: Gait,
    pub(crate) rig: Rig,
    time: f32,
    before: Option<V3>,
    vel: V3,
    speed: f32,
    airborne: bool,
    air_timer: f32,
    ground_timer: f32,
    lowest: f32,
    since_fall: f32,
    yaw: Option<f32>,
    aim: f32,
    taunt: Taunt,
    front: Option<f32>,
    /// Seconds into how somebody stands on the winner's card; `None` is on the aim.
    pub hero: Option<f32>,
}

impl Animator {
    /// `time`: where its breathing begins, so that not all breathe at once.
    pub fn new(time: f32) -> Animator {
        let mut rig = Rig::new();
        solve(people(), &mut rig, &people().stand, None);
        Animator {
            gait: Gait::new(),
            rig,
            time,
            before: None,
            vel: [0.0; 3],
            speed: 0.0,
            airborne: false,
            air_timer: 0.0,
            ground_timer: 0.0,
            lowest: 0.0,
            since_fall: f32::INFINITY,
            yaw: None,
            aim: 0.0,
            taunt: Taunt::default(),
            front: None,
            hero: None,
        }
    }

    pub fn bones(&self) -> &Bones {
        &self.rig.now
    }

    /// Metres a second, as it was seen to move.
    pub fn vel(&self) -> V3 {
        self.vel
    }

    /// The taunt that plays, its time, and how much of it is there.
    pub fn taunting(&self) -> Option<(&'static Clip, f32, f32)> {
        Some((people().clip(self.taunt.clip?)?, self.taunt.t, self.taunt.weight))
    }

    /// How far the front hand has come to the gun, in a taunt with one.
    pub fn front(&self) -> Option<f32> {
        self.front
    }

    /// No gun is seen while a taunt without one plays.
    pub fn shows_gun(&self, armed: bool) -> bool {
        self.taunting().map_or(armed, |(clip, _, weight)| clip.gun && (armed || weight > 0.5))
    }

    /// Plays a taunt from `at` seconds into it; `None` ends the one that plays.
    pub fn play(&mut self, which: Option<u8>, at: f32) {
        let now = &mut self.taunt;
        let Some(which) = which else {
            (now.goal, now.next, now.seated) = (0.0, None, None);
            return;
        };
        let seat = |c: u8| people().clip(c).is_some_and(|c| c.seat);
        match now.clip {
            Some(old) if seat(old) && seat(which) && now.goal == 1.0 => {
                now.seated = (now.weight > 0.9).then_some((old, now.t, 0.0));
            }
            // First back to how somebody stands, then the next one.
            Some(old) if now.weight > 0.05 && old != which => {
                (now.goal, now.next, now.seated) = (0.0, Some(which), None);
                return;
            }
            _ => now.seated = None,
        }
        self.begin(which);
        self.taunt.t = at;
    }

    fn begin(&mut self, which: u8) {
        let now = &mut self.taunt;
        (now.clip, now.t, now.goal, now.next) = (Some(which), 0.0, 1.0, None);
    }

    /// The whole taunt at once, `at` seconds into it, as pictures of it show.
    pub fn pose(&mut self, which: u8, at: f32) {
        self.taunt = Taunt { clip: Some(which), t: at, weight: 1.0, goal: 1.0, ..Taunt::default() };
    }

    /// Somebody who is alive, a step later.
    pub fn step(&mut self, now: &Now, hold: &Hold, body: u8, dt: f32) {
        let dt = if dt > 0.0 { dt.min(LONGEST) } else { 0.0 };
        self.time += dt;
        self.track(now, dt);
        let turning = match self.yaw {
            Some(yaw) if dt > 0.0 => wrapped(now.yaw - yaw) / dt,
            _ => 0.0,
        };
        self.yaw = Some(now.yaw);
        let (sin, cos) = now.yaw.sin_cos();
        let (x, z) = (self.vel[0] - now.floor[0], self.vel[2] - now.floor[1]);
        let pitch = now.pitch.clamp(-AIM_LIMIT, AIM_LIMIT);
        self.aim += (pitch - self.aim) * eased(14.0, dt);
        let motion = Motion {
            dt,
            vel: [x * cos - z * sin, x * sin + z * cos],
            speed: self.speed,
            rising: self.vel[1],
            grounded: !self.airborne,
            turning: turning.clamp(-30.0, 30.0),
            time: self.time,
        };
        let mut spec = people().stand;
        self.gait.step(&motion, &mut spec);
        let legs = spec;
        self.hold(&mut spec, hold, body);
        self.finish(&spec, &legs, hold, true, dt);
    }

    /// Somebody who only stands there, on a page. Without a gun the arms hang.
    pub fn stand(&mut self, hold: &Hold, body: u8, armed: bool, dt: f32) {
        let dt = dt.clamp(0.0, LONGEST);
        self.time += dt;
        let mut spec = people().stand;
        self.gait.step(&Motion { dt, grounded: true, time: self.time, ..Motion::default() }, &mut spec);
        let legs = spec;
        if let Some(t) = self.hero.filter(|_| armed) {
            self.aim = 0.0;
            spec = people().taunting;
            people().hero.clip.write(t, &mut spec);
            carry(&mut spec, hold, 1.0);
            both_hands(&mut spec);
        } else if armed {
            self.aim = 0.0;
            self.hold(&mut spec, hold, body);
        } else {
            let relaxed = &people().relaxed;
            (spec.hand, spec.elbow) = (relaxed.hand, relaxed.elbow);
            for hand in bone::HAND {
                spec.turns[hand] = relaxed.turns[hand];
            }
        }
        self.finish(&spec, &legs, hold, armed, dt);
    }

    /// The gun on the aim line, both hands on it, the chest turned in behind it.
    fn hold(&self, spec: &mut Spec, hold: &Hold, body: u8) {
        let stance = &people().stance;
        let body = usize::from(body).min(super::BODIES - 1);
        let (tip, pitch) = (&stance.tip[body], self.aim);
        let down = (-pitch / AIM_LIMIT).clamp(0.0, 1.0);
        let twist = stance.twist + stance.down.twist * down;
        spec.add(bone::SPINE, [pitch * 0.2, 0.0, 0.0]);
        spec.add(bone::CHEST, [pitch * 0.3, -twist, 0.0]);
        spec.add(bone::NECK, [pitch * 0.15, twist * 0.4, 0.0]);
        spec.add(bone::HEAD, [pitch * 0.35, twist * 0.6, 0.0]);
        spec.add(bone::CLAVICLE[0], [0.0, -stance.down.forward * down, stance.down.drop * down]);
        (spec.aimed, spec.aim) = (true, pitch);
        let out = tip.up * (pitch / AIM_LIMIT).clamp(0.0, 1.0) + tip.down * down;
        let aside = tip.aside * (down * 2.0).min(1.0);
        spec.anchor = stance.pocket[body];
        for s in 0..2 {
            let at = plus(hold.at, hold.wrist[s], 1.0);
            spec.hand[s] = [at[0] + aside, at[1] - 0.05 * self.gait.land, at[2] - out];
            spec.hand_turn[s] = HandTurn::Held(hold.hand[s]);
        }
        spec.elbow = [[0.1, -1.0, 0.3], [0.4, -1.0, 0.15]];
    }

    /// Puts the taunt on top and finds the bones.
    fn finish(&mut self, spec: &Spec, legs: &Spec, hold: &Hold, armed: bool, dt: f32) {
        let list = people();
        let now = &mut self.taunt;
        if now.clip.is_some() {
            now.weight += (now.goal - now.weight) * eased(TAUNT, dt);
            if now.goal == 0.0 && now.weight < 0.02 {
                match now.next {
                    Some(next) => self.begin(next),
                    None => *now = Taunt::default(),
                }
            }
        }
        self.front = None;
        let now = &mut self.taunt;
        let Some(clip) = now.clip.and_then(|c| list.clip(c)).filter(|_| now.weight > 0.001) else {
            solve(list, &mut self.rig, spec, None);
            return;
        };
        now.t += dt;
        let written = |clip: &Clip, t: f32| {
            let mut to = if clip.legs { *legs } else { list.taunting };
            clip.write(t, &mut to);
            to
        };
        let mut to = written(clip, now.t);
        if clip.gun {
            // On the way to and from the aim the front hand is still on the gun.
            let live = if armed { 1.0 - smooth(0.03, 0.28, now.weight) } else { 0.0 };
            let front = live.max(clip.front_hand(now.t));
            self.front = Some(front);
            carry(&mut to, hold, front);
        }
        if let Some((old, t, share)) = &mut now.seated {
            *share += (1.0 - *share) * eased(TAUNT, dt);
            *t += dt;
            if let Some(old) = list.clip(*old).filter(|_| *share < 0.98) {
                let (from, share) = (written(old, *t), *share);
                solve(list, &mut self.rig, &from, Some((&to, share)));
                return;
            }
            now.seated = None;
        }
        solve(list, &mut self.rig, spec, Some((&to, now.weight)));
    }

    fn stop(&mut self, at: V3) {
        self.before = Some(at);
        (self.vel, self.speed) = ([0.0; 3], 0.0);
        (self.airborne, self.air_timer, self.ground_timer, self.lowest) = (false, 0.0, 0.0, 0.0);
        self.since_fall = f32::INFINITY;
    }

    fn track(&mut self, now: &Now, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let Some(before) = self.before.replace(now.feet) else { return };
        let vel: V3 = std::array::from_fn(|i| (now.feet[i] - before[i]) / dt);
        let level = vel[0].hypot(vel[2]);
        if level > TELEPORT || vel[1].abs() > TELEPORT {
            self.stop(now.feet);
            return;
        }
        let old = self.vel;
        let rising = if vel[1].abs() > SNAP { old[1] } else { vel[1] };
        self.vel = [vel[0], rising, vel[2]];
        let walked = (vel[0] - now.floor[0]).hypot(vel[2] - now.floor[1]);
        self.speed += (walked - self.speed) * eased(10.0, dt);
        self.since_fall = if rising < -TAKEOFF { 0.0 } else { self.since_fall + dt };
        let still = rising.abs() < STILL;
        if !self.airborne {
            self.air_timer = if still { 0.0 } else { self.air_timer + dt };
            let jumped = rising > TAKEOFF;
            if !still && self.air_timer >= if jumped { 0.05 } else { 0.22 } {
                (self.airborne, self.ground_timer, self.lowest) = (true, 0.0, rising.min(0.0));
                self.gait.takeoff(jumped);
            }
            return;
        }
        self.lowest = self.lowest.min(rising);
        self.ground_timer = if still { self.ground_timer + dt } else { 0.0 };
        if still && self.since_fall <= 0.05 || self.ground_timer >= 0.08 {
            (self.airborne, self.air_timer) = (false, 0.0);
            self.gait.landing(-self.lowest);
            self.lowest = 0.0;
        } else if rising > TAKEOFF && rising - old[1] > TAKEOFF {
            // Up again in mid air; pushed aside as well, it was a wall.
            let (x, z) = (vel[0] - old[0], vel[2] - old[2]);
            let (sin, cos) = self.yaw.unwrap_or(0.0).sin_cos();
            self.gait.relaunch([x * cos - z * sin, x * sin + z * cos], x.hypot(z) > 2.5);
            self.lowest = 0.0;
        }
    }
}

/// A taunt says where the gun is; both hands follow it. `front`: how far the front hand has come:
/// over to below the gun first, then up against it.
fn carry(spec: &mut Spec, hold: &Hold, front: f32) {
    let HandTurn::Angles(angles) = spec.hand_turn[1] else { return };
    let gun = yxz(angles);
    spec.hand[1] = plus(spec.hand[1], turned(gun, plus(TRIGGER, hold.wrist[1], 1.0)), 1.0);
    spec.hand_turn[1] = HandTurn::Held(both(gun, hold.hand[1]));
    spec.ride = smooth(0.0, 0.65, front);
    let back = undone(hold.hand[1]);
    let mut way = crate::math::minus(hold.wrist[0], hold.wrist[1]);
    way[1] -= 0.13 * (1.0 - smooth(0.5, 0.9, front));
    spec.ride_at = turned(back, way);
    spec.ride_turn = both(back, hold.hand[0]);
}

/// Nothing moves the left hand to the gun: it is there, where the right one has it.
fn both_hands(spec: &mut Spec) {
    let HandTurn::Held(gun) = spec.hand_turn[1] else { return };
    spec.hand[0] = plus(spec.hand[1], turned(gun, spec.ride_at), 1.0);
    spec.hand_turn[0] = HandTurn::Held(both(gun, spec.ride_turn));
    spec.ride = 0.0;
}
