//! The killcam's camera: one unbroken shot, live, from our eyes to whoever got us.
//! `replay-chase.ts`.
//!
//! - the hit: our view is knocked the way the shot went, stands still for a blink and is thrown back
//!   out of our head;
//! - the flight: it turns to them and flies there, round the walls. Where it cannot go straight it
//!   takes the rail (that way was free) and then their own steps;
//! - the rest: it stays in front of them, close, and goes where they go.
//!
//! It never cuts. Each frame of the flight covers a share of the way that is left, so it does not
//! matter that they run on meanwhile.

use std::f64::consts::{PI, TAU};

use ig_sim::constants::EYE_HEIGHT;
use ig_sim::{Aabb, Vec3};

use crate::camera::{CHEST, MARGIN, room};
use crate::vec::{add, along, between, far, len, mix, ramp, share, smooth, smoother, sub, up, wrap};

pub const HIT: f64 = 0.35;
pub const THERE: f64 = 0.95;
/// Where things are to keep calm: the same way, slower.
const CALM_THERE: f64 = 1.35;
const STILL: f64 = 0.09;

/// Out of our head, and over our shoulder, not through our neck.
const BACK: f64 = 2.4;
const BACK_UP: f64 = 0.3;
/// Degrees off the shot's way on.
const BACKS: [f64; 9] = [14.0, -14.0, 40.0, -40.0, 75.0, -75.0, 115.0, -115.0, 180.0];
/// From them, and with their arms out.
const NEAR: f64 = 2.9;
const TAUNT: f64 = 3.4;
const CLOSE_FOV: f64 = 50.0;
const CALM_FOV: f64 = 58.0;
/// Radians it looks down on them: level, over what is in the way, from above.
const RISES: [f64; 3] = [0.1, 0.5, 1.0];
/// Degrees off their nose.
const FRONT: f64 = 38.0;
const ROUND: [f64; 11] = [38.0, -38.0, 60.0, -60.0, 88.0, -88.0, 120.0, -120.0, 150.0, -150.0, 180.0];
/// Never closer to a wall than this, and so much on the way.
const HARD: f64 = 0.12;
const SQUEEZE: f64 = 0.15;
/// Seconds: it makes room for where they are about to be, and picks its side for later.
const SOON: [f64; 2] = [0.14, 0.28];
const LATER: f64 = 0.6;
const TIGHT: f64 = 1.8;
/// It never flies past them closer than this, or lower: over their chest.
const KEEP: f64 = 1.5;
const KEEP_UP: f64 = 0.25;
/// Points round them. Over their head is so much further.
const RING: usize = 12;
const OVER: f64 = 2.0;
/// For a moment after it has arrived, too.
const KEEP_FOR: f64 = 0.35;
/// Between two of their steps that are remembered.
const STRIDE: f64 = 0.3;
/// Further than anybody moves in a frame: through a door, or a new life.
const GONE: f64 = 3.0;

/// Away from a point: `a` as a view's yaw that looks back at it.
fn out(a: f64, rise: f64, d: f64) -> Vec3 {
    let (s, c) = a.sin_cos();
    [s * rise.cos() * d, rise.sin() * d, c * rise.cos() * d]
}

/// Which way from `a` to `b`, as a view's yaw and pitch.
fn yaw_to(a: Vec3, b: Vec3) -> f64 {
    (a[0] - b[0]).atan2(a[2] - b[2])
}

fn pitch_to(a: Vec3, b: Vec3) -> f64 {
    (b[1] - a[1]).atan2((b[0] - a[0]).hypot(b[2] - a[2]))
}

/// The line from `a` to `b` comes closer to somebody (`c`, their chest) than `m`.
fn passes(c: Vec3, a: Vec3, b: Vec3, m: f64) -> bool {
    let (d, e) = (sub(b, a), sub(c, a));
    let dot = |p: Vec3, q: Vec3| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let k = ramp(dot(e, d), 0.0, dot(d, d).max(1e-6));
    far(between(a, b, k), c) < m
}

/// Only the walls near `p`.
fn around(all: &[Aabb], p: Vec3, m: f64) -> Vec<Aabb> {
    let near = |b: &&Aabb| (0..3).all(|i| b.max[i] > p[i] - m && b.min[i] < p[i] + m);
    all.iter().filter(near).copied().collect()
}

