//! Our own arms, holding the gun in front of us (`gun/hands/index.ts` and `rig.ts` of the web game).

use super::fingers::{ACROSS, ARM, Arms, Grip, HAND, fingers, mixed, side, squeeze};
use crate::math::{
    Mat4, Quat, STILL, V3, both, cross, dot, eased, long, minus, plus, slerp, smooth, to_axes, turn_of, turned, unit,
};
use crate::moments::clips::{Carry, Hand, slap_lift};
use crate::moments::tables;
use crate::robot::fingers::size_of;

/// Arms are drawn at the size that fits the gun in first person, the sleeves slimmer than that, so
/// they never hide the hands.
const SIZE: f32 = 1.28;
const SLEEVE: f32 = 0.7;
/// Below this slope, less the thickness of a shoulder, nothing is on screen at any field of view.
const HIDDEN: f32 = 2.2;
const SHOULDER: f32 = 0.22;
/// Shoulders, and where the elbows go, in the camera's space; left and right.
const SHOULDERS: [V3; 2] = [[-0.14, -0.66, -0.3], [0.42, -0.42, 0.12]];
const ELBOWS: [V3; 2] = [[-0.35, -1.0, 0.1], [0.8, -0.6, 0.0]];
const ELBOWS_UP: [V3; 2] = [[-0.3, -1.0, 0.4], [0.35, -1.0, 0.35]];
/// A wrist follows the gun a moment later, by at most this angle, or its fingers would turn into it.
const LAG: f32 = 0.04;

/// How the gun works, which the front hand does.
#[derive(Clone, Copy, Debug)]
pub struct Action {
    /// Seconds since the shot, and since the gun was ready again.
    pub since_shot: f32,
    pub since_ready: f32,
    /// Seconds until it is, 0 when it is.
    pub left: f32,
    /// 0 to 1 through the last part of a recharge, which is by hand.
    pub work: f32,
    /// 0 home, 1 back.
    pub pump: f32,
}

/// What else the arms feel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mood {
    /// Seconds.
    pub time: f32,
    /// Seconds without doing anything.
    pub quiet: f32,
    /// 0 to 1: how far the gun hangs back in the air.
    pub air: f32,
    /// -1 to 1: the swing of the steps.
    pub swing: f32,
    /// What the hands do besides, and how much of all this is wanted.
    pub carry: Carry,
}

/// What they remember from one picture to the next.
#[derive(Clone, Debug, Default)]
pub struct Holding {
    /// The gun's movement as it arrives at the elbows, and then at the shoulders.
    felt: Option<[V3; 2]>,
    /// How the gun lies for the left and for the right wrist.
    lag: [Quat; 2],
    /// How far the finger is off the trigger.
    off: f32,
    /// How much the recharge wants the front hand.
    claim: f32,
    which: (usize, u8),
}

fn follow(lag: &mut Quat, to: Quat, k: f32) {
    *lag = slerp(*lag, to, k);
    let along: f32 = (0..4).map(|i| lag[i] * to[i]).sum();
    let angle = 2.0 * along.abs().min(1.0).acos();
    if angle > LAG {
        *lag = slerp(*lag, to, 1.0 - LAG / angle);
    }
}

