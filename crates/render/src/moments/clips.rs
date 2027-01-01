//! Short moves of our own gun and of the hands on it, made by hand (`gun/hands/clips.ts` of the web
//! game): a look at the gun, how it comes up, a fist after two kills in a row, and what idle fingers do.
//! With them every number of how the gun moves (`viewmodel-motion.ts`). `tools/export` (moments) writes
//! it all.

use serde::Deserialize;

use super::tables;
use crate::driver::Trigger;
use crate::math::{Mat4, Quat, V3, both, mixed, plus, slerp, smooth, turn_of, turned};

/// How a hand is bent: three joints for each of three fingers, their spread, and four for the thumb.
type Bend = [f32; 14];
/// How far the gun is moved and turned: metres and radians.
pub type Delta = [f32; 6];

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Ease {
    Both,
    /// Faster and faster, as into a blow.
    Hit,
    Out,
}

/// What is so and so at these seconds, in order.
#[derive(Debug, Deserialize)]
pub struct Track<T>(Vec<(f32, T, Ease)>);

impl<T> Track<T> {
    /// What it goes from and to at `t`, and how far it is between them.
    fn at(&self, t: f32) -> Option<(&T, &T, f32)> {
        let i = self.0.iter().rposition(|k| k.0 <= t).unwrap_or(0);
        let (from, a, _) = self.0.get(i)?;
        let Some((to, b, ease)) = self.0.get(i + 1).filter(|_| t > *from) else { return Some((a, a, 0.0)) };
        let x = (t - from) / (to - from);
        let k = match ease {
            Ease::Both => x * x * x * (x * (x * 6.0 - 15.0) + 10.0),
            Ease::Hit => x * x,
            Ease::Out => 1.0 - (1.0 - x) * (1.0 - x),
        };
        Some((a, b, k))
    }
}

impl Track<Delta> {
    pub fn delta(&self, t: f32) -> Option<Delta> {
        let (a, b, k) = self.at(t)?;
        Some(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k))
    }
}

/// A hand on its grip, at a point of the gun, on its side, or at a point of the picture.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "on", rename_all = "lowercase")]
enum Key {
    Grip,
    Gun(Spot),
    Flank(Spot),
    View(Spot),
}

#[derive(Clone, Copy, Debug, Deserialize)]
struct Spot {
    at: V3,
    turn: Quat,
    bend: Bend,
}

#[derive(Debug, Deserialize)]
pub struct Clip {
    pub seconds: f32,
    /// The first input ends it. The others end only with a shot.
    pub idle: bool,
    pub gun: Track<Delta>,
    /// The same held low, off the crosshair, for somebody who moves.
    pub low: Track<Delta>,
    left: Track<Key>,
    /// How far the finger is off the trigger.
    right: Track<f32>,
}

/// One that is on.
#[derive(Clone, Copy, Debug)]
pub struct Playing {
    pub clip: &'static Clip,
    /// Seconds into it.
    pub at: f32,
    /// How far the hands follow it, 0 to 1.
    pub weight: f32,
}

/// What is more about our own gun than where it is, for the arms and for the last step of the picture.
#[derive(Clone, Copy, Debug)]
pub struct Carry {
    pub playing: Option<Playing>,
    /// The player holds it elsewhere by so much: right, up and away.
    pub offset: V3,
    /// How much it moves at all, 0 to 1: they breathe as much.
    pub motion: f32,
    /// Larger, smaller, or on another side: after everything else, for the gun and the arms alike. One
    /// that mirrors turns every corner the other way round.
    pub hold: Option<Mat4>,
    /// How wide and how bright our own beam is wanted: 1 is as it comes.
    pub bold: [f32; 2],
    /// How bright the lit parts of our gun are; they flash with a shot and stay up while it is looked at.
    pub lit: f32,
}

/// [`Carry::lit`] as a rule.
pub const LIT: f32 = 0.8;

