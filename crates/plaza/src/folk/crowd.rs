//! Where our robots are: at their day's work, or, while a case battle goes on nearby, beside it. Up to
//! four walk over and stand in a loose half circle on the far side of it, are glad about a gold or red
//! one, clap at the end, walk back and go on exactly where they left off. Every machine does this for
//! itself: only a picture, no message, and nobody is in anybody's way.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::rc::Rc;

use ig_items::Tier;
use ig_sim::{Aabb, Vec3};

use super::day::{Motion, Now};
use super::floor::{Floor, LEVEL};
use crate::battle::beats::{CALL, beat_at, known_at};
use crate::tables::{Habit, Resident, tables};
use crate::view::{flat, round, towards};

/// A battle as it is seen here. `clock`: milliseconds, the one `start` is on; `tiers`: the better one of
/// each round whose reels have begun.
#[derive(Clone, Debug, PartialEq)]
pub struct Show {
    pub id: i64,
    pub at: Vec3,
    pub start: f64,
    pub rounds: u32,
    pub clock: f64,
    pub tiers: Vec<Tier>,
}

/// From here they come, and from farther away if there are not even two.
const NEAR: f64 = 15.0;
const FURTHER: f64 = 22.0;
const LEAST: usize = 2;
const MOST: usize = 4;
/// Metres a second, there and home.
const HURRY: f64 = 2.5;
const HOME: f64 = 1.7;
const TURN: f64 = 5.0;
/// Gold, red and above.
const GLAD: Tier = Tier::Legendary;
const GLAD_SEC: f64 = 2.3;
const CLAP_SEC: f64 = 3.2;
/// Milliseconds: what has been known longer is no surprise any more.
const FRESH: f64 = 700.0;
/// Seconds a second: how a day that was held up gets back to everybody else's.
const CATCH_UP: f64 = 0.12;
/// Seconds somebody stands badly before they move.
const WAY_OFF: f64 = 0.35;
/// Metres round a real person that stay free.
const ELBOW: f64 = 1.0;
/// From the middle to each of the two.
const HALF: f64 = 1.8;
/// Where they stand: radians off the far side, and how far from the middle.
const SPOTS: [(f64, f64); 9] = [
    (0.3, 3.6),
    (-0.35, 3.9),
    (0.95, 3.7),
    (-1.0, 3.5),
    (0.0, 4.6),
    (0.65, 4.7),
    (-0.7, 4.8),
    (1.4, 4.1),
    (-1.45, 4.2),
];

impl Habit {
    /// Can leave what they do. The others look over from where they are.
    fn free(self) -> bool {
        matches!(self, Habit::Sweep | Habit::Stroll | Habit::Tea | Habit::Wall | Habit::Sit)
    }

    /// … and turns round, if there is no way.
    fn stands(self) -> bool {
        matches!(self, Habit::Sweep | Habit::Stroll | Habit::Tea)
    }
}

/// Does somebody at `p` stand before the battle, seen from `eye`?
fn covers(eye: Vec3, mid: Vec3, p: Vec3) -> bool {
    let far = flat(eye, mid);
    if far < 0.5 {
        return false;
    }
    let (x, z) = ((mid[0] - eye[0]) / far, (mid[2] - eye[2]) / far);
    let (px, pz) = (p[0] - eye[0], p[2] - eye[2]);
    let (along, aside) = (px * x + pz * z, (px * z - pz * x).abs());
    along > 0.0 && along < far && aside < 0.5 + (HALF + 0.5) * (along / far)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Go,
    Stand,
    Home,
    /// Back to how it stood.
    Turn,
}

#[derive(Debug)]
struct Errand {
    now: Now,
    show: Show,
    floor: Rc<Floor>,
    /// What it did when it left, and when in its day that was.
    left: Now,
    at: f64,
    habit: Habit,
    way: VecDeque<Vec3>,
    state: State,
    /// Before it does anything.
    wait: f64,
    /// Nobody is glad in the same moment.
    react: f64,
    speed: f64,
    /// For so long it has stood in the way.
    badly: f64,
    /// Rounds it has seen.
    known: u32,
    glad: f64,
    soon: f64,
}