/// Them, now.
#[derive(Clone, Copy, Debug)]
pub struct Quarry {
    pub feet: Vec3,
    pub yaw: f64,
    pub alive: bool,
    pub taunting: bool,
}

/// How it found us. Angles in radians, the field of view in degrees.
#[derive(Clone, Copy, Debug)]
pub struct Fall {
    /// Ours, as last drawn.
    pub eye: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub fov: f64,
    /// The eye that shot us.
    pub from: Option<Vec3>,
    /// Our eye where the shot found us: seen from here we may be a step further.
    pub hit: Option<Vec3>,
}

#[derive(Clone, Debug)]
pub struct KillerCam {
    /// The lens, as of the last step.
    pub at: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub fov: f64,
    /// Seconds: it has arrived.
    pub there: f64,

    boxes: Vec<Aabb>,
    you: Fall,
    calm: bool,
    /// None before the first step, which is the moment itself.
    t: Option<f64>,
    /// Where the hit throws it.
    back: Vec3,
    /// 1: it has to turn right round to see them.
    behind: f64,
    knock: [f64; 3],
    /// It has arrived; a little later if they ran round a corner meanwhile.
    here: bool,
    /// Metres a second: any more would be a cut.
    fastest: f64,

    feet: Option<Vec3>,
    /// Their chest, evened out.
    focus: Vec3,
    /// Which way they look, evened out.
    face: f64,
    /// How fast they move.
    going: Vec3,
    taunting: bool,
    /// Dead, or not here any more: it stays where it last saw them.
    gone: bool,
    /// The rail, then their steps: known to be free.
    way: Vec<Vec3>,
    /// The next point of it.
    leg: usize,
    on_way: bool,

    /// Where it stands round them.
    round: Option<f64>,
    wanted: f64,
    spin: f64,
    rise: f64,
    wanted_rise: f64,
    dist: f64,
    near: Vec<Aabb>,
    near_at: Option<Vec3>,

    look_yaw: f64,
    look_pitch: f64,
}

fn sees(boxes: &[Aabb], a: Vec3, b: Vec3, wide: f64) -> bool {
    let d = sub(b, a);
    let long = len(d);
    long < 0.05 || room(boxes, a, d, long, wide) >= long - 0.02
}

impl KillerCam {
    pub fn new(boxes: &[Aabb], you: Fall, calm: bool) -> KillerCam {
        let Fall { eye, yaw, from, hit, .. } = you;
        let there = if calm { CALM_THERE } else { THERE };
        // The way the shot went on, and how much of that is across our view.
        let shot = from.map(|f| sub(eye, f)).filter(|d| d[0].hypot(d[2]) > 0.3);
        let on = shot.map_or(yaw, |d| d[0].atan2(d[2]));
        let side = on.sin() * yaw.cos() - on.cos() * yaw.sin();
        let front = on.sin() * yaw.sin() + on.cos() * yaw.cos();
        let knock = if calm { [0.0; 3] } else { [-0.12 * side, 0.13 * front, if side >= 0.0 { -1.0 } else { 1.0 }] };
        let (mut top, mut back) = (f64::NEG_INFINITY, [0.0; 3]);
        for deg in BACKS.iter().filter(|_| !calm) {
            let d = out(on + deg.to_radians(), BACK_UP, BACK);
            let free = room(boxes, eye, d, BACK, MARGIN) / BACK;
            let s = free - 0.35 * deg.to_radians().abs() / PI;
            if s > top + 1e-6 {
                (top, back) = (s, d.map(|x| x * free));
            }
        }
        let back = add(eye, back);
        KillerCam {
            at: eye,
            yaw,
            pitch: you.pitch,
            roll: 0.0,
            fov: you.fov,
            there,
            boxes: boxes.to_vec(),
            you,
            calm,
            t: None,
            back,
            behind: from.map_or(0.0, |f| wrap(yaw_to(eye, f) - yaw).abs() / PI),
            knock,
            here: false,
            fastest: (2.3 * far(back, from.unwrap_or(eye)) / (there - HIT)).max(45.0),
            feet: None,
            focus: from.map_or(eye, |f| up(f, CHEST - EYE_HEIGHT)),
            face: 0.0,
            going: [0.0; 3],
            taunting: false,
            gone: false,
            way: hit.into_iter().chain(from).collect(),
            leg: 0,
            on_way: false,
            round: None,
            wanted: 0.0,
            spin: 0.0,
            rise: RISES[0],
            wanted_rise: RISES[0],
            dist: NEAR,
            near: Vec::new(),
            near_at: None,
            look_yaw: 0.0,
            look_pitch: 0.0,
        }
    }

