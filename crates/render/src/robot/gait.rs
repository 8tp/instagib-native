//! Legs that follow from how somebody moves (`locomotion.ts`): a step goes on with the way that is
//! covered, so feet never slide. On top lie breathing, jumps, landings, dashes and the kick off a wall.

use std::f32::consts::{PI, TAU};

use super::posture::Spec;
use super::rig::bone;
use crate::math::{eased, lerp, smooth};

const DEG: f32 = PI / 180.0;
const ANKLE: f32 = 0.095;
const HIP: f32 = 0.915;
/// The whole body leans no further: a head further out would be where no shot hits it.
const MOST_LEAN: f32 = 6.0 * DEG;
/// Slower than this is standing.
const STANDING: f32 = 0.8;
/// The chest turns this far on standing legs before they step around.
const MOST_TWIST: f32 = 60.0 * DEG;
const WIDTH: f32 = 0.105;
const LANDING: f32 = 0.38;
const KICK: f32 = 0.4;

/// How somebody moves, as they see it: x to their right, z behind them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub dt: f32,
    pub vel: [f32; 2],
    /// Smoothed.
    pub speed: f32,
    pub rising: f32,
    pub grounded: bool,
    pub turning: f32,
    pub time: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Gait {
    phase: f32,
    /// The hips from the aim.
    leg_yaw: f32,
    moving: f32,
    air: f32,
    air_time: f32,
    /// How deep the knees are bent by a landing now.
    pub land: f32,
    dash: f32,
    kick: f32,
    stride: [f32; 2],
    landed: Option<f32>,
    impact: f32,
    kicked: Option<f32>,
    kick_way: [f32; 2],
    stepping: f32,
    jumped: bool,
    rising: f32,
    speed: f32,
}

pub fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

fn approach(value: &mut f32, goal: f32, rate: f32, dt: f32) {
    *value += (goal - *value) * eased(rate, dt);
}

/// How long a foot stays, how far it goes meanwhile, and how much of a run it is.
struct Step {
    long: f32,
    stays: f32,
    run: f32,
}

impl Gait {
    pub fn new() -> Gait {
        Gait {
            phase: 0.0,
            leg_yaw: 0.0,
            moving: 0.0,
            air: 0.0,
            air_time: 0.0,
            land: 0.0,
            dash: 0.0,
            kick: 0.0,
            stride: [0.0, -1.0],
            landed: None,
            impact: 0.0,
            kicked: None,
            kick_way: [0.0; 2],
            stepping: 0.0,
            jumped: false,
            rising: 0.0,
            speed: 0.0,
        }
    }

    pub fn takeoff(&mut self, jumped: bool) {
        self.air_time = 0.0;
        self.jumped = jumped;
        self.landed = None;
    }

    pub fn landing(&mut self, speed: f32) {
        self.impact = ((speed - 2.5) / 10.0).clamp(0.18, 1.0);
        self.landed = Some(0.0);
    }

    /// Up again in mid air. With a wall it was one that was kicked, opposite to the push.
    pub fn relaunch(&mut self, push: [f32; 2], wall: bool) {
        self.air_time = 0.05;
        self.jumped = true;
        if wall {
            let long = push[0].hypot(push[1]).max(1e-6);
            self.kick_way = push.map(|v| -v / long);
            self.kicked = Some(0.0);
        }
    }

