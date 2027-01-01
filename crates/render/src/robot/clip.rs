//! Taunts: keys over time for a few words of a pose (`character/clip.ts`), and the things they hold.

use std::f32::consts::{PI, TAU};

use serde::{Deserialize, Deserializer};

use super::posture::{HandTurn, Spec};
use crate::math::{Mat4, V3, plus, set, yxz};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Ease {
    Linear,
    In,
    Out,
    InOut,
    OutBack,
    InBack,
    OutElastic,
    Hold,
}

impl Ease {
    fn of(self, u: f32) -> f32 {
        const C: f32 = 1.70158;
        match self {
            Ease::Linear => u,
            Ease::In => u * u * u,
            Ease::Out => 1.0 - (1.0 - u).powi(3),
            Ease::OutBack => 1.0 + (C + 1.0) * (u - 1.0).powi(3) + C * (u - 1.0).powi(2),
            Ease::InBack => (C + 1.0) * u * u * u - C * u * u,
            Ease::OutElastic if u <= 0.0 || u >= 1.0 => u,
            Ease::OutElastic => 2f32.powf(-9.0 * u) * ((u * 10.0 - 0.75) * (TAU / 3.0)).sin() + 1.0,
            Ease::Hold => f32::from(u8::from(u >= 1.0)),
            Ease::InOut if u < 0.5 => 4.0 * u * u * u,
            Ease::InOut => 1.0 - (-2.0 * u + 2.0).powi(3) / 2.0,
        }
    }
}

/// What a channel moves.
#[derive(Clone, Copy, Debug)]
enum Target {
    Hips,
    Root,
    Hand(usize),
    Elbow(usize),
    Foot(usize),
    Knee(usize),
    HandTurn(usize),
    /// Of a bone, which is told beside it; or of a thing in a hand.
    Other,
}

impl<'de> Deserialize<'de> for Target {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Target, D::Error> {
        let name = std::borrow::Cow::<str>::deserialize(from)?;
        let side = usize::from(name.ends_with('R'));
        Ok(match &*name {
            "hips" => Target::Hips,
            "root" => Target::Root,
            "hL" | "hR" => Target::Hand(side),
            "eL" | "eR" => Target::Elbow(side),
            "fL" | "fR" => Target::Foot(side),
            "kL" | "kR" => Target::Knee(side),
            "oL" | "oR" => Target::HandTurn(side),
            _ => Target::Other,
        })
    }
}

#[derive(Debug, Deserialize)]
struct Channel {
    target: Target,
    bone: i32,
    times: Vec<f32>,
    values: Vec<Vec<f32>>,
    eases: Vec<Ease>,
}

/// Something that swings.
#[derive(Debug, Deserialize)]
struct Swing {
    ch: Target,
    bone: i32,
    i: usize,
    amp: f32,
    cycles: Option<f32>,
    hz: Option<f32>,
    phase: Option<f32>,
    from: Option<f32>,
    to: Option<f32>,
    fade: Option<f32>,
    angle: bool,
}

/// In the order of `props.pack`.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub enum PropKind {
    #[serde(rename = "glyphL")]
    Glyph,
    #[serde(rename = "ggSign")]
    Sign,
    #[serde(rename = "mic")]
    Microphone,
    #[serde(rename = "teacup")]
    Teacup,
    #[serde(rename = "saucer")]
    Saucer,
    #[serde(rename = "broom")]
    Broom,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Prop {
    kind: PropKind,
    bone: usize,
    from: f32,
    to: f32,
    pop_in: f32,
    pop_out: f32,
    whole: bool,
    p: Option<Channel>,
    r: Option<Channel>,
    s: Option<Channel>,
}

#[derive(Debug, Deserialize)]
pub struct Clip {
    pub duration: f32,
    #[serde(rename = "loop")]
    again: bool,
    /// The legs go on as they would without it.
    pub legs: bool,
    /// From one of these to another without getting up.
    pub seat: bool,
    /// With the gun in hand.
    pub gun: bool,
    /// When the front hand comes to the gun, and when it leaves.
    both: Option<[f32; 4]>,
    channels: Vec<Channel>,
    osc: Vec<Swing>,
    props: Vec<Prop>,
}

/// A thing in the hand of somebody who taunts.
#[derive(Clone, Copy, Debug)]
pub struct PropNow {
    pub kind: PropKind,
    pub bone: usize,
    /// In the space of its bone.
    pub place: Mat4,
}