    /// They died or went away; it stays where they were.
    pub fn lost(&self) -> bool {
        self.gone
    }

    /// 0 on the way, 1: they fill the picture.
    pub fn closeness(&self) -> f64 {
        smooth(ramp(self.t.unwrap_or(-1.0), 0.45, self.there + 0.1))
    }

    /// One frame on. `q`: them now, None if they are not here. The first call is the moment itself.
    pub fn step(&mut self, dt: f64, q: Option<Quarry>) {
        let before = self.t.unwrap_or(0.0);
        let t = self.t.map_or(0.0, |t| t + dt);
        self.t = Some(t);
        self.see(q, t, dt);
        let ahead = self.stand(t, before, dt);
        self.look(t, dt, ahead);
    }

    fn see(&mut self, q: Option<Quarry>, t: f64, dt: f64) {
        let jumped = |feet: Vec3| self.feet.is_some_and(|was| far(was, feet) > GONE.max(40.0 * dt));
        match q.filter(|q| q.alive && !jumped(q.feet)) {
            _ if self.gone => self.taunting = false,
            None => {
                self.gone = self.feet.is_some() || t > 0.0;
                (self.taunting, self.going) = (false, [0.0; 3]);
            }
            Some(q) => {
                let was = self.feet.replace(q.feet);
                if let Some(was) = was.filter(|_| dt > 0.0) {
                    let now = sub(q.feet, was).map(|d| d / dt);
                    self.going = between(self.going, now, share(12.0, dt));
                }
                self.taunting = q.taunting;
                let eye = up(q.feet, EYE_HEIGHT);
                if self.way.last().is_none_or(|last| far(*last, eye) > STRIDE) {
                    self.way.push(eye);
                }
                if was.is_none() {
                    (self.focus, self.face) = (self.chest(), q.yaw);
                }
                self.face += wrap(q.yaw - self.face) * share(5.0, dt);
            }
        }
        let c = self.chest();
        self.focus = [0, 1, 2].map(|i| mix(self.focus[i], c[i], share(if i == 1 { 8.0 } else { 14.0 }, dt)));
    }

    fn chest(&self) -> Vec3 {
        match (self.feet, self.you.from) {
            (Some(feet), _) => up(feet, CHEST),
            (None, Some(from)) => up(from, CHEST - EYE_HEIGHT),
            (None, None) => self.focus,
        }
    }

    /// Where it stands. What is ahead of it, if it cannot see them from there yet.
    fn stand(&mut self, t: f64, before: f64, dt: f64) -> Option<Vec3> {
        let was = self.at;
        let ahead = self.fly(t, before, dt);
        if t <= HIT || t > self.there + KEEP_FOR || self.feet.is_none() {
            return ahead;
        }
        let flown = self.at;
        self.keep_off(dt);
        // Both together still no faster than it may go.
        let over = far(was, self.at) / (self.fastest * dt);
        if over > 1.0 {
            let p = between(was, self.at, 1.0 / over);
            self.at = if sees(&self.boxes, was, p, HARD / 2.0) { p } else { flown };
        }
        ahead
    }

    /// Out of their way: back first, and up where a wall is behind it.
    fn keep_off(&mut self, dt: f64) {
        let c = self.chest();
        let [x, y, z] = sub(self.at, c);
        let d = x.hypot(z);
        if d > KEEP * 1.5 || y.abs() > 2.5 {
            return;
        }
        let most = self.fastest * dt;
        let (boxes, at) = (&self.boxes, &mut self.at);
        let go = |at: &mut Vec3, dir: Vec3, m: f64| {
            let free = m.min(most).min(room(boxes, *at, dir, m, HARD) - 0.01).max(0.0);
            *at = along(*at, dir, free);
        };
        let low = c[1] + KEEP_UP - at[1];
        if low > 0.01 {
            go(at, [0.0, 1.0, 0.0], low * ((1.5 * KEEP - d) / 0.5).min(1.0));
        }
        let rest = |m: f64| (KEEP * KEEP - m * m).max(0.0).sqrt();
        let aside = rest(at[1] - c[1]) - d;
        if aside > 0.01 && d > 0.05 {
            go(at, [x / d, 0.0, z / d], aside);
        }
        let rise = rest((at[0] - c[0]).hypot(at[2] - c[2])) - (at[1] - c[1]);
        if rise > 0.01 {
            go(at, [0.0, 1.0, 0.0], rise);
        }
    }

