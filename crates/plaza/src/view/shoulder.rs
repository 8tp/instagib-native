//! Third person: the picture is taken from over the right shoulder, as far back as the walls let it. It
//! turns exactly like the eyes do; only the place it is taken from is another one.

use ig_sim::{Aabb, Vec3};

use super::{EYE, along, eased, len, mix, near, smooth, way_of};

/// Metres from the eye: to the right, up and back.
struct Off {
    side: f64,
    up: f64,
    back: f64,
}

const WALK: Off = Off { side: 0.72, up: 0.2, back: 2.5 };
/// A taunt: from the middle, and the mouse goes round us.
const SHOW: Off = Off { side: 0.0, up: 0.3, back: 3.1 };
/// Up again where it is tight beside us, to look over ourselves and not at our back.
const RISE: f64 = 0.5;
/// With our back to a wall higher still: our head and hat are then below the picture.
const OVER: f64 = 1.25;
const NO_ROOM: f64 = 0.7;
/// Metres over the feet: with that below the picture, a piece of hat is all one sees of us …
const NECK: f64 = 1.5;
/// … and that long nobody minds: it does not come and go while we turn about.
const PART_SEC: f64 = 0.5;
/// It stays this far off a wall: what is nearer than 0.1 m isn't drawn.
const GAP: f64 = 0.22;
/// Thinner than this both ways: it may stand between us and the camera.
const POLE: f64 = 0.5;
/// What is coming is seen this early, in seconds, so the camera slides and doesn't jump.
const SOON: f64 = 0.15;
/// The same for turning: radians, and how much less it counts.
const TURNS: [(f64, f64); 4] = [(0.3, 0.3), (-0.3, 0.3), (0.7, 0.7), (-0.7, 0.7)];
const SWITCH_SEC: f64 = 0.32;
/// Nearer to the middle of the body than this it would show the inside of it.
const CLOSE: f64 = 0.5;
const REACH: f64 = 5.0;

/// Where the line is inside a box made larger by `grow`: from and to.
fn through(o: Vec3, d: Vec3, b: &Aabb, grow: f64) -> Option<(f64, f64)> {
    let (mut enter, mut leave) = (f64::NEG_INFINITY, f64::INFINITY);
    for a in 0..3 {
        let (lo, hi) = (b.min[a] - grow - o[a], b.max[a] + grow - o[a]);
        if d[a].abs() < 1e-9 {
            if lo > 0.0 || hi < 0.0 {
                return None;
            }
            continue;
        }
        let (t1, t2) = (lo / d[a], hi / d[a]);
        enter = enter.max(t1.min(t2));
        leave = leave.min(t1.max(t2));
        if enter > leave {
            return None;
        }
    }
    (leave > 0.0).then_some((enter, leave))
}

fn apart(o: Vec3, b: &Aabb) -> f64 {
    (0..3).map(|a| (b.min[a] - o[a]).max(o[a] - b.max[a])).fold(f64::NEG_INFINITY, f64::max)
}

fn is_pole(b: &Aabb) -> bool {
    b.max[0] - b.min[0] < POLE && b.max[2] - b.min[2] < POLE
}