impl Holding {
    /// Both arms on a gun of this model that lies there in the camera's space, `dt` seconds later.
    pub fn step(&mut self, (model, body): (usize, u8), gun: &Mat4, a: &Action, m: &Mood, dt: f32) -> Arms {
        let all = fingers();
        let grips: &[Grip; 2] = all.grips(model, body);
        let (at, turn, size) = ([gun[3][0], gun[3][1], gun[3][2]], turn_of(gun), size_of(gun));
        let on_gun = |p: V3| plus(at, turned(turn, p), size);

        // The kick, and every other move, reaches the wrists first, then the elbows, then the
        // shoulders, each later and smaller.
        let Carry { playing, offset, motion: alive, .. } = m.carry;
        let moved = minus(minus(at, all.base), offset);
        if self.which != (model, body) || self.felt.is_none() {
            (self.which, self.felt, self.lag) = ((model, body), Some([moved; 2]), [turn; 2]);
        }
        let [mut elbow, mut shoulder] = self.felt.unwrap_or([moved; 2]);
        elbow = plus(elbow, minus(moved, elbow), eased(19.0, dt));
        shoulder = plus(shoulder, minus(elbow, shoulder), eased(10.0, dt));
        self.felt = Some([elbow, shoulder]);
        follow(&mut self.lag[1], turn, eased(42.0, dt));
        follow(&mut self.lag[0], turn, eased(26.0, dt));

        // The right hand is on the grip, always.
        let idle: f32 = if m.quiet > 3.0 { 0.8 } else { 0.0 };
        let off = idle.max(playing.map_or(0.0, |p| p.off_trigger()));
        self.off += (off * alive - self.off) * eased(if off > self.off { 6.0 } else { 24.0 }, dt);
        let grip = &grips[1];
        let mut along_frame = grip.bend;
        along_frame[..3].copy_from_slice(&all.bends.rest[..3]);
        let mut bend = mixed(&grip.bend, &along_frame, self.off);
        let pull = (-a.since_shot * 14.0).exp();
        squeeze(&mut bend, pull);
        let right = Hand { at: on_gun(grip.at), turn: both(self.lag[1], grip.turn), bend };

        // The left one is cupped under the gun, or works it.
        let grip = &grips[0];
        let slaps = all.slaps(model);
        let up = if slaps { slap_lift(a.work) } else { 0.0 };
        let off = if slaps { [-0.03 * up, -0.09 * up, 0.01 * up] } else { [0.0, 0.0, a.pump * all.pump] };
        let mut bend = grip.bend;
        if up > 0.0 {
            for (b, flat) in bend[..ACROSS].iter_mut().zip(&all.bends.flat) {
                *b += (flat - *b) * up;
            }
        } else {
            // Clear of the collar, all the way back.
            bend[ACROSS + 1] += 0.15 * a.pump;
        }
        // Shut round the gun while it works the pump, and on the kick.
        let works = if !slaps && a.work < 1.0 { smooth(0.0, 1.0, a.work * 5.0) } else { 0.0 };
        let grab = (works + 0.7 * (-a.since_ready * 9.0).exp() + 0.6 * pull).min(1.0);
        restless(&mut bend, m, alive * (1.0 - grab) * (1.0 - up));
        let mut left = Hand { at: on_gun(plus(grip.at, off, 1.0)), turn: both(self.lag[0], grip.turn), bend };
        // It may be somewhere else, unless the recharge wants it.
        let wanted = f32::from(u8::from(a.left > 0.0 && a.left < 0.62));
        self.claim += (wanted - self.claim) * eased(if wanted > 0.0 { 15.0 } else { 7.0 }, dt);
        if let Some(playing) = playing {
            let flank = tables().held().flank(model);
            left = playing.front(left, 1.0 - self.claim, gun, flank, offset, &all.bends.open);
        }

        let breath = (m.time * std::f32::consts::TAU * 0.27 - 0.5).sin() * 0.006 * alive;
        let mut arms = [0.0; 2 * ARM * 12];
        for (s, goal) in [left, right].iter().enumerate() {
            let mut from = plus(plus(SHOULDERS[s], offset, 1.0), shoulder, 0.75);
            from[1] += breath;
            let mut pole = plus(ELBOWS[s], elbow, 5.0);
            // A gun held up in front of the face: the elbow hangs under it, out of the way.
            if s == 0 {
                from[0] -= m.swing * 0.02;
                pole[0] -= 0.25 * a.pump;
                let up = smooth(0.0, 1.0, (goal.at[1] - offset[1] + 0.36) / 0.14);
                from = plus(from, [0.1, -0.36, 0.0], up);
                pole = crate::math::mixed(pole, ELBOWS_UP[0], up);
            } else {
                let up = smooth(0.0, 1.0, (goal.at[1] - offset[1] + 0.4) / 0.16);
                from = plus(from, [0.0, -0.34, -0.3], up);
                pole = crate::math::mixed(pole, ELBOWS_UP[1], up);
            }
            reach(s, body, goal, from, pole, &mut arms);
        }
        arms
    }

    /// The next gun is one that was just taken in hand.
    pub fn forget(&mut self) {
        *self = Holding::default();
    }
}

/// Never quite still: the fingers breathe, and now and then roll their grip. They only ever open:
/// shut, they already touch the gun.
fn restless(bend: &mut super::fingers::Bend, m: &Mood, k: f32) {
    if k <= 0.0 {
        return;
    }
    let roll = (m.time % 5.3) / 0.7;
    for f in 0..3 {
        let wave = roll - f as f32 * 0.13;
        let lifted =
            if m.quiet > 1.0 && wave > 0.0 && wave < 0.6 { (wave / 0.6 * std::f32::consts::PI).sin() } else { 0.0 };
        let d = (0.025 * ((m.time * 1.3 + f as f32 * 1.1).sin() - 1.0) - 0.3 * lifted - 0.12 * m.air) * k;
        bend[f * 3] += d;
        bend[f * 3 + 1] += d * 0.8;
    }
}