    fn fly(&mut self, t: f64, before: f64, dt: f64) -> Option<Vec3> {
        if t <= HIT {
            self.at = between(self.you.eye, self.back, 1.0 - (1.0 - ramp(t, STILL, HIT)).powi(3));
            return None;
        }
        // Nobody knows where to.
        if self.feet.is_none() && self.you.from.is_none() {
            return None;
        }
        let goal = self.beside(dt);
        if self.here {
            // A hop or a push shakes them, not the picture.
            self.at = self.short(between(self.at, goal, share(26.0, dt)));
            return None;
        }
        // Shot from behind: it turns to them first, then goes.
        let eased = |x: f64| smoother(ramp(x, HIT + 0.08 * self.behind, self.there));
        let (a, b) = (eased(before), eased(t));
        let way = self.route(goal);
        let mut route = self.around(&way);
        let mut from = self.at;
        let mut left = 0.0;
        for p in &route {
            left += far(from, *p);
            from = *p;
        }
        let mut go = (if b >= 1.0 { left } else { left * ((b - a) / (1.0 - a)) }).min(self.fastest * dt);
        self.here = b >= 1.0 && go >= left;
        while let Some(next) = route.first().copied() {
            let d = far(self.at, next);
            if d > go {
                self.at = between(self.at, next, go / d);
                break;
            }
            go -= d;
            route.remove(0);
            self.at = next;
            if !route.is_empty() && way.contains(&next) {
                self.leg += 1;
            }
        }
        if route.len() < 2 {
            return None;
        }
        // Round the corner: a few metres on.
        let (mut on, mut p) = (4.0, self.at);
        for next in route {
            let d = far(p, next);
            if d >= on {
                return Some(between(p, next, on / d));
            }
            on -= d;
            p = next;
        }
        None
    }

    /// The way, but round them instead of through them.
    fn around(&self, route: &[Vec3]) -> Vec<Vec3> {
        if self.feet.is_none() {
            return route.to_vec();
        }
        let c = self.chest();
        let (mut all, mut a) = (Vec::new(), self.at);
        // It left out a point that they stand on.
        let mut left = false;
        for (i, &b) in route.iter().enumerate() {
            if i + 1 < route.len() && passes(c, b, b, KEEP) {
                left = true;
                continue;
            }
            if passes(c, a, b, KEEP - 0.05) || (left && !sees(&self.boxes, a, b, SQUEEZE)) {
                let Some(ring) = self.ring(c, a, b) else { return route.to_vec() };
                all.extend(ring);
            }
            all.push(b);
            (a, left) = (b, false);
        }
        all
    }

    /// The shortest way from `a` to `b` by points round them, or over their head.
    fn ring(&self, c: Vec3, a: Vec3, b: Vec3) -> Option<Vec<Vec3>> {
        let r = KEEP + 0.15;
        let at: [Vec3; RING + 1] = std::array::from_fn(|i| {
            if i == RING {
                return up(c, r + 0.3);
            }
            let (s, co) = (i as f64 / RING as f64 * TAU).sin_cos();
            [c[0] + s * r, c[1] + KEEP_UP + 0.1, c[2] + co * r]
        });
        // Already closer, or their place is: no closer than that.
        let m = (KEEP - 0.1).min(far(a, c) - 0.05).min(far(b, c) - 0.05);
        let open = |p: Vec3, q: Vec3| !passes(c, p, q, m) && sees(&self.boxes, p, q, HARD);
        let over = |i: usize| if i == RING { OVER } else { 0.0 };
        let mut long = [f64::INFINITY; RING + 1];
        for (i, p) in at.iter().enumerate() {
            if open(a, *p) {
                long[i] = far(a, *p) + over(i);
            }
        }
        let (mut from, mut todo) = ([None; RING + 1], [true; RING + 1]);
        loop {
            let left = (0..=RING).filter(|i| todo[*i]);
            let i = left.reduce(|x, y| if long[y] < long[x] { y } else { x })?;
            if long[i] == f64::INFINITY {
                return None;
            }
            if open(at[i], b) {
                let mut way: Vec<Vec3> = std::iter::successors(Some(i), |k| from[*k]).map(|k| at[k]).collect();
                way.reverse();
                return Some(way);
            }
            todo[i] = false;
            for k in 0..=RING {
                let beside = i == RING || k == RING || k == (i + 1) % RING || k == (i + RING - 1) % RING;
                let d = long[i] + far(at[i], at[k]) + over(k);
                if todo[k] && beside && d < long[k] && open(at[i], at[k]) {
                    (long[k], from[k]) = (d, Some(i));
                }
            }
        }
    }

