//! The aim assist for a stick: `src/pad/assist.ts` and `src/game/pull.ts` of the web game.
//!
//! Near an enemy who can be seen, the view goes along with a small share of how that enemy moves. That
//! is all: with the sticks at rest nothing turns, somebody who stands still never moves the view, and
//! only movement is followed, never a place, so never the head either. A shot goes where the view
//! points, as always. Who may have it, how much, and why not more: `docs/controllers.md` over there.

use std::f64::consts::PI;

use ig_sim::Vec3;
use ig_sim::constants::{PLAYER_HEIGHT, PLAYER_RADIUS};
use serde_json::Value;

/// How much help there is. The server says so when somebody joins, and checks what comes back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strength {
    /// The share of an enemy's movement across the view that the view goes along with.
    pub pull: f64,
    /// How much slower the stick turns near one: 0.25 is a quarter.
    pub slow: f64,
}

/// Against bots, without a server.
pub const PULL: Strength = Strength { pull: 0.2, slow: 0.0 };
pub const NO_PULL: Strength = Strength { pull: 0.0, slow: 0.0 };
/// Of either, whatever is asked for.
const MOST: f64 = 0.4;
/// Metres: nobody further away counts.
pub const FAR: f64 = 65.0;
/// Radians a second: never faster than that along with anybody.
pub const FASTEST: f64 = 18.0 * PI / 180.0;

impl Strength {
    /// What the server says with `joined` and `assist`. An old one says nothing: then there is no help.
    pub fn read(said: Option<&Value>) -> Strength {
        let share = |name: &str| said.and_then(|s| s.get(name)).and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, MOST);
        Strength { pull: share("pull"), slow: share("slow") }
    }

    pub fn is_on(self) -> bool {
        self.pull > 0.0 || self.slow > 0.0
    }
}

/// Everything that decides whether there is help just now. `src/game/nearby.ts`.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// What the server said, or [`PULL`] without one.
    pub strength: Strength,
    /// The view was turned by nothing but a controller for a while ([`crate::AimWatch`]).
    pub by_pad: bool,
    /// Seconds since the last mouse or key.
    pub since_other: f64,
    pub ranked: bool,
    /// A drill with a best, the weekly challenge.
    pub counted: bool,
    /// No hands on anything: dead, a taunt, a replay, the end.
    pub watching: bool,
}

/// Seconds after the mouse or a key until there is help again.
const ALONE: f64 = 3.0;

pub fn may_help(m: &Moment) -> bool {
    m.strength.is_on() && m.by_pad && m.since_other >= ALONE && !m.ranked && !m.counted && !m.watching
}

/// An enemy who can be shot right now, where their feet are drawn. Nobody of our own team, nobody under
/// a spawn shield.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Whoever it is keeps the same number.
    pub who: u64,
    pub feet: Vec3,
}

/// What the game says once a frame.
#[derive(Clone, Copy)]
pub struct Near<'a> {
    pub eye: Vec3,
    /// The view: left and up are positive.
    pub yaw: f64,
    pub pitch: f64,
    pub marks: &'a [Mark],
    pub strength: Strength,
    /// Nothing solid between us and them. Asked about somebody at the crosshair only.
    pub sees: &'a dyn Fn(Vec3) -> bool,
}

/// Metres: all of it up to here, nothing from [`FAR`] on.
const NEAR: f64 = 25.0;
/// Around the body: of its half width, at least, at most.
const RIM: (f64, f64, f64) = (0.8, 0.5 * PI / 180.0, 2.5 * PI / 180.0);
/// How quickly it comes and goes, by the second.
const IN: f64 = 12.0;
const OUT: f64 = 20.0;
/// Of the pull, with only the left stick.
const WALKING: f64 = 0.35;
/// Of the stick's way: from here on it counts as used.
const MOVING: f64 = 0.12;
/// Radians a second: nobody runs like that, they came out somewhere else.
const JUMP: f64 = 12.0;

fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

fn soft(v: f64) -> f64 {
    let t = v.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Assist {
    who: Option<u64>,
    was: Vec3,
    /// 0 to 1: how close and how near somebody is right now.
    on: f64,
    used: f64,
    /// Their way in this frame, as it looks from here.
    go: [f64; 2],
}

/// A piece of a frame. Where everybody is is known once in each, and a shot inside of it must know nothing
/// of what the stick does afterwards: so the frame ends at the shot, and begins again.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// Seconds: this piece, and the whole frame.
    pub took: f64,
    pub frame: f64,
    pub first: bool,
}

impl Part {
    pub fn all(dt: f64) -> Part {
        Part { took: dt, frame: dt, first: true }
    }
}