/// How far the camera gets from `o` along `d` (1 long), at most `most`.
pub fn room(o: Vec3, d: Vec3, most: f64, boxes: &[Aabb]) -> f64 {
    let mut far = most;
    for b in boxes.iter().filter(|b| !is_pole(b)) {
        let Some((enter, _)) = through(o, d, b, GAP) else { continue };
        if enter >= 0.0 {
            far = far.min(enter);
        } else if let Some((enter, _)) = through(o, d, b, (apart(o, b) - 0.005).max(0.0)) {
            // It is close to this one already (a low ceiling): only never closer.
            far = far.min(enter.max(0.0));
        }
    }
    for b in boxes.iter().filter(|b| is_pole(b)) {
        if let Some((enter, leave)) = through(o, d, b, GAP)
            && far > enter
            && far < leave
        {
            far = enter.max(0.0);
        }
    }
    far
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Shoulder {
    /// What was asked for.
    pub on: bool,
    /// How far on the way it is: 0 in our eyes, 1 over the shoulder.
    pub out: f64,
    pub at: Vec3,
    /// Our own robot can be drawn: the camera isn't inside it.
    pub seen: bool,
    side: f64,
    back: f64,
    rise: f64,
    show: f64,
    /// Seconds that only a piece of us has been in the picture.
    part: f64,
}

/// What it goes by, each frame.
#[derive(Clone, Copy, Debug)]
pub struct Eyes {
    pub at: Vec3,
    pub vel: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    /// The picture's edges 1 m ahead of us: up, and to the side.
    pub edges: [f64; 2],
}

impl Shoulder {
    pub fn active(&self) -> bool {
        self.on || self.out > 0.0
    }

    pub fn reset(&mut self) {
        (self.on, self.seen, self.out, self.show) = (false, false, 0.0, 0.0);
    }

    /// Once a frame. `showing`: we taunt; `still`: no moving there, for who wants it calm.
    pub fn place(&mut self, eyes: &Eyes, dt: f64, boxes: &[Aabb], showing: bool, still: bool) {
        let Eyes { at: eye, vel, yaw, pitch, .. } = *eyes;
        let first = self.out == 0.0;
        let step = if still { 1.0 } else { dt / SWITCH_SEC };
        self.out = (self.out + if self.on { step } else { -step }).clamp(0.0, 1.0);
        let s = smooth(self.out);
        let show = f64::from(u8::from(showing));
        self.show = if first { show } else { eased(self.show, show, 5.0, dt) };
        let side = mix(WALK.side, SHOW.side, self.show);
        let back = mix(WALK.back, SHOW.back, self.show);
        let near = &near(boxes, eye, REACH);

        let right = [yaw.cos(), 0.0, -yaw.sin()];
        let behind = |turn: f64| way_of(yaw + turn, pitch).map(|v| -v);
        let speed = len(vel);
        let soon = if speed > 0.5 {
            let d = vel.map(|v| v / speed);
            along(eye, d, room(eye, d, speed * SOON, near))
        } else {
            eye
        };
        let up = (mix(WALK.up, SHOW.up, self.show) + self.rise) * s;
        let lift = |o: Vec3| along(o, [0.0, 1.0, 0.0], room(o, [0.0, 1.0, 0.0], up, near));
        let (top, top_soon) = (lift(eye), lift(soon));
        let slide = |was: f64, want: f64, now: f64| {
            now.min(if first { want } else { eased(was, want, if want < was { 16.0 } else { 5.0 }, dt) })
        };

        let side_now = room(top, right, side, near);
        let side_soon = room(top_soon, right, side, near);
        self.side = slide(self.side, side_now.min(side_soon), side_now);
        // (Once more: not in a pole on the way.)
        let from = along(top, right, room(top, right, self.side * s, near));
        let back_now = room(from, behind(0.0), back, near);
        let ahead = along(top_soon, right, self.side.min(side_soon) * s);
        let mut want = back_now.min(room(ahead, behind(0.0), back, near));
        for (turn, less) in TURNS {
            want = want.min(mix(room(from, behind(turn), back, near), back, less));
        }
        self.back = slide(self.back, want, back_now);
        self.at = along(from, behind(0.0), room(from, behind(0.0), self.back * s, near));

        let beside = if side > 0.1 { (1.0 - self.side / side).max(0.0) } else { 0.0 };
        let over = OVER * ((NO_ROOM - self.back) / 0.3).clamp(0.0, 1.0);
        let rise = (RISE * beside).max(over) * (1.0 - self.show);
        self.rise = if first { rise } else { eased(self.rise, rise, 8.0, dt) };
        self.look(eyes, dt, still);
    }

    /// All of us or nothing: are head and shoulders in the picture?
    fn look(&mut self, eyes: &Eyes, dt: f64, still: bool) {
        let Eyes { at: eye, yaw, pitch, edges: [tall, wide], .. } = *eyes;
        let feet = eye[1] - EYE;
        let body = self.at[1].clamp(feet, feet + 1.8);
        let gone = len([self.at[0] - eye[0], self.at[1] - body, self.at[2] - eye[2]]);
        let more = if self.seen { 0.0 } else { 0.08 };
        let w = way_of(yaw, pitch);
        let [x, y, z] = [eye[0] - self.at[0], feet + NECK - self.at[1], eye[2] - self.at[2]];
        let ahead = x * w[0] + y * w[1] + z * w[2];
        let up = y * pitch.cos() - (x * -yaw.sin() + z * -yaw.cos()) * pitch.sin();
        let across = (x * yaw.cos() - z * yaw.sin()).abs();
        let whole = ahead > 0.0 && up.abs() < ahead * tall * (1.0 - more) && across < ahead * wide * (1.0 - more);
        self.part = if whole || self.show > 0.5 { 0.0 } else { self.part + dt };
        let may = if self.seen && !still { PART_SEC } else { 0.0 };
        self.seen = gone > CLOSE + more && self.part <= may;
    }
}
