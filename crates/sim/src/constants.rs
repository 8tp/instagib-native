//! `src/game/constants.ts` and the numbers of `move-tuning.ts`. The names are the same, so a change
//! there is easy to find here.

use std::f64::consts::FRAC_PI_2;

pub const TICK_HZ: f64 = 64.0;
pub const TICK_DT: f64 = 1.0 / TICK_HZ;

pub const PLAYER_RADIUS: f64 = 0.4;
pub const PLAYER_HEIGHT: f64 = 1.8;
pub const EYE_HEIGHT: f64 = 1.6;

pub const WALK_SPEED: f64 = 10.0;
pub const GROUND_ACCEL: f64 = 14.0;
pub const AIR_ACCEL: f64 = 12.0;
pub const AIR_WISHSPEED_CAP: f64 = 1.6;
pub const AIR_CONTROL: f64 = 2.0;
pub const FRICTION: f64 = 6.0;
pub const STOP_SPEED: f64 = 3.0;
pub const GRAVITY: f64 = 25.0;
pub const JUMP_SPEED: f64 = 9.0;
pub const MAX_HORIZONTAL_SPEED: f64 = 50.0;

pub const AIR_JUMPS: u32 = 1;
pub const DASH_SPEED: f64 = 22.0;
pub const DASH_DURATION: f64 = 0.15;
pub const DASH_COOLDOWN: f64 = 2.5;
/// Metres a second away from the wall, and the share of the speed along it that stays.
pub const WALL_PUSH: f64 = 6.75;
pub const WALL_KEEP: f64 = 0.93;
pub const WALL_JUMP_UP: f64 = 7.0;
pub const WALL_JUMP_GRACE: f64 = 0.18;

/// How long a press waits for the ground.
pub const JUMP_BUFFER: f64 = 0.1;
/// A ledge this high is walked onto.
pub const STEP_UP: f64 = 0.5;

pub const BOOST_RANGE: f64 = 4.0;
pub const BOOST_IMPULSE: f64 = 20.0;
pub const BOOST_FORWARD_BIAS: f64 = 0.5;
pub const BOOST_AIRCTRL_BONUS: f64 = 0.4;
pub const BOOST_AIRCTRL_TIME: f64 = 0.4;
pub const BOOST_COOLDOWN: f64 = 0.3;

pub const RAIL_COOLDOWN: f64 = 1.2;
pub const RAIL_RANGE: f64 = 200.0;
/// The shot starts this far in front of the eye.
pub const RAIL_START: f64 = 0.3;
/// Above this share of a body's height a hit is a headshot.
pub const HEADSHOT: f64 = 0.78;

pub const PITCH_LIMIT: f64 = FRAC_PI_2 - 0.01;
/// Degrees a count of the mouse turns at sensitivity 1, as in Quake and Source.
pub const M_YAW_DEG: f64 = 0.022;
/// Up and down, not across.
pub const FOV_DEG: f64 = 90.0;
