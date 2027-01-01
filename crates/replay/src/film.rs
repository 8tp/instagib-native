//! Plays a stretch of the recording: where everybody is at each moment, what happens in it, and where
//! the lens is. `ReplayPlayer` of `replay.ts`, without bodies, beams and sounds: whoever shows the film
//! makes those from [`Film::cast`] and what [`Film::step`] says.

use ig_sim::constants::EYE_HEIGHT;
use ig_sim::doors::{DoorWay, between as through};
use ig_sim::{Aabb, Vec3};

use crate::Actor;
use crate::camera::{MARGIN, Outside, room, shoulder_view, victim_view};
use crate::pick::{Streaks, TOGETHER};
use crate::program::Program;
use crate::recorder::{Clip, Kill, Pose, Shot, Tape, Taunt, Timed};
use crate::vec::{add, along, between, far, mix, share, smooth, sub, turn, up};

/// The pieces of whoever fell are gone from the air this long after.
const BURST: f64 = 0.44;
/// Nobody but the star may stand this close to a lens outside.
const LENS_CLEAR: f64 = 1.5;
/// The poses are curves through thirty points a second: this only takes off the last edges.
const EYE_AT: f64 = 34.0;
const EYE_LOOK: f64 = 40.0;
/// Around each of the star's shots the view eases onto the line the shot took, so that the crosshair
/// is on the target as the rail leaves the gun. Seconds of the match either side.
const AIM_LOCK: f64 = 0.16;
/// Whoever will be hit glides onto the spot they were hit at over this long.
const HIT_ALIGN: f64 = 0.35;
/// Past the last recorded frame everybody comes to a stop in about this long.
const COAST: f64 = 0.14;

/// Where the picture is taken from. Angles in radians, the field of view in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lens {
    pub at: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    /// None: the viewer's own.
    pub fov: Option<f64>,
}

/// Somebody in the film, as of now.
#[derive(Clone, Copy, Debug)]
pub struct Member<K> {
    pub who: K,
    pub pose: Pose,
    /// Too close to the lens, or the star while we are in their eyes.
    pub hidden: bool,
    was: Option<bool>,
    /// Killed in the clip, and the recording does not know it yet.
    dead: bool,
}

/// What happened in this frame, in its order.
#[derive(Clone, Debug)]
pub enum Happened<K> {
    Back(K),
    Taunt(K),
    /// `lethal`: it killed somebody, and that is what is heard.
    Shot {
        by: K,
        from: Vec3,
        to: Vec3,
        lethal: bool,
    },
    /// `at`: the victim's feet. `chain`: the star's kills in a row, 1 for everybody else.
    Kill {
        kill: Kill<K>,
        at: Vec3,
        chain: u32,
    },
}

/// Which view the cut goes to. It is left out when the walls leave no room for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Victim,
    Shoulder,
}

/// The world the film is in.
#[derive(Clone, Copy)]
pub struct Set<'a> {
    pub boxes: &'a [Aabb],
    pub doors: &'a [DoorWay],
    pub calm: bool,
}

struct Aim {
    t: f64,
    yaw: f64,
    pitch: f64,
}

struct Fix<K> {
    who: K,
    t: f64,
    by: Vec3,
}

pub struct Film<K> {
    pub star: K,
    pub cast: Vec<Member<K>>,
    pub lens: Lens,
    /// Everybody's kills since their last death.
    pub streaks: Streaks<K>,
    program: Program,
    kills: Vec<Kill<K>>,
    shots: Vec<Shot<K>>,
    taunts: Vec<Taunt<K>>,
    next: [usize; 3],
    view: Option<Outside>,
    /// Seconds since the cut.
    drift: f64,
    fixes: Vec<Fix<K>>,
    aims: Vec<Aim>,
    last_kill: f64,
    last_shot: f64,
    /// How far we are put back onto the star's clock.
    shift: f64,
    t: f64,
    wall: f64,
    /// Seconds of the match in one of ours.
    rate: f64,
    burst: f64,
    speed: f64,
    /// The star over the ground.
    going: [f64; 2],
    was_at: Option<Vec3>,
    /// The whole match once more: it can be stopped, and stays at its end.
    whole: bool,
    pub paused: bool,
    jumped: bool,
    done: bool,
}

