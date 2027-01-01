//! `src/game/training/shots.ts`: where a shot went, seen from the shooter: on a flat picture standing at
//! the robot, square to the line between the two, in metres. And how straight a turn to a robot was.

use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};

use ig_sim::Vec3;
use ig_sim::constants::EYE_HEIGHT;
use ig_sim::maths::{atan2, cos, hypot, max, min, or_one, tan};

const DEG: f64 = 180.0 / PI;
/// What people aim at, above the feet.
const MIDDLE: f64 = 1.05;

/// Yaw 0 looks north, up is more.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    pub yaw: f64,
    pub pitch: f64,
}

pub fn wrap(mut a: f64) -> f64 {
    while a > PI {
        a -= TAU;
    }
    while a < -PI {
        a += TAU;
    }
    a
}

/// The view from these feet straight at the middle of somebody on those.
pub fn aim_at(feet: Vec3, robot: Vec3) -> Aim {
    let (dx, dz) = (robot[0] - feet[0], robot[2] - feet[2]);
    let flat = hypot(dx, dz);
    let up = robot[1] + MIDDLE - feet[1] - EYE_HEIGHT;
    Aim { yaw: atan2(-dx, -dz), pitch: atan2(up, if flat == 0.0 { 1e-6 } else { flat }) }
}

/// Right of the robot's middle, and above its feet.
pub fn landed(from: Vec3, aim: Aim, robot: Vec3) -> [f64; 2] {
    let flat = hypot(robot[0] - from[0], robot[2] - from[2]);
    let off = max(-1.45, min(1.45, wrap(aim.yaw - aim_at(from, robot).yaw)));
    let up = (tan(max(-1.5, min(1.5, aim.pitch))) * flat) / cos(off);
    [-tan(off) * flat, from[1] + EYE_HEIGHT + up - robot[1]]
}

/// Degrees between two views.
pub fn between(a: Aim, b: Aim) -> f64 {
    let c = cos((a.pitch + b.pitch) / 2.0);
    hypot(wrap(a.yaw - b.yaw) * c, a.pitch - b.pitch) * DEG
}

/// Which way the robot runs across the view: 1 right, -1 left, 0 neither.
pub fn runs(from: Vec3, robot: Vec3, vel: Vec3) -> f64 {
    let (dx, dz) = (robot[0] - from[0], robot[2] - from[2]);
    let right = (vel[0] * -dz + vel[2] * dx) / or_one(hypot(dx, dz));
    if right > 2.0 {
        1.0
    } else if right < -2.0 {
        -1.0
    } else {
        0.0
    }
}

/// One turn to a robot: how far it was in degrees, and how much of it the shot had done, 1 being all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flick {
    pub size: f64,
    pub got: f64,
    pub hit: bool,
}

pub fn flick(start: Aim, end: Aim, goal: Aim, hit: bool) -> Option<Flick> {
    let size = between(start, goal);
    // Too small to tell, or a turn and not a flick.
    if !(10.0..=120.0).contains(&size) {
        return None;
    }
    let c = cos((start.pitch + goal.pitch) / 2.0);
    let (gx, gy) = (wrap(goal.yaw - start.yaw) * c, goal.pitch - start.pitch);
    let (ex, ey) = (wrap(end.yaw - start.yaw) * c, end.pitch - start.pitch);
    let got = (gx * ex + gy * ey) / (gx * gx + gy * gy);
    // Else it was shot at something else.
    (0.5..=1.6).contains(&got).then_some(Flick { size, got, hit })
}

/// Degrees a second: the hand is on its way.
const QUICK: f64 = 45.0;
/// Seconds a finger may be late; nobody corrects that fast.
const CLICK: f64 = 0.12;

/// Was the shot fired straight off the flick, or put right first? Only the first kind says something
/// about the sensitivity: everybody stops a little short and corrects when there is time.
#[derive(Clone, Debug)]
pub struct FlickWatch {
    pub start: Aim,
    past: VecDeque<(f64, Aim)>,
    peak: f64,
    dir: Option<[f64; 2]>,
    ended: Option<f64>,
    again: bool,
}

impl FlickWatch {
    pub fn new(start: Aim) -> FlickWatch {
        FlickWatch { start, past: VecDeque::with_capacity(5), peak: 0.0, dir: None, ended: None, again: false }
    }

    pub fn step(&mut self, t: f64, aim: Aim) {
        self.past.push_back((t, aim));
        if self.past.len() > 4 {
            self.past.pop_front();
        }
        let (then, old) = self.past[0];
        if t - then < 0.02 {
            return;
        }
        let vx = (wrap(aim.yaw - old.yaw) * cos(aim.pitch) * DEG) / (t - then);
        let vy = ((aim.pitch - old.pitch) * DEG) / (t - then);
        let v = hypot(vx, vy);
        if let Some(ended) = self.ended {
            self.again |= v > 15.0 && t - ended > 0.03;
            return;
        }
        if v > self.peak {
            self.peak = v;
            if v > QUICK {
                self.dir = Some([vx / v, vy / v]);
            }
        }
        if let Some([x, y]) = self.dir
            && (v < max(QUICK * 0.5, self.peak * 0.2) || vx * x + vy * y < 0.0)
        {
            self.ended = Some(t);
        }
    }

    pub fn straight(&self, t: f64) -> bool {
        self.dir.is_some() && !self.again && self.ended.is_none_or(|e| t - e <= CLICK)
    }
}