/// A limb at rest hangs down, its x as near to `x` as it can be.
fn aimed(way: V3, x: V3) -> Quat {
    let y = way.map(|v| -v);
    let x = unit(plus(x, y, -dot(x, y)));
    to_axes(x, y, cross(x, y))
}

/// Puts a hand where it is to be and reaches for it from a shoulder behind the eye.
fn reach(which: usize, body: u8, goal: &Hand, shoulder: V3, pole: V3, arms: &mut Arms) {
    let all = fingers();
    let side = side(which);
    let (mut at, mut turn) = ([[0.0; 3]; ARM], [STILL; ARM]);
    let wrist = all.rest(1.0, HAND);
    let palm = [(all.palm_x(body) - wrist[0]) * side, all.palm_at[0] - wrist[1], all.palm_at[1] - wrist[2]];
    turn[HAND] = goal.turn;
    at[HAND] = minus(goal.at, turned(goal.turn, palm.map(|v| v * SIZE)));

    // Two bones. Out of reach, the shoulder comes along as far as it stays under the picture; what is
    // left the arm stretches.
    let [upper, fore] = all.arm.map(|l| l * SIZE);
    let furthest = (upper + fore) * 0.985;
    let mut from = shoulder;
    let way = minus(at[HAND], from);
    if long(way) > furthest {
        from = plus(from, way, (long(way) - furthest) / long(way));
    }
    from[1] = from[1].min(-0.3).min(from[2] * HIDDEN - SHOULDER);
    let way = minus(at[HAND], from);
    let far = long(way);
    let stretch = (far / furthest).max(1.0);
    let (a, b) = (upper * stretch, fore * stretch);
    let way = way.map(|v| v / far);
    let far = far.max((a - b).abs() + 1e-3);
    let cos = ((a * a + far * far - b * b) / (2.0 * a * far)).min(1.0);
    let out = unit(plus(pole, way, -dot(pole, way)));
    let elbow = plus(plus(from, way, a * cos), out, a * (1.0 - cos * cos).max(0.0).sqrt());
    let (down, on) = (unit(minus(elbow, from)), unit(minus(at[HAND], elbow)));
    // The elbow's hinge.
    let hinge = cross(down, on);
    let hinge = if dot(hinge, hinge) < 1e-8 { cross(down, out).map(|v| -v) } else { hinge };
    (at[0], at[1]) = (from, elbow);
    turn[0] = aimed(down, unit(hinge));
    // The forearm lies with its painted face up, where its owner sees it, and rolls part of the way
    // with the hand.
    let across = cross([0.0, 1.0, 0.0], on);
    let mut across = if dot(across, across) < 0.01 { [1.0, 0.0, 0.0] } else { unit(across) };
    let hand = turned(goal.turn, [1.0, 0.0, 0.0]);
    let hand = plus(hand, on, -dot(hand, on));
    if dot(hand, hand) > 0.05 && dot(hand, across) > -0.5 {
        across = crate::math::mixed(across, unit(hand), 0.3);
    }
    turn[1] = aimed(on, across);
    all.bend(side, &goal.bend, SIZE, &mut at, &mut turn);

    for joint in 0..ARM {
        let size = if joint < HAND { [SIZE * SLEEVE, SIZE * stretch, SIZE * SLEEVE] } else { [SIZE; 3] };
        let axis = |i: usize| {
            let mut v = [0.0; 3];
            v[i] = size[i];
            turned(turn[joint], v)
        };
        let axes = [axis(0), axis(1), axis(2)];
        let rest = all.rest(side, joint);
        let middle = (0..3).fold(at[joint], |sum, i| plus(sum, axes[i], -rest[i]));
        for r in 0..3 {
            let row = [axes[0][r], axes[1][r], axes[2][r], middle[r]];
            arms[((which * ARM + joint) * 3 + r) * 4..][..4].copy_from_slice(&row);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::robot::people;

    #[derive(serde::Deserialize)]
    struct Moment {
        gun: [f32; 16],
        action: [f32; 4],
        now: [f32; 4],
    }

    #[derive(serde::Deserialize)]
    struct Seen {
        after: usize,
        bones: Vec<f32>,
    }

    #[derive(serde::Deserialize)]
    struct Film {
        body: String,
        model: Option<String>,
        dt: f32,
        moments: Vec<Moment>,
        poses: Vec<Seen>,
    }

    #[test]
    fn our_arms_hold_the_gun_as_in_the_web_game() {
        let films: Vec<Film> = serde_json::from_str(include_str!("../../tests/hands.json")).unwrap();
        for film in films {
            let which = (people().model(film.model.as_deref()), people().body(&film.body).unwrap());
            let mut arms = Holding::default();
            let mut poses = film.poses.iter().peekable();
            for (i, m) in film.moments.iter().enumerate() {
                let gun: Mat4 = std::array::from_fn(|c| std::array::from_fn(|r| m.gun[c * 4 + r]));
                let [since_shot, since_ready, work, pump] = m.action;
                let [quiet, air, swing, time] = m.now;
                let a = Action { since_shot, since_ready, left: 0.0, work, pump };
                let mood = Mood { time, quiet, air, swing, carry: Carry::default() };
                let ours = arms.step(which, &gun, &a, &mood, film.dt);
                let Some(seen) = poses.next_if(|p| p.after == i + 1) else { continue };
                for (bone, want) in seen.bones.as_chunks::<16>().0.iter().enumerate() {
                    let (side, rest) = (side(bone / ARM), fingers().rest(side(bone / ARM), bone % ARM));
                    let m = crate::math::from_rows(&ours[bone * 12..][..12]);
                    // Where a corner goes that is a bit off the joint.
                    let p = plus(rest, [0.03 * side, -0.05, 0.02], 1.0);
                    for r in 0..3 {
                        let a: f32 = (0..3).map(|c| m[c][r] * p[c]).sum::<f32>() + m[3][r];
                        let q = minus(p, rest);
                        let b: f32 = (0..3).map(|c| want[c * 4 + r] * q[c]).sum::<f32>() + want[12 + r];
                        assert!((a - b).abs() < 4e-4, "{} bone {bone} after {i}: {a} for {b}", film.body);
                    }
                }
            }
            assert!(poses.next().is_none());
        }
    }

    use crate::moments::clips::Playing;

    #[derive(serde::Deserialize)]
    struct Handled {
        gun: [f32; 16],
        action: [f32; 5],
        now: [f32; 4],
        plays: Option<(String, f32, f32)>,
    }

    #[derive(serde::Deserialize)]
    struct Run {
        body: String,
        model: Option<String>,
        motion: f32,
        offset: V3,
        dt: f32,
        moments: Vec<Handled>,
        poses: Vec<Seen>,
    }

    #[test]
    fn they_look_the_gun_over_and_touch_it_as_in_the_web_game() {
        let runs: Vec<Run> = serde_json::from_str(include_str!("../../tests/handling.json")).unwrap();
        for run in runs {
            let model = run.model.as_deref();
            let which = (people().model(model), people().body(&run.body).unwrap());
            let mut arms = Holding::default();
            let mut poses = run.poses.iter().peekable();
            for (i, m) in run.moments.iter().enumerate() {
                let gun: Mat4 = std::array::from_fn(|c| std::array::from_fn(|r| m.gun[c * 4 + r]));
                let [since_shot, since_ready, left, work, pump] = m.action;
                let [quiet, air, swing, time] = m.now;
                let playing = m.plays.as_ref().map(|(name, at, weight)| Playing {
                    clip: tables().held().named(name, model).unwrap(),
                    at: *at,
                    weight: *weight,
                });
                let carry = Carry { playing, offset: run.offset, motion: run.motion, ..Carry::default() };
                let a = Action { since_shot, since_ready, left, work, pump };
                let ours = arms.step(which, &gun, &a, &Mood { time, quiet, air, swing, carry }, run.dt);
                let Some(seen) = poses.next_if(|p| p.after == i + 1) else { continue };
                for (bone, want) in seen.bones.as_chunks::<16>().0.iter().enumerate() {
                    let rest = fingers().rest(side(bone / ARM), bone % ARM);
                    let m = crate::math::from_rows(&ours[bone * 12..][..12]);
                    for r in 0..3 {
                        let a: f32 = (0..3).map(|c| m[c][r] * rest[c]).sum::<f32>() + m[3][r];
                        let b = want[12 + r];
                        assert!((a - b).abs() < 1.5e-3, "{} bone {bone} after {i}: {a} for {b}", run.body);
                    }
                }
            }
            assert!(poses.next().is_none());
        }
    }
}
