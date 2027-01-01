//! What a resident does all day. Where one is and what it does follows from the clock alone: everybody
//! sees the same. The days are worked out by the web's own `habits.ts` while exporting.

use ig_sim::Vec3;
use serde::Deserialize;

use crate::view::{mixed, smooth};

/// Seconds to set off and to stop.
const SOFT: f64 = 0.4;

/// A motion by its number in the table of them.
pub type Motion = u16;

#[derive(Clone, Debug, Deserialize)]
pub struct Step {
    pub from: Vec3,
    pub to: Vec3,
    pub yaw: f64,
    pub turn: f64,
    pub sec: f64,
    pub motion: Motion,
    /// When it is over, and how long this motion has been on before it: added up by [`Day::ready`].
    #[serde(skip)]
    end: f64,
    #[serde(skip)]
    before: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Day(Vec<Step>);

/// Where one is, what it does, and how long it has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub feet: Vec3,
    pub yaw: f64,
    pub motion: Motion,
    pub since: f64,
}

impl Day {
    pub fn ready(&mut self) {
        let (mut end, mut before) = (0.0, 0.0);
        let mut last = None;
        for s in &mut self.0 {
            before = if last == Some(s.motion) { before } else { 0.0 };
            end += s.sec;
            (s.end, s.before, last) = (end, before, Some(s.motion));
            before += s.sec;
        }
    }

    /// How long it is. Then it starts again.
    pub fn sec(&self) -> f64 {
        self.0.last().map_or(1.0, |s| s.end)
    }

    pub fn at(&self, sec: f64) -> Now {
        let t = sec.rem_euclid(self.sec());
        let i = self.0.partition_point(|s| s.end <= t).min(self.0.len() - 1);
        let s = &self.0[i];
        let into = t - (s.end - s.sec);
        let walks = s.from != s.to;
        // Sets off and stops softly, at an even pace between.
        let far = match into {
            x if x < SOFT => x * x / (2.0 * SOFT),
            x if x > s.sec - SOFT => s.sec - SOFT - (s.sec - x).powi(2) / (2.0 * SOFT),
            x => x - SOFT / 2.0,
        };
        let k = if walks { (far / (s.sec - SOFT)).min(1.0) } else { 0.0 };
        let u = if s.turn != 0.0 { into / s.sec } else { 0.0 };
        Now { feet: mixed(s.from, s.to, k), yaw: s.yaw + s.turn * smooth(u), motion: s.motion, since: into + s.before }
    }
}

/// Looking round: how far the head turns `t` seconds into it, and how far up.
pub fn look_round(t: f64) -> [f64; 2] {
    const LOOKS: [[f64; 3]; 6] =
        [[0.0, 0.0, 0.0], [0.9, 0.75, 0.05], [2.0, 0.8, 0.1], [2.9, -0.75, 0.04], [4.1, -0.7, 0.08], [5.0, 0.0, 0.0]];
    let Some(i) = LOOKS.iter().position(|l| l[0] > t).filter(|i| *i > 0) else { return [0.0; 2] };
    let (a, b) = (LOOKS[i - 1], LOOKS[i]);
    let k = smooth((t - a[0]) / (b[0] - a[0]));
    [1, 2].map(|n| a[n] + (b[n] - a[n]) * k)
}