fn first_from<T: Timed>(list: &[T], t: f64) -> usize {
    list.partition_point(|e| e.t() < t)
}

/// Between two frames. Across a death or a return, where the body is put somewhere else while nobody
/// sees it, nobody slides from one spot to the other.
fn blend(a: Option<&Pose>, b: Option<&Pose>, k: f64, doors: &[DoorWay]) -> Pose {
    let (Some(a), Some(b)) = (a, b) else { return b.or(a).copied().unwrap_or_default() };
    let visible = if k < 0.5 { a.visible } else { b.visible };
    if a.visible != b.visible {
        return Pose { visible, ..if a.visible { *a } else { *b } };
    }
    let pitch = mix(a.pitch, b.pitch, k);
    // In one doorway, out of the other.
    if let Some((at, yaw)) = through(doors, (a.at, a.yaw), (b.at, b.yaw), k) {
        return Pose { at, yaw, pitch, visible: b.visible };
    }
    Pose { at: between(a.at, b.at, k), yaw: a.yaw + turn(a.yaw, b.yaw) * k, pitch, visible }
}

/// A curve through four frames, of which the middle two are played: eyes glide on it instead of changing
/// their speed thirty times a second.
fn curve(p: [Option<&Pose>; 4], k: f64, doors: &[DoorWay]) -> Pose {
    let straight = || blend(p[1], p[2], k, doors);
    let [Some(a), Some(b), Some(c), Some(d)] = p else { return straight() };
    let all = [a, b, c, d];
    let jump = |w: &[&Pose]| sub(w[1].at, w[0].at).iter().map(|x| x.abs()).sum::<f64>() > 6.0;
    if all.iter().any(|p| !p.visible) || all.windows(2).any(jump) {
        return straight();
    }
    let cubic = |a: f64, b: f64, c: f64, d: f64| {
        0.5 * (2.0 * b
            + (-a + c) * k
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * k * k
            + (-a + 3.0 * b - 3.0 * c + d) * k * k * k)
    };
    let yaw = |p: &Pose| b.yaw + turn(b.yaw, p.yaw);
    Pose {
        at: std::array::from_fn(|i| cubic(a.at[i], b.at[i], c.at[i], d.at[i])),
        yaw: cubic(yaw(a), b.yaw, yaw(c), yaw(d)),
        pitch: cubic(a.pitch, b.pitch, c.pitch, d.pitch),
        visible: true,
    }
}

