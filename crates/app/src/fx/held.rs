//! Whoever is not torn apart at once: how the body folds while it is still one, and what its armour
//! looks like (`crumple` and `look` in `src/game/character/gibs.ts`). Struck, every one flares up
//! white-hot for 80 ms in its own colour; then the lights on it are out, whatever comes after.

use std::sync::OnceLock;

use ig_render::moments::{BANDS, Fate};
use ig_render::{BONES, Pose, people};

use super::wreck::{Wreckage, through};
use super::{Finisher, Fx, Turn, V3, WHITE, about, add, cross, dot, mix, rows, smooth, sub, then, times};

const FLARE: f32 = 0.085;
/// Slices of one body. The list has room for one more.
const SLABS: usize = 7;
/// How high they are.
pub(super) const SLAB: f32 = 1.9 / SLABS as f32;

/// The bones that fold.
pub(super) struct Joints {
    pub hips: usize,
    pub chest: usize,
    pub head: usize,
    /// Thigh, shin and foot, left and right.
    legs: [[usize; 3]; 2],
}

impl Joints {
    pub fn get() -> &'static Joints {
        static ALL: OnceLock<Joints> = OnceLock::new();
        ALL.get_or_init(|| {
            // (The list of robots is read with the names that it has to have.)
            let bone = |name: &str| people().bone(name).unwrap_or(0);
            Joints {
                hips: bone("hips"),
                chest: bone("chest"),
                head: bone("head"),
                legs: [["thigh.L", "shin.L", "foot.L"], ["thigh.R", "shin.R", "foot.R"]].map(|l| l.map(bone)),
            }
        })
    }
}

/// How far a body has gone down.
#[derive(Clone, Copy, Debug)]
pub(super) struct Buckle {
    much: f32,
    /// Onto its knees.
    full: bool,
    pub twitches: bool,
}

/// It buckles within 80 ms: nobody takes it for somebody alive.
pub(super) fn buckle(how: Finisher, t: f32, calm: bool) -> Option<Buckle> {
    let drop = smooth(0.0, 0.1, t);
    let slow = (t / 0.08).min(1.0) * 0.75 + 0.25 * smooth(0.08, 0.3, t);
    let (much, full, twitches) = match how {
        Finisher::Vaporize => (drop * 0.35, false, false),
        Finisher::Ember => (drop, true, false),
        Finisher::Shatter => (slow * 0.4, false, false),
        Finisher::Overload => (slow, false, !calm),
        _ => return None,
    };
    Some(Buckle { much, full, twitches })
}

/// A bone turned about one point, which goes to another.
fn moved(bone: &mut [f32], turn: Turn, from: V3, to: V3) {
    let turn = rows(turn);
    let old: [f32; 12] = std::array::from_fn(|i| bone[i]);
    for r in 0..3 {
        for c in 0..4 {
            let of = |k: usize| old[k * 4 + c] - if c == 3 { from[k] } else { 0.0 };
            bone[r * 4 + c] = (0..3).map(|k| turn[r][k] * of(k)).sum::<f32>() + if c == 3 { to[r] } else { 0.0 };
        }
    }
}

/// The knees swing forward, the hips drop, and the rest folds over them. The feet stay where they are.
pub(super) fn crumple(pose: &Pose, b: Buckle, [side, back]: [V3; 2], roll: f32) -> Pose {
    let (joints, rest, k) = (Joints::get(), &people().rest, b.much);
    let [drop, lean, knee] = if b.full { [0.72, 1.2, 1.75] } else { [0.46, 0.85, 1.25] }.map(|v| v * k);
    let joint = |bone: usize| through(pose, bone, rest[bone]);
    let down = [0.0, -drop, 0.0];
    let mut now = *pose;
    let all = now.as_chunks_mut::<12>().0;

    let hips = joint(joints.hips);
    let fold = then(about(back, 0.35 * k * roll), about(side, -lean));
    for (i, bone) in all.iter_mut().enumerate() {
        if i != 0 && !joints.legs.iter().flatten().any(|l| *l == i) {
            moved(bone, fold, hips, add(hips, down, 1.0));
        }
    }
    for [thigh, shin, foot] in joints.legs {
        let (hip, old, ankle) = (joint(thigh), joint(shin), joint(foot));
        let swing = about(side, knee);
        moved(&mut all[thigh], swing, hip, add(hip, down, 1.0));
        let turn = rows(swing);
        let off = sub(old, hip);
        let new = add(add(hip, down, 1.0), turn.map(|r| dot(r, off)), 1.0);
        // The shin turns about the ankle until it is at the knee again.
        let (was, is) = (sub(old, ankle), sub(new, ankle));
        let angle = dot(cross(was, is), side).atan2(dot(was, is));
        moved(&mut all[shin], about(side, angle), ankle, ankle);
    }
    now
}

/// What is drawn anew a few times a second, whatever the frames.
pub(super) struct Looks {
    jitter: [V3; BONES],
    jitters_at: f32,
    flicker: f32,
    flickers_at: f32,
    /// When each slice is gone, and how far it slides.
    pub bands: [[f32; 2]; BANDS],
}

impl Looks {
    pub fn new(fx: &mut Fx, calm: bool) -> Looks {
        let [first, each] = if calm { [0.2, 0.05] } else { [0.16, 0.045] };
        let bands = std::array::from_fn(|i| {
            if i >= SLABS {
                return [9.0, 0.0];
            }
            // The top one first, then down the body.
            let order = (SLABS - 1 - i) as f32;
            let side = if i % 2 == 0 { 1.0 } else { -1.0 };
            [first + order * each + fx.roll() * 0.02, side * (0.3 + fx.roll() * 0.2)]
        });
        Looks { jitter: [[0.0; 3]; BONES], jitters_at: 0.0, flicker: 1.0, flickers_at: 0.0, bands }
    }