    /// From here to `goal`: straight if that is free, else by the furthest point of the known way it
    /// can see.
    fn route(&mut self, goal: Vec3) -> Vec<Vec3> {
        if sees(&self.boxes, self.at, goal, SQUEEZE) {
            self.on_way = false;
            return vec![goal];
        }
        // On that way it only goes on. If it had left it for a place in front of them that a wall
        // hides now, it may have to go back to it.
        let least = if self.on_way { self.leg + 1 } else { 0 };
        let furthest =
            |wide: f64| (least..self.way.len()).rev().find(|i| sees(&self.boxes, self.at, self.way[*i], wide));
        let next = furthest(SQUEEZE).or_else(|| if self.on_way { None } else { furthest(0.02) });
        self.leg = next.unwrap_or(self.leg);
        self.on_way = true;
        let rest = self.way.get(self.leg..).unwrap_or_default();
        rest.iter().copied().chain([goal]).collect()
    }

    /// The place in front of them. It drifts round them as they turn, never whips.
    fn beside(&mut self, dt: f64) -> Vec3 {
        let c = self.chest();
        if self.near_at.is_none_or(|at| far(at, c) > 2.0) {
            (self.near_at, self.near) = (Some(c), around(&self.boxes, c, NEAR + 4.0));
        }
        let near = &self.near;
        let nose = self.face + PI;
        let now = self.round.unwrap_or_else(|| (self.at[0] - c[0]).atan2(self.at[2] - c[2]));
        let reach = if self.taunting { TAUNT } else { NEAR };
        let speed = len(self.going);
        let run = if speed > 0.5 { room(near, c, self.going, speed * LATER, MARGIN) / speed } else { 0.0 };
        let then = |sec: f64| along(c, self.going, sec.min(run));
        let (soon, later) = (SOON.map(then), then(LATER));
        // How far it can stand off on that side, now and in a moment.
        let space = |a: f64, rise: f64| {
            let d = out(a, rise, reach);
            let now = room(near, c, d, reach, MARGIN);
            if run <= 0.02 {
                return now;
            }
            soon.iter().fold(now, |least, p| least.min(room(near, *p, d, reach, HARD)))
        };
        let (mut best, last, last_rise) = (f64::NEG_INFINITY, self.wanted, self.wanted_rise);
        for deg in ROUND {
            let a = nose + deg.to_radians();
            let aside = (deg.to_radians().abs() - FRONT.to_radians()).max(0.0) / PI;
            let off = if self.taunting { 1.4 } else { 0.9 } * aside + 0.7 * wrap(a - now).abs() / PI;
            let tight = match run > 0.02 {
                true => (TIGHT - room(near, later, out(a, RISES[0], reach), reach, HARD)).max(0.0),
                false => 0.0,
            };
            for rise in RISES {
                let free = space(a, rise);
                let same = self.round.is_some() && rise == last_rise && wrap(a - last).abs() < 0.3;
                let s =
                    2.0 * free / reach - 1.2 * (TIGHT - free).max(0.0) - 0.5 * tight - off - 0.6 * (rise - RISES[0])
                        + if same { 0.2 } else { 0.0 };
                if s > best {
                    (best, self.wanted, self.wanted_rise) = (s, a, rise);
                }
            }
        }
        if self.round.is_none() {
            self.rise = self.wanted_rise;
        }
        let round = self.round.unwrap_or(self.wanted);
        // Short of room where it is now: out of there faster, and up if that helps.
        let short = ramp(TIGHT - space(round, self.rise), 0.0, 0.8);
        let mut rise = self.wanted_rise;
        if short > 0.0 {
            for up in RISES {
                if space(round, up) > space(round, rise) + 0.3 {
                    rise = up;
                }
            }
        }
        let fast = if self.taunting {
            3.2
        } else if self.calm {
            0.9
        } else {
            1.8
        };
        let most = if self.gone { 0.0 } else { fast + 3.0 * short };
        let turn = ((3.5 + 4.0 * short) * wrap(self.wanted - round)).min(most).max(-most);
        self.spin += (turn - self.spin) * share(8.0, dt);
        let round = round + self.spin * dt;
        self.round = Some(round);
        if !self.gone {
            self.rise += (rise - self.rise) * share(4.0 + 6.0 * short, dt);
        }
        // In before the wall is there, out again gently.
        let free = space(round, self.rise).min(space(round + self.spin * 0.2, self.rise));
        self.dist += (free - self.dist) * share(if free < self.dist { 14.0 } else { 4.0 }, dt);
        let p = add(self.focus, out(round, self.rise, self.dist));
        let seen = self.short(p);
        if seen != p {
            self.dist = self.dist.min(far(c, seen).max(0.5));
        }
        seen
    }