impl<K: Actor> Film<K> {
    /// `program` is asked for once it is known whether there is a view from outside.
    pub fn new(
        clip: &Clip<K>,
        tape: &Tape<K>,
        set: Set,
        side: Option<Side>,
        program: impl FnOnce(bool) -> Program,
    ) -> Film<K> {
        // Seen through somebody else's eyes, we go back onto their clock.
        let shift = if clip.star == tape.me { 0.0 } else { tape.lag };
        let (mut kills, mut shots) = (tape.kills.clone(), tape.shots.clone());
        if shift > 0.0 {
            kills.iter_mut().filter(|k| k.killer == tape.me).for_each(|k| k.t += shift);
            shots.iter_mut().filter(|s| s.by == tape.me).for_each(|s| s.t += shift);
            kills.sort_by(|a, b| a.t.total_cmp(&b.t));
            shots.sort_by(|a, b| a.t.total_cmp(&b.t));
        }
        let mut film = Film {
            star: clip.star,
            cast: Vec::new(),
            lens: Lens::default(),
            streaks: Streaks::default(),
            program: Program::plain(clip.from, clip.to.max(clip.from + 0.01)),
            kills,
            shots,
            taunts: tape.taunts.clone(),
            next: [0; 3],
            view: None,
            drift: 0.0,
            fixes: Vec::new(),
            aims: Vec::new(),
            last_kill: clip.kills.last().map_or(f64::INFINITY, |k| k.t),
            last_shot: f64::NEG_INFINITY,
            shift,
            t: clip.from,
            wall: 0.0,
            rate: 1.0,
            burst: 0.0,
            speed: 1.0,
            going: [0.0; 2],
            was_at: None,
            whole: false,
            paused: false,
            jumped: false,
            done: false,
        };
        film.fixes = clip.kills.iter().filter_map(|k| film.fix(k, tape, set)).collect();
        if let (Some(side), Some(last)) = (side, clip.kills.last()) {
            let from = film.pose_at(clip.star, last.t, tape, set);
            let to = last.hit.or_else(|| Some(film.pose_at(last.victim, last.t - 1e-3, tape, set)?.at));
            film.view = from.zip(to).and_then(|(from, to)| match side {
                Side::Victim => victim_view(set.boxes, from.at, to),
                Side::Shoulder => shoulder_view(set.boxes, from.at, to),
            });
        }
        film.program = program(film.view.is_some());
        film.t = film.program.from;
        film.gather(clip, tape);
        film.aims = film.shots_of_star(tape, set);
        film.seek_to(film.t);
        if let Some(star) = film.pose_at(film.star, film.t, tape, set) {
            film.in_eyes(star, 0.0, true);
        }
        film.jumped = false;
        film
    }

    /// Somebody's match from its beginning to its end, to be stopped and wound at will.
    pub fn whole(star: K, tape: &Tape<K>, set: Set) -> Option<Film<K>> {
        let (from, to) = (tape.frames.first()?.t, tape.frames.last()?.t);
        let clip = Clip { star, from, to, kills: Vec::new() };
        let mut film = Film::new(&clip, tape, set, None, |_| Program::plain(from, to.max(from + 0.01)));
        film.whole = true;
        Some(film)
    }

    /// Where the recording is wrong about somebody who is about to be hit.
    fn fix(&self, k: &Kill<K>, tape: &Tape<K>, set: Set) -> Option<Fix<K>> {
        let at = self.pose_at(k.victim, k.t - 1e-3, tape, set).filter(|p| p.visible)?;
        let by = sub(k.hit?, at.at);
        (far(k.hit?, at.at) < 5.0).then_some(Fix { who: k.victim, t: k.t, by })
    }

    /// Only who is to be seen in it, or has to do with its kills.
    fn gather(&mut self, clip: &Clip<K>, tape: &Tape<K>) {
        let (from, to) = (self.program.from, self.program.to);
        let seen = tape.frames.iter().filter(|f| f.t >= from && f.t <= to);
        let seen = seen.flat_map(|f| f.poses.iter().filter(|(_, p)| p.visible).map(|(who, _)| *who));
        let mut all: Vec<K> = seen.chain(clip.kills.iter().flat_map(|k| [k.killer, k.victim])).collect();
        all.push(self.star);
        all.sort();
        all.dedup();
        let member = |who| Member { who, pose: Pose::default(), hidden: who == self.star, was: None, dead: false };
        self.cast = all.into_iter().map(member).collect();
    }

    /// The look that lands each of the star's shots.
    fn shots_of_star(&self, tape: &Tape<K>, set: Set) -> Vec<Aim> {
        let near = |t: f64| t >= self.program.from - AIM_LOCK && t <= self.program.to + AIM_LOCK;
        let theirs = self.shots.iter().filter(|s| s.by == self.star && near(s.t));
        let aim = |s: &Shot<K>| {
            let p = self.pose_at(self.star, s.t, tape, set).filter(|p| p.visible)?;
            let [dx, dy, dz] = sub(s.to, up(p.at, EYE_HEIGHT));
            let flat = dx.hypot(dz);
            // From so near the angle means nothing.
            (flat + dy.abs() >= 0.5).then(|| Aim { t: s.t, yaw: (-dx).atan2(-dz), pitch: dy.atan2(flat) })
        };
        theirs.filter_map(aim).collect()
    }