impl Errand {
    fn does(&mut self, motion: Motion) {
        if motion != self.now.motion {
            (self.now.motion, self.now.since) = (motion, 0.0);
        }
    }

    fn home(&mut self, wait: f64) {
        (self.state, self.wait) = (State::Home, wait);
        self.way = if flat(self.now.feet, self.left.feet) < 0.05 {
            VecDeque::new()
        } else {
            self.floor.way(self.now.feet, self.left.feet).unwrap_or_else(|| [self.left.feet].into())
        };
    }

    fn turn(&mut self, to: f64, dt: f64) {
        let by = round(to - self.now.yaw);
        let step = by.abs().min(TURN * dt).min(by.abs() * (1.0 - (-9.0 * dt).exp()) + 0.4 * dt);
        self.now.yaw = round(self.now.yaw + step.copysign(by));
    }

    /// Along its way, round whoever stands in it.
    fn walk(&mut self, dt: f64, pace: f64, people: &[Vec3]) {
        let at = self.now.feet;
        if self.way.len() > 1 && flat(at, self.way[0]) < 0.35 && self.floor.line(at, self.way[1]) {
            self.way.pop_front();
        }
        let to = self.way[0];
        let far = flat(at, to);
        let (x, z) = if far > 1e-6 { ((to[0] - at[0]) / far, (to[2] - at[2]) / far) } else { (0.0, 0.0) };
        self.turn(towards(at, to), dt);
        // Slower while it still turns, and before the end.
        let off = if far > 0.1 { round(towards(at, to) - self.now.yaw).abs() } else { 0.0 };
        let end = if self.way.len() == 1 { (0.15 + far / 0.7).min(1.0) } else { 1.0 };
        let want = pace * (1.0 - off / 1.2).max(0.15) * end;
        self.speed += (want - self.speed) * (1.0 - (-7.0 * dt).exp());
        let step = far.min(self.speed * dt);
        let (mut dx, mut dz) = (x * step, z * step);
        for p in people {
            let d = flat(*p, at);
            if !(1e-3..ELBOW).contains(&d) || flat(*p, self.show.at) < HALF + 0.6 {
                continue;
            }
            let (ax, az) = ((at[0] - p[0]) / d, (at[2] - p[2]) / d);
            let side = if ax * z - az * x >= 0.0 { 1.0 } else { -1.0 };
            let push = (1.0 - d / ELBOW) * 2.4 * dt;
            dx += (ax + side * z) * push;
            dz += (az - side * x) * push;
        }
        let next = [at[0] + dx, at[1], at[2] + dz];
        let may = self.floor.free(next) || !self.floor.free(at);
        let now = if may { next } else { [at[0] + x * step, at[1], at[2] + z * step] };
        self.now.feet = now;
        if flat(now, to) < 0.02 {
            self.way.pop_front();
        } else if self.floor.free(now) && self.floor.free(to) && !self.floor.line(now, to) {
            // It was pushed off.
            let way = self.way.back().and_then(|end| self.floor.way(now, *end));
            self.way = way.unwrap_or_else(|| std::mem::take(&mut self.way));
        }
    }
}

#[derive(Debug, Default)]
pub struct Crowd {
    /// Seconds each one's day is behind.
    late: Vec<f64>,
    errands: BTreeMap<usize, Errand>,
    /// The battles somebody has been asked to.
    known: HashSet<i64>,
    shows: Vec<Show>,
}