    pub fn step(&mut self, m: &Motion, to: &mut Spec) {
        let (dt, s) = (m.dt, m.speed);
        approach(&mut self.speed, s, 8.0, dt);
        approach(&mut self.rising, m.rising, 14.0, dt);
        let moving = m.grounded && s > STANDING;
        approach(&mut self.moving, f32::from(u8::from(moving)), if moving { 9.0 } else { 6.0 }, dt);
        approach(&mut self.air, f32::from(u8::from(!m.grounded)), if m.grounded { 22.0 } else { 10.0 }, dt);
        if !m.grounded {
            self.air_time += dt;
        }

        // The hips turn towards the way, or away from it when somebody walks backwards.
        let mut goal = self.leg_yaw;
        if s > 1.2 && m.grounded {
            let way = m.vel[0].atan2(-m.vel[1]);
            let from_back = if way.abs() > 100.0 * DEG { wrapped(way - PI.copysign(way)) } else { way };
            goal = -(from_back * 0.5).clamp(-45.0 * DEG, 45.0 * DEG);
            approach(&mut self.stepping, 0.0, 8.0, dt);
        } else if !m.grounded {
            goal = self.leg_yaw * 0.9;
        } else {
            if self.leg_yaw.abs() > MOST_TWIST || self.stepping > 0.5 {
                goal = 0.0;
            }
            let turning = wrapped(goal - self.leg_yaw).abs() > 4.0 * DEG || m.turning.abs() > 3.0;
            let steps = turning && self.leg_yaw.abs() > 12.0 * DEG;
            approach(&mut self.stepping, f32::from(u8::from(steps)), 10.0, dt);
        }
        // Feet on the ground stay when the aim turns.
        if m.grounded && self.moving < 0.5 && self.stepping < 0.5 {
            self.leg_yaw -= m.turning * dt;
        }
        approach(&mut self.leg_yaw, goal, if self.stepping > 0.5 { 9.0 } else { 7.0 }, dt);
        self.leg_yaw = self.leg_yaw.clamp(-95.0 * DEG, 95.0 * DEG);

        let (sin, cos) = (-self.leg_yaw).sin_cos();
        let way = [m.vel[0] * cos + m.vel[1] * sin, -m.vel[0] * sin + m.vel[1] * cos];
        let long = way[0].hypot(way[1]);
        if s > 0.4 && long > 0.05 {
            approach(&mut self.stride[0], way[0] / long, 14.0, dt);
            approach(&mut self.stride[1], way[1] / long, 14.0, dt);
            let n = self.stride[0].hypot(self.stride[1]);
            self.stride = if n > 0.0 { self.stride.map(|v| v / n) } else { [0.0, -1.0] };
        }

        let pace = self.speed.max(self.stepping * 1.6);
        let run = smooth(2.0, 8.5, pace);
        let often = (0.95 + 0.17 * pace).min(3.4);
        let stays = lerp(0.58, 0.26, run);
        let long = if self.stepping > 0.5 && self.speed < 1.0 { 0.12 } else { pace * stays / often };
        if m.grounded && (self.moving > 0.02 || self.stepping > 0.02) {
            self.phase = (self.phase + often * dt).fract();
        }

        let passed = |since: &mut Option<f32>, lasts: f32| {
            let t = since.as_mut()?;
            *t += dt;
            let u = *t / lasts;
            if u >= 1.0 {
                *since = None;
            }
            since.map(|_| u)
        };
        let there_and_back = |u: f32, top: f32| if u < top { smooth(0.0, top, u) } else { 1.0 - smooth(top, 1.0, u) };
        self.land = passed(&mut self.landed, LANDING).map_or(0.0, |u| self.impact * there_and_back(u, 0.12));
        let dashing = s > 14.0;
        approach(&mut self.dash, f32::from(u8::from(dashing)), if dashing { 24.0 } else { 7.0 }, dt);
        self.kick = passed(&mut self.kicked, KICK).map_or(0.0, |u| there_and_back(u, 0.18));

        let step = Step { long, stays, run };
        self.legs(&step, to);
        self.middle(m, &step, to);
    }

    fn legs(&self, step: &Step, to: &mut Spec) {
        let m = self.moving.max(self.stepping * 0.8);
        let (sin, cos) = self.leg_yaw.sin_cos();
        let turned = |x: f32, z: f32| [x * cos + z * sin, -x * sin + z * cos];
        let around = if self.stepping > 0.5 && self.speed < 1.0 { 0.35 } else { 1.0 };
        let lift = lerp(0.1, 0.34, step.run) * around;
        let forward = -self.stride[1];
        for side in 0..2 {
            let sign = if side == 0 { -1.0 } else { 1.0 };
            let lead = side == 0;
            let p = (self.phase + if lead { 0.0 } else { 0.5 }).fract();
            let (along, up, mut pitch);
            if p < step.stays {
                let k = p / step.stays;
                along = step.long * (0.5 - k);
                up = 0.0;
                pitch = -smooth(0.55, 1.0, k) * 22.0 * DEG * step.run
                    + (1.0 - smooth(0.0, 0.2, k)) * 8.0 * DEG * (1.0 - step.run);
            } else {
                let k = (p - step.stays) / (1.0 - step.stays);
                along = step.long * (-0.5 + k * k * (3.0 - 2.0 * k) * 1.04);
                up = lift * (PI * k.powf(0.72)).sin();
                pitch = -(1.0 - smooth(0.0, 0.45, k)) * 32.0 * DEG * lerp(0.6, 1.0, step.run)
                    + smooth(0.6, 1.0, k) * 14.0 * DEG;
            }
            let width = WIDTH - 0.03 * step.run * self.stride[0].abs();
            pitch *= forward * m;
            // Standing: the left foot ahead.
            let mut x = lerp(sign * 0.13, sign * width + self.stride[0] * along, m);
            let mut z = lerp(if lead { -0.07 } else { 0.075 }, self.stride[1] * along, m);
            let mut y = lerp(ANKLE, ANKLE + up, m);
            let mut out = lerp(if lead { 10.0 } else { -22.0 } * DEG, sign * -4.0 * DEG, m);
            if self.dash > 0.01 {
                let (along, up) = if lead { (0.42, 0.26) } else { (-0.5, 0.06) };
                x = lerp(x, sign * 0.08 + self.stride[0] * along, self.dash);
                z = lerp(z, self.stride[1] * along, self.dash);
                y = lerp(y, ANKLE + up, self.dash);
                pitch = lerp(pitch, if lead { 10.0 } else { -35.0 } * DEG, self.dash);
            }
            [x, z] = turned(x, z);
            if self.air > 0.01 {
                let rising = (self.rising / 6.0).clamp(-1.0, 1.0);
                let tuck = smooth(0.04, 0.22, self.air_time) * (0.35 + rising * 0.8).clamp(0.0, 1.0);
                let reach = (-rising).clamp(0.0, 1.0) * smooth(0.12, 0.35, self.air_time);
                let pushed = if self.jumped { 1.0 - smooth(0.0, 0.14, self.air_time) } else { 0.0 };
                // Tucked, and reaching for the floor.
                let t = if lead { [-0.11, HIP - 0.46, -0.16] } else { [0.11, HIP - 0.6, 0.2] };
                let r = if lead { [-0.12, HIP - 0.74, -0.1] } else { [0.12, HIP - 0.7, 0.04] };
                let ax = lerp(lerp(sign * 0.1, t[0], tuck), r[0], reach);
                let ay = lerp(lerp(lerp(HIP - 0.8, t[1], tuck), r[1], reach), HIP - 0.82, pushed);
                let az = lerp(lerp(lerp(0.05, t[2], tuck), r[2], reach), 0.1, pushed);
                let [ax, az] = turned(ax, az);
                (x, y, z) = (lerp(x, ax, self.air), lerp(y, ay, self.air), lerp(z, az, self.air));
                let toes = lerp(-35.0, -8.0, reach) * DEG * if lead { 0.6 } else { 1.0 };
                pitch = lerp(pitch, toes, self.air);
                out = lerp(out, sign * -4.0 * DEG, self.air);
            }
            if self.kick > 0.01 && lead == (self.kick_way[0] < 0.0) {
                x = lerp(x, sign * 0.06 + self.kick_way[0] * 0.62, self.kick);
                y = lerp(y, HIP - 0.42, self.kick);
                z = lerp(z, self.kick_way[1] * 0.62, self.kick);
                pitch = lerp(pitch, 20.0 * DEG, self.kick);
            }
            to.foot[side] = [x, y, z];
            to.turns[bone::FOOT[side]] = [pitch, self.leg_yaw + out, 0.0];
            to.knee[side] = [sign * 0.1, 0.0, -1.0];
        }
    }