impl Channel {
    fn at(&self, t: f32, clip: &Clip) -> [f32; 4] {
        let value = |i: usize| -> [f32; 4] {
            let v = &self.values[i];
            std::array::from_fn(|k| v.get(k).copied().unwrap_or(0.0))
        };
        let last = self.times.len() - 1;
        let before = self.times.iter().rposition(|k| *k <= t);
        // Past the last key, or before the first, a clip that goes round is between the two.
        let (a, b, from, to) = match before {
            Some(i) if i < last => (i, i + 1, self.times[i], self.times[i + 1]),
            _ if last == 0 || !clip.again => return value(before.unwrap_or(0)),
            Some(_) => (last, 0, self.times[last], self.times[0] + clip.duration),
            None => (last, 0, self.times[last] - clip.duration, self.times[0]),
        };
        let u = if to > from { ((t - from) / (to - from)).clamp(0.0, 1.0) } else { 1.0 };
        let k = self.eases[b].of(u);
        let (a, b) = (value(a), value(b));
        std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
    }
}

fn three([x, y, z, _]: [f32; 4]) -> V3 {
    [x, y, z]
}

impl Target {
    /// Onto what is there when it is a swing.
    fn write(self, to: &mut Spec, bone: i32, v: [f32; 4], swing: bool) {
        let place = match self {
            _ if bone >= 0 => &mut to.turns[bone as usize],
            Target::Hips => &mut to.hips,
            Target::Root => {
                let turn = &mut to.turns[0][1];
                *turn = if swing { *turn + v[3] } else { v[3] };
                &mut to.root
            }
            Target::Hand(s) => &mut to.hand[s],
            Target::Elbow(s) => &mut to.elbow[s],
            Target::Foot(s) => &mut to.foot[s],
            Target::Knee(s) => &mut to.knee[s],
            Target::HandTurn(s) => {
                if !matches!(to.hand_turn[s], HandTurn::Angles(_)) {
                    to.hand_turn[s] = HandTurn::Angles([0.0; 3]);
                }
                let HandTurn::Angles(e) = &mut to.hand_turn[s] else { return };
                e
            }
            Target::Other => return,
        };
        *place = if swing { plus(*place, three(v), 1.0) } else { three(v) };
    }
}

impl Clip {
    /// Seconds into it, for somebody who began `t` ago.
    fn time(&self, t: f32) -> f32 {
        if self.again { t.rem_euclid(self.duration) } else { t.clamp(0.0, self.duration) }
    }

    pub fn write(&self, t: f32, to: &mut Spec) {
        let t = self.time(t);
        for c in &self.channels {
            c.target.write(to, c.bone, c.at(t, self), false);
        }
        for o in &self.osc {
            let mut strong = 1.0;
            if o.from.is_some() || o.to.is_some() {
                let (from, to) = (o.from.unwrap_or(0.0), o.to.unwrap_or(self.duration));
                if t < from || t > to {
                    continue;
                }
                let fade = o.fade.unwrap_or(0.2);
                strong = ((t - from) / fade).min((to - t) / fade).min(1.0);
            }
            let often = o.hz.unwrap_or(o.cycles.unwrap_or(1.0) / self.duration);
            let s = ((t * often + o.phase.unwrap_or(0.0)) * TAU).sin() * o.amp * strong;
            let mut v = [0.0; 4];
            v[o.i] = if o.angle { s * PI / 180.0 } else { s };
            o.ch.write(to, o.bone, v, true);
        }
    }

    /// How far the front hand has come to the gun.
    pub fn front_hand(&self, t: f32) -> f32 {
        let t = self.time(t);
        let Some([a, b, c, d]) = self.both.filter(|b| t > b[0] && t < b[3]) else { return 0.0 };
        ((t - a) / (b - a)).min((d - t) / (d - c)).min(1.0)
    }

    /// What it holds now. `weight`: how much of the taunt is there.
    pub fn props(&self, t: f32, weight: f32) -> impl Iterator<Item = PropNow> {
        let t = self.time(t);
        let shown = ((weight - 0.5) / 0.3).min(1.0);
        self.props.iter().filter(move |_| shown > 0.0).filter_map(move |p| {
            if !p.whole && (t < p.from || t > p.to) {
                return None;
            }
            let of = |c: &Option<Channel>| c.as_ref().map(|c| c.at(t, self));
            let mut scale = of(&p.s).map_or(1.0, |v| v[0]) * Ease::OutBack.of(shown);
            if !p.whole {
                let part = |k: f32, over: f32| if over > 0.0 { (k / over).clamp(0.0, 1.0) } else { 1.0 };
                scale *= Ease::OutBack.of(part(t - p.from, p.pop_in)) * Ease::Out.of(part(p.to - t, p.pop_out));
            }
            let (at, turn) = (three(of(&p.p).unwrap_or_default()), three(of(&p.r).unwrap_or_default()));
            (scale > 0.001).then(|| PropNow { kind: p.kind, bone: p.bone, place: set(at, yxz(turn), scale) })
        })
    }
}
