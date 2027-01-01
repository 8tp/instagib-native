//! `src/game/water/{pool,physics,medium}.ts`: where the pool is, and how a body moves in it. One step
//! for players and bots alike.
//!
//! What it should feel like, the most important first: floaty and not sluggish; hold jump to rise, let
//! go to sink; a jump at the surface leaps clear, keeps the speed and gives the air jump back; coming
//! in fast and flat one planes across the top before one sinks. Nothing here reads the pitch: looking
//! down to aim never makes one dive.

use crate::boxes::Vec3;
use crate::constants::{FRICTION, GRAVITY, GROUND_ACCEL, JUMP_SPEED, PLAYER_HEIGHT, STOP_SPEED, WALK_SPEED};
use crate::maths::{exp, hypot, max, min, or_one};
use crate::tide::TideSpec;

/// A pool on a map. Everything solid inside its rectangle simply stays dry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// x and z from, x and z to.
    pub area: [f64; 4],
    /// x and z of the middle of the deepest part, where the drain and the inlets are.
    pub well: [f64; 2],
    pub tide: TideSpec,
}

impl Water {
    pub fn pool(&self, match_ms: f64) -> Pool {
        Pool { surface: self.tide.at(match_ms).level, area: self.area }
    }
}

/// The water this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    pub surface: f64,
    pub area: [f64; 4],
}

impl Pool {
    /// How far a body standing there is under the surface, 0 or less when it is dry.
    pub fn depth(&self, feet: Vec3) -> f64 {
        let [x0, z0, x1, z1] = self.area;
        if feet[0] < x0 || feet[0] > x1 || feet[2] < z0 || feet[2] > z1 { 0.0 } else { self.surface - feet[1] }
    }
}

/// Swimming flat out; a run is 10.
pub const SPEED: f64 = 8.6;
/// Share of the run lost on foot at full depth.
const WADE_SLOW: f64 = 0.2;
/// How hard one pushes off the water.
const ACCEL: f64 = 6.0;
/// Along the water, a second: fully under, planing on top, and more with no keys held.
const DRAG: f64 = 0.75;
const SKIM_DRAG: f64 = 0.55;
const IDLE_DRAG: f64 = 1.1;
/// Share of the gravity left once the body is mostly under.
const SINK: f64 = 0.22;
/// Up and down, a second, and this much more per m/s, so a high dive stops in about 4 m.
const SINK_DRAG: f64 = 1.7;
const SINK_DRAG_V: f64 = 0.16;
/// Holding jump: how fast one climbs, and how deep the feet are where it ends.
const RISE: f64 = 5.6;
pub const FLOAT: f64 = 1.15;
/// Tapping jump deep down.
const STROKE: f64 = 4.6;
/// Jumping off the surface, from no deeper than this, and not again for so many seconds.
const LEAP: f64 = 9.4;
pub const LEAP_DEPTH: f64 = 1.75;
pub const LEAP_COOLDOWN: f64 = 0.4;
/// m/s where planing begins, and where it fully carries.
const SKIM_FROM: f64 = 9.0;
const SKIM_FULL: f64 = 16.0;
/// Shallower than this, a jump is the ordinary one.
pub const HANDLED: f64 = 0.25;

pub struct Swim {
    pub vel: Vec3,
    /// How far the feet are below the surface.
    pub depth: f64,
    pub on_ground: bool,
    /// Which way the keys push, of length 1, or nothing.
    pub wish: [f64; 2],
    /// A bot's own top speed against a player's.
    pub scale: f64,
    pub jump_held: bool,
    pub jump: bool,
    /// Seconds until the next leap off the surface.
    pub leap_wait: f64,
    /// Just boosted: the launch is let out of the water.
    pub launched: bool,
    pub dt: f64,
}

pub struct Swum {
    pub vel: Vec3,
    /// Jumped off the surface.
    pub leapt: bool,
    /// Pushed up from below.
    pub stroked: bool,
    /// The water used this press: no wall or air jump on top.
    pub jump_handled: bool,
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let u = clamp01((v - a) / (b - a));
    u * u * (3.0 - 2.0 * u)
}