    /// Whatever happens it is on their side of the wall.
    fn short(&self, p: Vec3) -> Vec3 {
        let c = self.chest();
        let d = sub(p, c);
        let long = len(d);
        let clear = room(&self.near, c, d, long, HARD);
        if clear < long { between(c, p, clear / long) } else { p }
    }

    fn look(&mut self, t: f64, dt: f64, ahead: Option<Vec3>) {
        let (you, calm) = (self.you, self.calm);
        let known = self.feet.is_some() || you.from.is_some();
        if known {
            let to = ahead.unwrap_or_else(|| up(self.focus, 0.12));
            let (y, p) = (yaw_to(self.at, to), pitch_to(self.at, to));
            if t <= HIT {
                (self.look_yaw, self.look_pitch) = (you.yaw + wrap(y - you.yaw), p);
            } else {
                let k = share(if ahead.is_some() { 12.0 } else { 18.0 }, dt);
                self.look_yaw += wrap(y - self.look_yaw) * k;
                self.look_pitch += (p - self.look_pitch) * k;
            }
        } else {
            (self.look_yaw, self.look_pitch) = (you.yaw, you.pitch.min(-0.2));
        }
        // The further it has to turn, the sooner it begins.
        let sooner = 0.18 * self.behind;
        let turned = smoother(if calm { ramp(t, HIT, 1.0) } else { ramp(t, 0.28 - sooner, 0.68 - sooner) });
        let knocked = 1.0 - smooth(ramp(t, STILL, 0.42));
        let near = self.closeness();
        // Out of our head it glances at us, if we are anywhere in front of it.
        let me = up(you.eye, -0.5);
        let aside = wrap(yaw_to(self.at, me) - you.yaw);
        let glance = match calm {
            true => 0.0,
            false => 0.6 * smooth(ramp(t, 0.12, 0.3)) * ramp(aside.abs(), 1.6, 1.0) * ramp(far(self.at, me), 0.8, 1.4),
        };
        let [yaw, pitch, roll] = self.knock;
        self.yaw = mix(you.yaw + aside * glance, self.look_yaw, turned) + yaw * knocked;
        let down = mix(you.pitch, pitch_to(self.at, me), glance);
        self.pitch = mix(down, self.look_pitch, turned) + pitch * knocked;
        self.roll = roll * (0.1 + 0.2 * smooth(ramp(t, STILL, 0.3))) * (1.0 - smooth(ramp(t, 0.34, 0.74)));
        let push = if calm { 0.0 } else { 6.0 * smooth(ramp(t, HIT, 0.6)) * (1.0 - near) };
        let close = you.fov.min(if calm { CALM_FOV } else { CLOSE_FOV });
        self.fov = mix(you.fov, close, if known { near } else { 0.0 }) + push;
    }
}

/// The plate is on the left of the picture: they stand a little right of the middle. How far to turn
/// the lens for that, `near` from 0 to 1.
pub fn aside(fov: f64, aspect: f64, near: f64) -> f64 {
    (0.16 * (fov.to_radians() / 2.0).tan() * aspect).atan() * ramp(aspect, 0.8, 1.6) * near
}