    fn seek_to(&mut self, t: f64) {
        self.next = [first_from(&self.taunts, t), first_from(&self.shots, t), first_from(&self.kills, t)];
        self.streaks.clear();
        for k in &self.kills[..self.next[2]] {
            self.streaks.kill(k.killer, k.victim);
        }
        self.last_shot = f64::NEG_INFINITY;
        self.was_at = None;
        self.cast.iter_mut().for_each(|m| (m.was, m.dead) = (None, false));
        self.jumped = true;
    }

    /// Of a whole match: to this second of it.
    pub fn seek(&mut self, t: f64) {
        self.t = t.clamp(self.program.from, self.program.to);
        self.wall = self.t - self.program.from;
        self.seek_to(self.t);
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = if speed > 0.0 { speed } else { 1.0 };
    }

    /// The moment of the match that is shown, and the stretch it lies in.
    pub fn now(&self) -> f64 {
        self.t
    }

    pub fn span(&self) -> (f64, f64) {
        (self.program.from, self.program.to)
    }

    /// Of a whole match: nothing comes any more.
    pub fn at_end(&self) -> bool {
        self.t >= self.program.to - 1e-4
    }

    /// Seconds, slow motion and the last still picture included.
    pub fn total(&self) -> f64 {
        self.program.total
    }