/// 0 dry to 1 all of it.
pub fn submerged(depth: f64) -> f64 {
    clamp01(depth / PLAYER_HEIGHT)
}

pub fn swim(i: &Swim) -> Swum {
    let (dt, depth) = (i.dt, i.depth);
    let s = submerged(depth);
    let [mut x, mut y, mut z] = i.vel;
    let [wx, wz] = i.wish;
    let wish = hypot(wx, wz) > 1e-3;
    let mut speed = hypot(x, z);

    // Along the water.
    let jumping = i.jump && i.on_ground;
    let (cap, rate);
    if i.on_ground {
        if !jumping && speed > 0.0 {
            let next = max(0.0, speed - max(speed, STOP_SPEED) * FRICTION * dt);
            x *= next / speed;
            z *= next / speed;
        }
        cap = WALK_SPEED * (1.0 - WADE_SLOW * s) * i.scale;
        rate = GROUND_ACCEL;
    } else {
        cap = SPEED * i.scale;
        rate = ACCEL * min(1.0, s * 2.5);
        let planing = 1.0 - smooth(0.35, 0.7, s);
        let mut k = (DRAG + (SKIM_DRAG - DRAG) * planing) * min(1.0, s * 6.0);
        if !wish {
            k += IDLE_DRAG * s;
        }
        let f = exp(-k * dt);
        x *= f;
        z *= f;
        // Steering keeps the speed, as in the air but stronger.
        speed = hypot(x, z);
        if wish && speed > 1.0 {
            let dot = (x * wx + z * wz) / speed;
            if dot > 0.0 {
                let turn = 9.0 * dot * dot * dt;
                let (nx, nz) = (x / speed + wx * turn, z / speed + wz * turn);
                let l = or_one(hypot(nx, nz));
                x = (nx / l) * speed;
                z = (nz / l) * speed;
            }
        }
    }
    if wish {
        let add = min(cap - (x * wx + z * wz), rate * cap * dt);
        if add > 0.0 {
            x += wx * add;
            z += wz * add;
        }
    }

    // Up and down. In the middle of a leap nothing holds one back until one is out.
    let leaving = i.leap_wait > 0.0 && y > 0.0;
    speed = hypot(x, z);
    let plane =
        clamp01((speed - SKIM_FROM) / (SKIM_FULL - SKIM_FROM)) * smooth(0.0, 0.1, s) * (1.0 - smooth(0.35, 0.65, s));
    let mut g = GRAVITY * (1.0 + (SINK - 1.0) * smooth(0.0, 0.55, s));
    if plane > 0.0 && y < 1.0 {
        g -= GRAVITY * 1.35 * plane;
    }
    y -= g * dt;
    if !leaving {
        let mut k = s * (SINK_DRAG + SINK_DRAG_V * y.abs());
        if i.launched && y > 0.0 {
            k *= 0.35;
        }
        if y < 0.0 {
            k += 7.0 * plane;
        }
        y *= exp(-k * dt);
    }
    if i.jump_held && !i.on_ground && !leaving && depth > 0.9 && y < RISE + 0.5 {
        let want = max(-1.0, min(RISE, (depth - FLOAT) * 5.0));
        y += (want - y) * (1.0 - exp(-9.0 * dt));
    }

    let (mut leapt, mut stroked, mut jump_handled) = (false, false, false);
    if i.jump && !i.on_ground && depth > HANDLED {
        jump_handled = true;
        if depth >= LEAP_DEPTH {
            y = max(y, STROKE);
            stroked = true;
        } else if i.leap_wait <= 0.0 {
            y = max(y, LEAP);
            leapt = true;
        }
    } else if jumping {
        jump_handled = true;
        y = JUMP_SPEED;
    }
    Swum { vel: [x, y, z], leapt, stroked, jump_handled }
}