impl Crowd {
    fn all() -> &'static [Resident] {
        &tables().places.residents
    }

    /// Of everybody's day. `sec`: the clock everybody shares.
    fn day(&self, i: usize, sec: f64) -> Now {
        Crowd::all()[i].day.at(sec - self.late.get(i).copied().unwrap_or(0.0))
    }

    pub fn at(&self, i: usize, sec: f64) -> Now {
        self.errands.get(&i).map_or_else(|| self.day(i, sec), |e| e.now)
    }

    /// A battle it looks at.
    pub fn sees(&self, i: usize, feet: Vec3) -> Option<Vec3> {
        if let Some(e) = self.errands.get(&i) {
            return matches!(e.state, State::Go | State::Stand).then_some(e.show.at);
        }
        if Crowd::all()[i].habit == Habit::Dance {
            return None;
        }
        self.shows.iter().find(|s| flat(s.at, feet) < NEAR).map(|s| s.at)
    }

    /// Once a frame, before anybody asks where they are. `eye`: the camera; `people`: everybody's feet as
    /// they are drawn, ours too.
    pub fn step(&mut self, dt: f64, sec: f64, shows: &[Show], eye: Vec3, people: &[Vec3], boxes: &[Aabb]) {
        self.late.resize(Crowd::all().len(), 0.0);
        self.shows.clear();
        self.shows.extend_from_slice(shows);
        for (i, late) in self.late.iter_mut().enumerate() {
            if !self.errands.contains_key(&i) {
                *late = (*late - CATCH_UP * dt).max(0.0);
            }
        }
        for s in shows {
            if self.known.insert(s.id) && s.clock < known_at(s.start, s.rounds - 1) {
                self.invite(s, sec, eye, people, boxes);
            }
        }
        if self.errands.is_empty() {
            if shows.is_empty() {
                self.known.clear();
            }
            return;
        }
        let dt = dt.min(0.1);
        for (i, mut e) in std::mem::take(&mut self.errands) {
            match shows.iter().find(|s| s.id == e.show.id) {
                Some(now) => e.show.clone_from(now),
                // (They still clap when it is gone.)
                None => e.show.clock += dt * 1000.0,
            }
            if self.go(i, &mut e, dt, eye, people) {
                self.errands.insert(i, e);
            } else {
                self.late[i] = (sec - e.at).max(0.0);
            }
        }
    }

    fn invite(&mut self, show: &Show, sec: f64, eye: Vec3, people: &[Vec3], boxes: &[Aabb]) {
        let mut near: Vec<(usize, Habit, Now, f64)> = Vec::new();
        for (i, r) in Crowd::all().iter().enumerate() {
            if !r.habit.free() || self.errands.contains_key(&i) {
                continue;
            }
            let now = self.day(i, sec);
            let far = flat(now.feet, show.at);
            if far < FURTHER && (now.feet[1] - show.at[1]).abs() <= LEVEL {
                near.push((i, r.habit, now, far));
            }
        }
        if near.is_empty() {
            return;
        }
        near.sort_by(|a, b| a.3.total_cmp(&b.3));
        let floor = Rc::new(Floor::new(show.at, boxes));
        let left = (known_at(show.start, show.rounds - 1) - show.clock) / 1000.0;
        let mut come = 0;
        for (i, habit, now, far) in near {
            if far > if come < LEAST { FURTHER } else { NEAR } || come == MOST {
                break;
            }
            let way = self.spot(show, &floor, now.feet, eye, people).and_then(|to| floor.way(now.feet, to));
            let wait = 0.15 + come as f64 * 0.22;
            let long = |way: &VecDeque<Vec3>| {
                let from = std::iter::once(&now.feet).chain(way);
                from.zip(way).map(|(a, b)| flat(*a, *b)).sum::<f64>()
            };
            let way = way.filter(|w| long(w) / HURRY + wait < left + 0.6);
            if way.is_none() && (!habit.stands() || far > NEAR || far < 3.0 || covers(eye, show.at, now.feet)) {
                continue;
            }
            let there = way.is_some();
            let errand = Errand {
                now,
                show: show.clone(),
                floor: floor.clone(),
                left: now,
                at: sec - self.late[i],
                habit,
                way: way.unwrap_or_default(),
                state: if there { State::Go } else { State::Stand },
                wait,
                react: 0.08 + ((i * 7) % 5) as f64 * 0.06,
                speed: 0.0,
                badly: 0.0,
                known: beat_at(show.start, show.rounds, show.clock).known,
                glad: 0.0,
                soon: 0.0,
            };
            self.errands.insert(i, errand);
            come += usize::from(there);
        }
    }

    /// A free place for one more, near where it comes from: on the far side, nobody close, no wall between.
    fn spot(&self, show: &Show, floor: &Floor, from: Vec3, eye: Vec3, people: &[Vec3]) -> Option<Vec3> {
        let at = show.at;
        // From the lens on.
        let far = towards(at, eye);
        let others = self.errands.values().filter(|e| e.show.id == show.id && e.left.feet != from);
        let taken: Vec<Vec3> = others.map(|e| e.way.back().copied().unwrap_or(e.now.feet)).collect();
        let spots = SPOTS.iter().enumerate().filter_map(|(n, (off, r))| {
            let p = [at[0] + (far + off).sin() * r, at[1], at[2] + (far + off).cos() * r];
            let close = |list: &[Vec3], by: f64| list.iter().any(|o| flat(*o, p) < by);
            let good = floor.free(p) && !covers(eye, at, p) && !close(&taken, 1.25) && !close(people, ELBOW + 0.4);
            good.then(|| (p, flat(from, p) + n as f64 * 0.8))
        });
        spots.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(p, _)| p)
    }

    /// False: it is back at its day.
    fn go(&self, i: usize, e: &mut Errand, dt: f64, eye: Vec3, people: &[Vec3]) -> bool {
        let Show { start, rounds, clock, at, .. } = e.show;
        let last = known_at(start, rounds - 1);
        let beat = beat_at(start, rounds, clock);
        let gone = !self.shows.iter().any(|s| s.id == e.show.id);
        let over = clock > last + CALL + CLAP_SEC * 1000.0 || gone && !beat.called;
        let moves = tables().watching[e.habit as usize];
        e.now.since += dt;
        if over && matches!(e.state, State::Go | State::Stand) {
            e.home(0.1 + (i % 4) as f64 * 0.4);
        }
        let middle = towards(e.now.feet, at);
        if e.wait > 0.0 {
            e.wait -= dt;
            e.speed = 0.0;
            if e.state == State::Go && e.habit.stands() {
                e.turn(middle, dt);
            }
            return true;
        }
        if !e.way.is_empty() {
            e.does(moves.go);
            e.walk(dt, if e.state == State::Go { HURRY } else { HOME }, people);
            return true;
        }
        if e.state == State::Home {
            e.state = State::Turn;
            e.now.feet = e.left.feet;
        }
        if e.state == State::Turn {
            e.does(moves.go);
            e.turn(e.left.yaw, dt);
            return round(e.now.yaw - e.left.yaw).abs() > 0.001;
        }
        e.state = State::Stand;
        e.turn(middle, dt);

        // In somebody's way, or between a lens and the two: another place.
        let feet = e.now.feet;
        let badly = covers(eye, at, feet) || people.iter().any(|p| flat(*p, feet) < ELBOW);
        e.badly = if badly { e.badly + dt } else { 0.0 };
        if e.badly > WAY_OFF {
            e.badly = 0.0;
            let way = self.spot(&e.show, &e.floor, feet, eye, people).and_then(|to| e.floor.way(feet, to));
            match way {
                Some(way) => (e.way, e.state) = (way, State::Go),
                None => e.home(0.0),
            }
            return true;
        }
        if beat.known > e.known {
            e.known = beat.known;
            let tier = e.show.tiers.get(beat.known as usize - 1);
            if tier.is_some_and(|t| *t >= GLAD) && clock - known_at(start, beat.known - 1) < FRESH {
                (e.soon, e.glad) = (e.react, GLAD_SEC);
            }
        }
        if e.soon > 0.0 {
            e.soon -= dt;
        } else if e.glad > 0.0 {
            e.glad -= dt;
            e.does(moves.glad);
            return true;
        }
        let claps = beat.called && clock > last + CALL + e.react * 1000.0;
        e.does(if claps { moves.clap } else { moves.stand });
        true
    }
}