impl Assist {
    pub fn clear(&mut self) {
        *self = Assist::default();
    }

    /// For the picture of it.
    pub fn is_on(&self) -> f64 {
        self.on
    }

    /// Is the crosshair on them, or right beside? How much, and how far off.
    fn near(m: &Mark, near: &Near) -> Option<(f64, f64)> {
        let (dx, dz) = (m.feet[0] - near.eye[0], m.feet[2] - near.eye[2]);
        let flat = dx.hypot(dz);
        if !(0.5..FAR).contains(&flat) {
            return None;
        }
        let half = (PLAYER_RADIUS / flat).atan();
        let rim = (half * RIM.0).clamp(RIM.1, RIM.2);
        let side = wrap((-dx).atan2(-dz) - near.yaw).abs() * near.pitch.cos();
        if side > half + rim {
            return None;
        }
        let feet = (m.feet[1] - near.eye[1]).atan2(flat);
        let head = (m.feet[1] + PLAYER_HEIGHT - near.eye[1]).atan2(flat);
        let off = (side - half).max(0.0).hypot((feet - near.pitch).max(near.pitch - head).max(0.0));
        if off >= rim {
            return None;
        }
        let much = (1.0 - soft(off / rim)) * (1.0 - soft((flat - NEAR) / (FAR - NEAR)));
        // Past the body's edge, then from its middle.
        Some((much, off * 100.0 + side))
    }

    /// `right` and `down`: what the stick wants to turn in this part. `aim`, `walk`: how far the right and
    /// the left stick are pushed, 0 to 1. Gives the turn with the help in it.
    pub fn step(&mut self, near: &Near, [right, down]: [f64; 2], aim: f64, walk: f64, part: Part) -> [f64; 2] {
        let dt = part.took;
        if dt <= 0.0 {
            return [right, down];
        }
        // Whoever it is keeps it until they are gone from there: somebody who runs through in front of
        // them takes nothing along.
        let (mut best, mut least) = (None, f64::INFINITY);
        for m in near.marks {
            let Some((much, far)) = Assist::near(m, near) else { continue };
            let mine = Some(m.who) == self.who;
            if (!mine && far >= least) || !(near.sees)(m.feet) {
                continue;
            }
            best = Some((m, much));
            if mine {
                break;
            }
            least = far;
        }
        let Some((best, much)) = best else {
            self.clear();
            return [right, down];
        };
        // Another one: from nothing again.
        let same = Some(best.who) == self.who;
        if !same {
            (self.who, self.on) = (Some(best.who), 0.0);
        }
        // Their own way since the last frame, as it looks from here, and what of it falls into this part.
        if part.first || !same {
            let (eye, was, now) = (near.eye, self.was, best.feet);
            let way = |at: Vec3| (-(at[0] - eye[0])).atan2(-(at[2] - eye[2]));
            let up = |at: Vec3| (at[1] + PLAYER_HEIGHT / 2.0 - eye[1]).atan2((at[0] - eye[0]).hypot(at[2] - eye[2]));
            self.go = if same { [-wrap(way(now) - way(was)), up(was) - up(now)] } else { [0.0; 2] };
            self.was = now;
        }
        let [go_right, go_down] = self.go.map(|v| v * (dt / part.frame));

        self.on += (much - self.on) * (1.0 - (-(if much > self.on { IN } else { OUT }) * dt).exp());
        let by_aim = if aim > 0.0 { (aim / MOVING).min(1.0) } else { 0.0 };
        let want = by_aim.max(if walk > 0.0 { WALKING } else { 0.0 });
        self.used = if want == 0.0 { 0.0 } else { self.used + (want - self.used) * (1.0 - (-IN * dt).exp()) };
        let moved = go_right * go_right + go_down * go_down;

        let (mut yaw, mut pitch) = (right, down);
        if near.strength.slow > 0.0 {
            // Not where the stick goes along with them: that would make it harder to follow.
            let along = if moved > 0.0 { ((right * go_right + down * go_down) / moved).clamp(0.0, 1.0) } else { 0.0 };
            let keep = 1.0 - near.strength.slow * self.on;
            yaw = along * go_right + (right - along * go_right) * keep;
            pitch = along * go_down + (down - along * go_down) * keep;
        }
        let speed = moved.sqrt() / dt;
        if speed == 0.0 || speed > JUMP {
            return [yaw, pitch];
        }
        let pull = FASTEST * ((near.strength.pull * self.on * self.used * speed) / FASTEST).tanh() / speed;
        [yaw + go_right * pull, pitch + go_down * pull]
    }
}