    fn middle(&self, m: &Motion, step: &Step, to: &mut Spec) {
        let t = m.time;
        let (run, moving) = (step.run, self.moving);
        let idle = 1.0 - moving.max(self.stepping * 0.8);
        let bob_phase = (self.phase - step.stays * 0.5).rem_euclid(0.5);
        let bob = -lerp(0.018, 0.045, run) * moving * (0.5 + 0.5 * (bob_phase * 2.0 * TAU).cos());
        // The weight goes slowly from one leg to the other.
        let shift = (t * 0.55).sin() * 0.5 + (t * 0.21 + 1.3).sin() * 0.5;
        let low = bob - lerp(0.03, 0.05, run * moving) - 0.2 * self.land - 0.12 * self.dash + 0.03 * self.air;
        to.hips = [shift * 0.018 * idle, low, 0.03 * self.land];
        let pelvis = (self.phase * TAU).sin() * lerp(5.0, 11.0, run) * DEG * moving;
        let pelvis = if self.stride[1] > 0.0 { -pelvis } else { pelvis };
        to.turns[bone::HIPS] =
            [1.5 * DEG * idle + 4.0 * DEG * self.land, self.leg_yaw + pelvis, -shift * 1.2 * DEG * idle];

        let fast = m.vel[0].hypot(m.vel[1]);
        let fast = if fast > 0.0 { fast } else { 1.0 };
        let (right, ahead) = (m.vel[0] / fast, -m.vel[1] / fast);
        let lean = (self.speed / 10.0).clamp(0.0, 1.2) * moving * (1.0 - self.air);
        let dash = self.dash * (1.0 - self.air) * 14.0 * DEG;
        let dash_ahead = if ahead * lean >= 0.0 { dash } else { -dash * 0.5 };
        let capped = |v: f32| v.clamp(-MOST_LEAN, MOST_LEAN);
        to.turns[bone::ROOT] = [
            capped(-(ahead * lean * 10.0 * DEG + dash_ahead * ahead.abs())),
            0.0,
            capped(-(right * lean * 4.0 * DEG + right * dash * 0.6)),
        ];

        let breath = (t * TAU * 0.27).sin();
        let back = -(self.leg_yaw + pelvis);
        let arch = self.air * if self.rising > 0.0 { -4.0 } else { 5.0 } * DEG * 0.5;
        to.turns[bone::SPINE] = [2.0 * DEG * run * moving + 9.0 * DEG * self.land + arch, back * 0.45, 0.0];
        let chest = -0.8 * DEG * breath * idle + 3.0 * DEG * run * moving + 10.0 * DEG * self.land;
        to.turns[bone::CHEST] = [chest + arch + 6.0 * DEG * self.dash, back * 0.55, 0.0];
        let shrug = breath * 0.9 * DEG * idle;
        to.add(bone::CLAVICLE[0], [0.0, 0.0, -shrug]);
        to.add(bone::CLAVICLE[1], [0.0, 0.0, shrug]);
        to.turns[bone::NECK] = [-4.0 * DEG * self.land, 0.0, 0.0];
        let nod = -3.0 * DEG * self.land + (t * 0.37).sin() * 1.2 * DEG * idle;
        to.turns[bone::HEAD] = [nod, (t * 0.23).sin() * 4.0 * DEG * idle, 0.0];
    }
}