impl Default for Carry {
    fn default() -> Carry {
        Carry { playing: None, offset: [0.0; 3], motion: 1.0, hold: None, bold: [1.0; 2], lit: LIT }
    }
}

/// `VIEWMODEL_MOTION` in `constants.ts`.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Motion {
    pub max_dt: f32,
    pub bob_amp_x: f32,
    pub bob_amp_y: f32,
    pub bob_roll: f32,
    pub bob_pitch: f32,
    pub bob_yaw: f32,
    pub bob_stride_m: f32,
    pub bob_in_tau: f32,
    pub bob_out_tau: f32,
    pub zoom_bob_cut: f32,
    pub sway_rot_per_rate: f32,
    pub sway_rot_max: f32,
    pub sway_pos_per_rate: f32,
    pub sway_pos_max: f32,
    pub sway_roll_per_rate: f32,
    pub sway_roll_max: f32,
    pub sway_omega: f32,
    pub zoom_sway_cut: f32,
    pub land_omega: f32,
    pub land_zeta: f32,
    pub land_kick: f32,
    pub land_min_impact: f32,
    pub land_max_impact: f32,
    pub land_pitch: f32,
    pub land_cam_pitch: f32,
    pub land_cam_max: f32,
    pub jump_kick: f32,
    pub lean_omega: f32,
    pub lean_zeta: f32,
    pub lean_roll: f32,
    pub dash_omega: f32,
    pub dash_zeta: f32,
    pub dash_kick: f32,
    pub dash_roll_kick: f32,
    pub run: Lies,
    pub air_per_speed: f32,
    pub air_up: f32,
    pub air_down: f32,
    pub air_omega: f32,
    pub air_zeta: f32,
    pub air_pitch: f32,
    pub brace_omega: f32,
    pub brace_zeta: f32,
    pub brace_ready: f32,
    pub lock_kick: f32,
    pub lock_omega: f32,
    pub lock_zeta: f32,
    pub recoil_a: Kick,
    pub recoil_b: Kick,
    pub muzzle_decay: f32,
    pub zoom_tuck: Lies,
    pub zoom_tuck_rate: f32,
    pub idle: Idle,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Lies {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub roll: f32,
    pub scale: f32,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Kick {
    pub y: f32,
    pub z: f32,
    pub pitch: f32,
    pub roll: f32,
    pub decay: f32,
    pub kick: f32,
    pub omega: f32,
    pub zeta: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Idle {
    pub x: f32,
    pub y: f32,
    pub roll: f32,
    pub pitch: f32,
    pub hz_a: f32,
    pub hz_b: f32,
}

#[derive(Debug, Deserialize)]
pub struct Clips {
    pub raise: Clip,
    pub inspect: Clip,
    /// Without hands on the gun.
    pub inspect_bare: Clip,
    pub flourish: Clip,
}

#[derive(Debug, Deserialize)]
pub struct HeldTables {
    pub motion: Motion,
    pub base: V3,
    /// Metres a second.
    pub walk: f32,
    /// Where the gun lies over the base, without hands and with them.
    pub bare: Lies,
    pub hands: Lies,
    pub zoom_extra: [f32; 2],
    /// In the gun's space.
    pub muzzle: V3,
    pub clip_out: f32,
    pub cut_out: f32,
    pub inspect_turn: f32,
    pub fidget_first: f32,
    pub in_hand: f32,
    /// How far the front hand drops off the gun before it goes anywhere.
    away: [f32; 2],
    pub clips: Clips,
    pub fidgets: Vec<Clip>,
    touches: std::collections::HashMap<String, Clip>,
    flanks: Vec<f32>,
    /// Which guns are slapped from below when they are ready, and not pumped.
    slaps: Vec<bool>,
}

impl HeldTables {
    /// What is only done with this finish of the gun.
    pub fn touch(&self, finish: u16) -> Option<&Clip> {
        self.touches.get(crate::figure::model_of(finish)?)
    }

    /// By the name the web game's recorded moves have, on a gun of this model.
    pub fn named(&self, name: &str, model: Option<&str>) -> Option<&Clip> {
        Some(match name.split_once('.') {
            Some((_, which)) => self.fidgets.get(which.parse::<usize>().ok()?)?,
            None => match name {
                "raise" => &self.clips.raise,
                "inspect" => &self.clips.inspect,
                "inspect_bare" => &self.clips.inspect_bare,
                "flourish" => &self.clips.flourish,
                _ => self.touches.get(model?)?,
            },
        })
    }

    /// How far out a hand lies on the side of this gun, one of the list of `people()`.
    pub fn flank(&self, model: usize) -> f32 {
        self.flanks.get(model).or(self.flanks.first()).copied().unwrap_or(0.085)
    }

    fn lies(&self, hands: bool) -> &Lies {
        if hands { &self.hands } else { &self.bare }
    }

    /// Where the gun is held: the web's `holdOf`. `middle` and `left` are its sides; none: as it comes.
    pub fn hold(&self, size: f32, left: bool, middle: bool) -> Option<Mat4> {
        if size == 1.0 && !left && !middle {
            return None;
        }
        let lies = self.lies(true);
        let grip: V3 = [self.base[0] + lies.x, self.base[1] + lies.y, self.base[2] + lies.z];
        let (sin, cos) = (if middle { -lies.yaw } else { 0.0 }).sin_cos();
        let across = if left { -size } else { size };
        let axes = [[across * cos, 0.0, size * -sin], [0.0, size, 0.0], [across * sin, 0.0, size * cos]];
        let to = [
            if middle {
                0.0
            } else if left {
                -grip[0]
            } else {
                grip[0]
            },
            grip[1],
            grip[2],
        ];
        let at: V3 = std::array::from_fn(|r| to[r] - (0..3).map(|c| axes[c][r] * grip[c]).sum::<f32>());
        let column = |v: V3, w: f32| [v[0], v[1], v[2], w];
        Some([column(axes[0], 0.0), column(axes[1], 0.0), column(axes[2], 0.0), column(at, 1.0)])
    }
}

/// Whether this gun is slapped from below when it is ready, and not pumped.
pub fn slapped(finish: u16) -> bool {
    let model = crate::robot::people().model(crate::figure::model_of(finish));
    tables().held().slaps.get(model).copied().unwrap_or(false)
}

/// How far the recharge is that is done by hand, and how far back the pump is, both 0 to 1.
pub fn worked(trigger: &Trigger) -> [f32; 2] {
    let action = trigger.action();
    [action.work, action.pump]
}

/// How far a hand that slaps the gun from below is away from it, so far into its work.
pub fn slap_lift(work: f32) -> f32 {
    match work {
        w if w <= 0.0 || w >= 1.0 => 0.0,
        w if w < 0.5 => {
            let x = w / 0.5;
            x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
        }
        w if w < 0.76 => 1.0,
        w => 1.0 - ((w - 0.76) / 0.24).powi(2),
    }
}

/// A hand in the camera's space.
#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub at: V3,
    pub turn: Quat,
    pub bend: Bend,
}

impl Hand {
    fn towards(&self, to: &Hand, k: f32) -> Hand {
        Hand {
            at: mixed(self.at, to.at, k),
            turn: slerp(self.turn, to.turn, k),
            bend: std::array::from_fn(|i| self.bend[i] + (to.bend[i] - self.bend[i]) * k),
        }
    }
}

impl Playing {
    /// How far the finger is off the trigger.
    pub fn off_trigger(&self) -> f32 {
        self.clip.right.at(self.at).map_or(0.0, |(a, b, k)| a + (b - a) * k) * self.weight
    }

    /// Where the front hand is that would be at `home`. `free`: as far as the gun does not need it.
    /// `flank`: how thick the gun is.
    pub fn front(&self, home: Hand, free: f32, gun: &Mat4, flank: f32, offset: V3, open: &Bend) -> Hand {
        let Some((a, b, k)) = self.clip.left.at(self.at) else { return home };
        let (turn, size) = (turn_of(gun), crate::robot::size_of(gun));
        let on_gun = |p: V3| plus([gun[3][0], gun[3][1], gun[3][2]], turned(turn, p), size);
        let there = |key: &Key| match key {
            Key::Grip => None,
            Key::Gun(s) => Some(Hand { at: on_gun(s.at), turn: both(turn, s.turn), bend: s.bend }),
            Key::Flank(s) => {
                let at = on_gun([s.at[0] - flank, s.at[1], s.at[2]]);
                Some(Hand { at, turn: both(turn, s.turn), bend: s.bend })
            }
            Key::View(s) => Some(Hand { at: plus(s.at, offset, 1.0), turn: s.turn, bend: s.bend }),
        };
        let gone = self.weight * free;
        let (to, gone) = match (there(a), there(b)) {
            (None, None) => return home,
            (None, Some(b)) => (b, k * gone),
            (Some(a), None) => (a, (1.0 - k) * gone),
            (Some(a), Some(b)) => (a.towards(&b, k), gone),
        };
        if gone <= 0.0 {
            return home;
        }
        // It is wrapped round the gun from below: first the fingers open and the palm drops away, then
        // it goes, and the same way back. Never through the gun.
        let s = |from: f32, over: f32| smooth(0.0, 1.0, (gone - from) / over);
        let opens = s(0.0, 0.3);
        let (goes, down) = (s(0.26, 0.74), opens * (1.0 - s(0.4, 0.5)));
        let aside = s(0.2, 0.25) * (1.0 - s(0.65, 0.35));
        let mut from = home;
        for (bend, open) in from.bend.iter_mut().zip(open) {
            *bend += (open - *bend) * opens;
        }
        // It turns last: some guns hang low in front.
        let turns = slerp(home.turn, to.turn, s(0.42, 0.58));
        let [x, y] = tables().held().away;
        let off = turned(turn, [x * aside, y * down, 0.0]);
        let hand = from.towards(&to, goes);
        Hand { at: plus(hand.at, off, size), turn: turns, ..hand }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_ends_where_it_began() {
        let all = tables().held();
        let c = &all.clips;
        let touches = all.touches.values();
        for clip in [&c.inspect, &c.inspect_bare, &c.flourish, &c.raise].into_iter().chain(&all.fidgets).chain(touches)
        {
            assert_eq!(clip.gun.delta(clip.seconds), Some([0.0; 6]));
            assert!(matches!(clip.left.at(clip.seconds), Some((Key::Grip, _, _))));
            assert!(clip.gun.0.is_sorted_by_key(|k| k.0) && clip.left.0.is_sorted_by_key(|k| k.0));
        }
        assert!(all.touch(0).is_none() && all.fidgets.iter().all(|c| c.idle) && !c.raise.idle);
    }

    #[test]
    fn a_gun_on_the_left_is_the_mirrored_one() {
        let all = tables().held();
        let through =
            |m: &Mat4, p: V3| -> V3 { std::array::from_fn(|r| (0..3).map(|c| m[c][r] * p[c]).sum::<f32>() + m[3][r]) };
        assert!(all.hold(1.0, false, false).is_none());
        let (right, left) = (all.hold(1.2, false, false).unwrap(), all.hold(1.2, true, false).unwrap());
        for p in [[0.3, -0.3, -0.9], [0.1, 0.2, -0.4]] {
            let ([x, y, z], [a, b, c]) = (through(&right, p), through(&left, p));
            assert!((x + a).abs() < 1e-5 && (y - b).abs() < 1e-5 && (z - c).abs() < 1e-5);
        }
    }
}