    pub fn remaining(&self) -> f64 {
        (self.program.total - self.wall).max(0.0)
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// The picture has left the star's eyes; their gun and crosshair go, too.
    pub fn outside(&self) -> bool {
        self.view.is_some() && self.program.cut.is_some_and(|cut| self.t >= cut)
    }

    /// It stands still on its last picture.
    pub fn frozen(&self) -> bool {
        !self.whole && self.wall >= self.program.moving
    }

    pub fn slow(&self) -> bool {
        self.rate < 0.7
    }

    /// How much of the match goes by in one of our seconds.
    pub fn rate(&self) -> f64 {
        match self.paused || self.frozen() {
            true => 0.0,
            false => self.rate,
        }
    }

    /// How fast beams and bursts run. From the last kill on they slow down and never come to an end, so
    /// that the pieces are still in the air in the last picture.
    pub fn effects(&self) -> f64 {
        if self.whole {
            return self.rate();
        }
        if self.t >= self.last_kill {
            return 0.7 * (1.0 - self.burst / BURST).max(0.0);
        }
        if self.rate >= 0.99 { 1.0 } else { self.rate.clamp(0.6, 1.0) }
    }

    /// Seconds of the match since the star's last shot.
    pub fn since_shot(&self) -> f64 {
        self.t - self.last_shot
    }

    /// The star over the ground, in metres a second.
    pub fn speed(&self) -> f64 {
        self.going[0].hypot(self.going[1])
    }

    pub fn member(&self, who: K) -> Option<&Member<K>> {
        self.cast.iter().find(|m| m.who == who)
    }

    /// One frame on.
    pub fn step(&mut self, dt: f64, tape: &Tape<K>, set: Set, out: &mut Vec<Happened<K>>) {
        if self.done {
            return;
        }
        let stands = self.paused || self.frozen() || self.jumped;
        if !self.paused {
            self.wall += dt * self.speed;
        }
        if self.whole {
            self.wall = self.wall.min(self.program.moving);
            self.paused |= self.wall >= self.program.moving;
        } else if self.wall >= self.program.total {
            self.done = true;
            return;
        }
        // Worked out from the seconds that have gone by it may come out a hair before the moment that was
        // sought, and nothing in here goes backwards.
        let next = self.program.at(self.wall).max(self.t);
        if dt > 1e-5 {
            self.rate = ((next - self.t) / dt).max(0.0);
        }
        self.t = next;
        if self.t >= self.last_kill {
            self.burst += dt * self.effects();
        }
        self.pose_all(tape, set, !stands, out);
        if dt > 1e-4 {
            self.measure(dt, !stands);
        }
        self.happen(out);
        let star = self.member(self.star).map(|m| m.pose).unwrap_or_default();
        let star = self.aim_locked(star, tape, set);
        let outside = self.outside();
        match self.view.filter(|_| outside) {
            Some(view) => self.stand_outside(view, star, dt, set),
            None => self.in_eyes(star, dt, self.jumped),
        }
        let lens = self.lens.at;
        for m in &mut self.cast {
            if m.who == self.star {
                (m.hidden, m.pose) = (!outside, star);
            } else {
                let d = sub(m.pose.at, lens);
                m.hidden = outside && d[0].hypot(d[2]) < LENS_CLEAR && d[1] < 0.4 && d[1] > -2.6;
            }
        }
        self.jumped = false;
    }

    fn pose_all(&mut self, tape: &Tape<K>, set: Set, live: bool, out: &mut Vec<Happened<K>>) {
        // Whoever falls in this frame falls in this frame, even if nothing was recorded after it.
        let fallen = self.next[2]..first_from(&self.kills, self.t.next_up()).max(self.next[2]);
        for k in &self.kills[fallen.clone()] {
            if let Some(m) = self.cast.iter_mut().find(|m| m.who == k.victim) {
                m.dead = true;
            }
        }
        // The news and the bodies run on different clocks.
        let soon = first_from(&self.kills, self.t + 0.15);
        for i in 0..self.cast.len() {
            let Member { who, was, dead, .. } = self.cast[i];
            let mut pose = self.smooth_pose(who, tape, set);
            let falls = || self.kills[fallen.end..soon.max(fallen.end)].iter().any(|k| k.victim == who);
            if dead && pose.visible {
                pose.visible = false;
            } else if dead {
                self.cast[i].dead = false;
            } else if !self.whole && !pose.visible && was == Some(true) && falls() {
                pose.visible = true;
            }
            if live && was == Some(false) && pose.visible {
                out.push(Happened::Back(who));
            }
            (self.cast[i].pose, self.cast[i].was) = (pose, Some(pose.visible));
        }
    }

    /// How fast the star goes, for the gun in their hands.
    fn measure(&mut self, dt: f64, live: bool) {
        let Some(at) = self.member(self.star).map(|m| m.pose.at) else { return };
        let was = self.was_at.replace(at).map(|was| sub(at, was));
        match was.filter(|d| live && d[0].hypot(d[2]) < 4.0) {
            Some(d) => {
                let (k, rate) = (share(14.0, dt), self.rate.max(0.05));
                self.going = [0, 1].map(|i| mix(self.going[i], d[i * 2] / (dt * rate), k));
            }
            None if !live => self.going = [0.0; 2],
            None => {}
        }
    }

    fn happen(&mut self, out: &mut Vec<Happened<K>>) {
        let seen = |cast: &[Member<K>], who: K| cast.iter().any(|m| m.who == who && m.pose.visible);
        while let Some(taunt) = self.taunts.get(self.next[0]).filter(|e| e.t <= self.t) {
            self.next[0] += 1;
            if seen(&self.cast, taunt.by) {
                out.push(Happened::Taunt(taunt.by));
            }
        }
        while let Some(Shot { t, by, from, to }) = self.shots.get(self.next[1]).copied().filter(|e| e.t <= self.t) {
            self.next[1] += 1;
            if by == self.star {
                self.last_shot = t;
            }
            let near = self.kills[first_from(&self.kills, t - 0.12)..].iter().take_while(|k| k.t - t < 0.12);
            let lethal = near.into_iter().any(|k| k.killer == by && (k.t - t).abs() < 0.12);
            out.push(Happened::Shot { by, from, to, lethal });
        }
        while let Some(kill) = self.kills.get(self.next[2]).filter(|e| e.t <= self.t) {
            let chain = if kill.killer == self.star { self.chain(self.next[2]) } else { 1 };
            self.next[2] += 1;
            self.streaks.kill(kill.killer, kill.victim);
            if let Some(at) = self.cast.iter().find(|m| m.who == kill.victim).map(|m| m.pose.at) {
                out.push(Happened::Kill { kill: kill.clone(), at, chain });
            }
        }
    }

    /// How many of their kills lead up to this one without a pause.
    fn chain(&self, i: usize) -> u32 {
        let (mut chain, mut last) = (1, self.kills[i].t);
        for k in self.kills[..i].iter().rev() {
            if last - k.t > TOGETHER {
                break;
            }
            if k.killer == self.kills[i].killer {
                (chain, last) = (chain + 1, k.t);
            }
        }
        chain
    }

    /// The lens outside drifts slowly from the cut to the last frame, then stands.
    fn stand_outside(&mut self, view: Outside, star: Pose, dt: f64, set: Set) {
        if !self.frozen() {
            self.drift += dt;
        }
        let u = if set.calm { 0.0 } else { (self.drift / 1.2).min(1.0) };
        let mut at = between(view.from, view.to, u * (2.0 - u));
        // Over the shoulder it goes where they go: they are mid-jump, often as not.
        if let Some(rides) = view.rides {
            let (head, off) = (up(star.at, EYE_HEIGHT - 0.05), sub(at, rides));
            let long = far(at, rides);
            at = along(head, off, room(set.boxes, head, off, long, MARGIN) / long.max(1e-3));
        }
        let [dx, dy, dz] = sub(view.look, at);
        self.lens = Lens { at, yaw: (-dx).atan2(-dz), pitch: dy.atan2(dx.hypot(dz)), fov: Some(view.fov) };
    }

    fn in_eyes(&mut self, star: Pose, dt: f64, at_once: bool) {
        let eye = up(star.at, EYE_HEIGHT);
        let old = self.lens;
        // Further than anybody moves in a frame: they came back, or took a door.
        if at_once || far(eye, old.at) > 4.0 {
            self.lens = Lens { at: eye, yaw: star.yaw, pitch: star.pitch, fov: None };
            return;
        }
        let (at, look) = (share(EYE_AT, dt), share(EYE_LOOK, dt));
        self.lens = Lens {
            at: between(old.at, eye, at),
            yaw: old.yaw + turn(old.yaw, star.yaw) * look,
            pitch: mix(old.pitch, star.pitch, look),
            fov: None,
        };
    }

    fn aim_locked(&self, mut pose: Pose, tape: &Tape<K>, set: Set) -> Pose {
        let off = |a: &Aim| (self.t - a.t).abs();
        let Some(aim) = self.aims.iter().min_by(|a, b| off(a).total_cmp(&off(b))).filter(|a| off(a) < AIM_LOCK) else {
            return pose;
        };
        // With a door in between, the shot was lined up in another room.
        let there = self.pose_at(self.star, aim.t, tape, set);
        if there.is_some_and(|p| far(p.at, pose.at) > 6.0) {
            return pose;
        }
        let w = smooth(1.0 - off(aim) / AIM_LOCK);
        pose.yaw += turn(pose.yaw, aim.yaw) * w;
        pose.pitch = mix(pose.pitch, aim.pitch, w);
        pose
    }

    fn smooth_pose(&self, who: K, tape: &Tape<K>, set: Set) -> Pose {
        let frames = &tape.frames;
        let t = if who == tape.me { self.t - self.shift } else { self.t };
        let i = frames.partition_point(|f| f.t <= t).saturating_sub(1);
        let at = |i: usize| frames.get(i.min(frames.len().saturating_sub(1)));
        let (Some(f0), Some(f1)) = (at(i), at(i + 1)) else { return Pose::default() };
        let span = f1.t - f0.t;
        let k = if span > 1e-6 { ((t - f0.t) / span).clamp(0.0, 1.0) } else { 0.0 };
        let of = |i: usize| at(i).and_then(|f| f.of(who));
        let mut pose = curve([of(i.saturating_sub(1)), of(i), of(i + 1), of(i + 2)], k, set.doors);
        // Past the end of the recording.
        if !self.whole && t > f1.t && i > 0 {
            let dt = f0.t - frames[i - 1].t;
            if let (Some(a), Some(b)) = (of(i - 1), of(i))
                && a.visible
                && b.visible
                && dt > 1e-3
            {
                let d = sub(b.at, a.at);
                if d.iter().map(|x| x.abs()).sum::<f64>() < 3.0 {
                    pose.at = along(pose.at, d, COAST * (1.0 - (-(t - f0.t) / COAST).exp()) / dt);
                }
            }
        }
        for f in self.fixes.iter().filter(|f| f.who == who && self.t >= f.t - HIT_ALIGN && self.t <= f.t + 0.3) {
            let w = smooth(((self.t - f.t + HIT_ALIGN) / HIT_ALIGN).min(1.0));
            pose.at = add(pose.at, f.by.map(|x| x * w));
        }
        pose
    }

    /// Somebody at any moment of the match.
    fn pose_at(&self, who: K, t: f64, tape: &Tape<K>, set: Set) -> Option<Pose> {
        let frames = &tape.frames;
        let t = if who == tape.me { t - self.shift } else { t };
        let i = first_from(frames, t).clamp(1, frames.len().max(2) - 1);
        let f1 = frames.get(i).or(frames.last())?;
        let f0 = &frames[i - 1];
        let span = f1.t - f0.t;
        let k = if span > 1e-6 { ((t - f0.t) / span).clamp(0.0, 1.0) } else { 0.0 };
        Some(blend(f0.of(who), f1.of(who), k, set.doors))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorder::Recorder;

    /// A whole match is wound to and fro while it stands still and while it runs, at times that no
    /// number of the computer is exactly.
    #[test]
    fn a_match_can_be_wound_to_any_moment() {
        let mut r = Recorder::new(0u8);
        r.keep_all = true;
        for i in 1..3600 {
            let x = f64::from(i) * 0.01;
            let pose = |x| Pose { at: [x, 0.0, 0.0], visible: true, ..Pose::default() };
            r.tick(1.0 / 60.0, |poses| poses.extend([(0, pose(0.0)), (1, pose(x))]));
            if i % 37 == 0 {
                r.shot(0, [0.0; 3], [x, 1.0, 0.0], 0.0);
                let kill = Kill {
                    t: 0.0,
                    killer: 0,
                    victim: 1,
                    headshot: false,
                    server: None,
                    hit: None,
                    shot: None,
                    streak_ended: 0,
                    last: false,
                    hill: None,
                };
                r.kill(kill, 0.0);
            }
        }
        let set = Set { boxes: &[], doors: &[], calm: false };
        let mut film = Film::whole(0, &r.tape, set).unwrap();
        let (from, to) = film.span();
        let mut out = Vec::new();
        for paused in [true, false] {
            film.paused = paused;
            for k in &r.tape.kills {
                for t in [k.t.next_down(), k.t, k.t.next_up(), k.t + 0.1] {
                    film.seek(t);
                    for dt in [0.0, 1.0 / 240.0] {
                        film.step(dt, &r.tape, set, &mut out);
                    }
                    assert!(film.now() >= t.clamp(from, to) && film.now() < t + 0.01, "{} {t}", film.now());
                }
            }
        }
    }
}