    pub fn step(&mut self, fx: &mut Fx, t: f32) {
        if t >= self.flickers_at {
            self.flickers_at = t + 1.0 / 30.0;
            self.flicker = 0.7 + 0.3 * fx.roll();
        }
    }

    pub fn twitch(&mut self, fx: &mut Fx, pose: &mut Pose, t: f32) {
        if t >= self.jitters_at {
            self.jitters_at = t + 0.05;
            self.jitter = std::array::from_fn(|_| [0; 3].map(|_| fx.roll() - 0.5));
        }
        let hips = Joints::get().hips;
        for (i, bone) in pose.as_chunks_mut::<12>().0.iter_mut().enumerate() {
            let far = if i == hips { 0.008 } else { 0.018 };
            (0..3).for_each(|r| bone[r * 4 + 3] += self.jitter[i][r] * far);
        }
    }

    /// How far the slices are out, 0 to 1.
    pub fn slid(t: f32, calm: bool) -> f32 {
        smooth(0.0, if calm { 0.3 } else { 0.16 }, t)
    }
}

/// How much of somebody who is burnt from the feet up is gone.
pub(super) fn burnt_away(t: f32) -> f32 {
    if t < 0.05 { 0.0 } else { ((t - 0.05) / 0.26).min(1.03) }
}

impl Wreckage {
    /// The light from within, and how burnt it is.
    pub(super) fn glows(&self) -> (V3, f32) {
        let (t, color) = (self.age, self.dress.paint.color);
        let (gain, hold) = (if self.calm { 0.45 } else { 1.0 }, self.motion.hold);
        if let Some((strong, white)) = self.flares() {
            return (times(mix(color, WHITE, white), strong), if t < 0.054 { 0.7 } else { 0.35 });
        }
        let char = (t / 0.05).min(1.0);
        match self.how {
            Finisher::Ember => {
                let strong = if t < hold { 0.15 + 0.3 * (t / hold).min(1.0) } else { 0.45 * (-(t - hold) * 4.0).exp() };
                (times([2.2, 0.7, 0.1], strong * gain), char)
            }
            Finisher::Singularity => {
                let k = t / ig_render::moments::tables().timing().singularity_pop;
                let strong = if k < 1.0 { (0.5 + 0.4 * k) * (1.0 + 0.8 * k) } else { 0.0 };
                (times([0.55, 0.4, 1.0], strong * gain), char)
            }
            Finisher::Vaporize => (times(color, gain * 0.5 * (1.0 - t / 0.06).max(0.0)), char),
            Finisher::Overload if t < hold => (times([0.4, 0.62, 1.0], gain * 0.45 * self.crackles()), char),
            Finisher::Overload => ([0.0; 3], 0.3),
            Finisher::Shatter | Finisher::Derez => ([0.0; 3], char),
            _ => ([0.0; 3], 0.08),
        }
    }

    /// For the first moment: how brightly, and how white.
    fn flares(&self) -> Option<(f32, f32)> {
        match self.age {
            t if self.calm || t >= FLARE => None,
            t if t < 0.054 => Some((2.3, 0.6)),
            t => Some((1.7 * (1.0 - smooth(0.05, FLARE, t)), 0.2)),
        }
    }

    fn crackles(&self) -> f32 {
        if self.calm { 0.55 } else { self.look.flicker }
    }

    /// What is done to it besides; `None` if it only falls apart.
    pub(super) fn fate(&self) -> Option<Fate> {
        let (t, hold, color) = (self.age, self.motion.hold, self.dress.paint.color);
        let gain = if self.calm { 0.45 } else { 1.0 };
        let base = Fate { since: t, calm: self.calm, knee: self.knee, ..Fate::default() };
        Some(match self.how {
            Finisher::Ember => {
                let cool = if t < hold { 1.0 } else { (-(t - hold) * 3.0).exp() };
                Fate {
                    charred: Some(ember_line(t, hold)),
                    edge: times([2.2, 0.72, 0.12], cool * gain),
                    gone: ((t - hold - 0.04) / 0.5).clamp(0.0, 1.05),
                    shadow: false,
                    ..base
                }
            }
            Finisher::Shatter => Fate {
                frozen: (t / 0.03).min(1.0),
                crystal: times(mix(color, [0.72, 0.88, 1.0], 0.6), 0.55 * (0.6 + 0.4 * gain)),
                arcs: 2.2 * (1.0 - t / 0.1).max(0.0),
                arc: times([3.2, 3.3, 3.5], gain),
                ..base
            },
            Finisher::Derez => Fate {
                slices: Some([SLAB, Looks::slid(t, self.calm)]),
                edge: times(mix(color, WHITE, 0.2), 1.15 * (0.6 + 0.4 * gain)),
                aside: self.side,
                bands: self.look.bands,
                shadow: false,
                ..base
            },
            Finisher::Vaporize => Fate {
                ash: smooth(0.0, 0.06, t),
                edge: times([1.8, 0.5, 0.1], (-(t - 0.04).max(0.0) * 7.0).exp() * gain),
                way: [0.0, 0.36, 0.0, 0.85],
                gone: burnt_away(t),
                shadow: false,
                ..base
            },
            Finisher::Overload => Fate {
                arcs: if t < hold { self.crackles() } else { (1.0 - (t - hold) / 0.15).max(0.0) },
                arc: [1.3, 1.9, 3.0],
                ..base
            },
            Finisher::Prism => Fate { rainbow: self.flares()?.0, ..base },
            _ => return None,
        })
    }
}

/// How high up it is charred.
pub(super) fn ember_line(t: f32, hold: f32) -> f32 {
    -0.12 + (t / hold).min(1.0) * 2.05
}
