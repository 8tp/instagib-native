//! One sound that is being heard, and from where.

use std::sync::Arc;

use crate::clip::Clip;
use crate::filter::Filter;
use crate::skull::{Ear, Skull, clear};
use crate::speaker::Play;

/// Places and volumes are worked out anew this often, in samples.
pub(crate) const BLOCK: usize = 64;
/// How long a voice that has to go still takes, in seconds.
pub(crate) const LEAVES: f32 = 0.012;

/// Pages are quieter than a match: `UI_TRIM` of `audio.ts`.
pub(crate) const PAGES: f32 = 0.55;

/// Who drowns out whom: each pool has so many voices, and the oldest of them makes room. Nobody
/// else's steps can cut off our own shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    /// Our death and what its film is told with: everything else falls away under it.
    Blow,
    /// Our shot and our kill.
    Own,
    Body,
    Hud,
    Rail,
    Impact,
    Others,
    /// What is all around us when nothing happens. Like the map's own, it makes room for the announcer.
    Air,
    /// The announcer. A new line ends the one before.
    Voice,
    /// The announcer on a page, where there is no arena around.
    Told,
    /// The pages'. They are in no world, and go past everything that is done to one.
    Page,
    /// The games hall's.
    Corner,
    /// An intro in a match. What a replay does to the rest it does to this, too, but not its speed.
    Intro,
    /// A tune: a whole mix, heard as it is.
    Film,
}

impl Pool {
    /// A match that is played back slowly is heard so.
    pub(crate) fn slows(self) -> bool {
        use Pool::*;
        matches!(self, Blow | Own | Body | Hud | Rail | Impact | Others)
    }

    pub(crate) fn voices(self) -> usize {
        match self {
            Pool::Own => 3,
            Pool::Body => 7,
            Pool::Hud | Pool::Rail | Pool::Impact => 5,
            Pool::Others => 8,
            Pool::Blow | Pool::Intro => 4,
            Pool::Air => 2,
            Pool::Voice | Pool::Told => 1,
            Pool::Page => 10,
            Pool::Corner => 14,
            Pool::Film => 2,
        }
    }
}

/// Something on its way to somewhere: with each sample it goes this share of what is left.
#[derive(Clone, Copy)]
pub(crate) struct Glide {
    pub now: f32,
    pub to: f32,
    pub share: f32,
}

impl Glide {
    pub fn at(v: f32) -> Glide {
        Glide { now: v, to: v, share: 1.0 }
    }

    /// `tau` in samples, as `setTargetAtTime` has it in seconds.
    pub fn go(&mut self, to: f32, tau: f32) {
        (self.to, self.share) = (to, if tau <= 0.0 { 1.0 } else { 1.0 - (-1.0 / tau).exp() });
    }

    #[inline]
    pub fn step(&mut self) -> f32 {
        self.now += (self.to - self.now) * self.share;
        self.now
    }
}

/// Where we hear from, and the way we look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Listener {
    pub at: [f32; 3],
    pub yaw: f32,
}

/// That, with the head it is heard with.
#[derive(Clone, Copy)]
pub(crate) struct Hearing<'a> {
    pub ears: Listener,
    pub head: &'a Skull,
    pub rate: f32,
}

/// What is left of a sound where we are.
#[derive(Clone, Copy)]
struct Here {
    ears: [Ear; 2],
    /// What the room gives back of it.
    echo: f32,
    /// Above this the air has taken most of it.
    air: f32,
}

impl Hearing<'_> {
    fn place(&self, how: &Play) -> Here {
        let Some((at, far)) = how.at else {
            let turn = (how.side + 1.0) * std::f32::consts::FRAC_PI_4;
            let ear = |g: f32| Ear { gain: g * std::f32::consts::SQRT_2 * how.gain, late: 0.0, clear: 1.0 };
            return Here { ears: [ear(turn.cos()), ear(turn.sin())], echo: how.echo * how.gain, air: f32::MAX };
        };
        let to: [f32; 3] = std::array::from_fn(|i| at[i] - self.ears.at[i]);
        let way = to.iter().map(|v| v * v).sum::<f32>().sqrt();
        let (sin, cos) = self.ears.yaw.sin_cos();
        let gain = how.gain * far.near / (far.near + far.falls * (way.max(far.near) - far.near));
        let seen = [to[0] * cos - to[2] * sin, to[1], to[0] * sin + to[2] * cos];
        Here {
            ears: self.head.ears(seen, self.rate).map(|ear| Ear { gain: ear.gain * gain, ..ear }),
            echo: how.echo * how.gain * (far.near / way.max(far.near)).sqrt().max(0.3),
            air: (19_000.0 * (-way / 24.0).exp()).clamp(1100.0, 19_000.0),
        }
    }
}

/// What the air and the head do to it on the way, for both ears.
struct Way {
    air: (f32, Filter),
    soft: [[f32; 2]; 2],
    lows: [[f32; 2]; 2],
    /// How much of the lows there is beside all the rest, and the two low passes that tell them.
    bend: [f32; 3],
}

impl Way {
    fn new(head: &Skull, rate: f32) -> Way {
        let bend = [head.more, clear(head.hz, rate), clear(head.cut, rate)];
        Way { air: (0.0, Filter::open()), soft: [[0.0; 2]; 2], lows: [[0.0; 2]; 2], bend }
    }

    fn step_back(&mut self, hz: f32, rate: f32) {
        if (hz / self.air.0 - 1.0).abs() > 0.005 {
            self.air.0 = hz;
            self.air.1.low(hz, 0.5, rate);
        }
    }

    #[inline]
    fn pass(&mut self, dry: [f32; 2], clear: [f32; 2]) -> [f32; 2] {
        let dry = self.air.1.pass(dry);
        let [more, hz, cut] = self.bend;
        std::array::from_fn(|e| {
            let (soft, lows) = (&mut self.soft[e], &mut self.lows[e]);
            soft[0] += (dry[e] - soft[0]) * clear[e];
            soft[1] += (soft[0] - soft[1]) * clear[e];
            lows[0] += (soft[1] - lows[0]) * hz;
            lows[1] += (soft[1] - lows[1]) * cut;
            soft[1] + more * lows[0] - (1.0 + more) * lows[1]
        })
    }
}

pub(crate) struct Voice {
    clip: Arc<Clip>,
    /// Its place on the mixer's shelf, and the number it was asked for with.
    pub slot: u16,
    pub tag: u32,
    pub how: Play,
    /// In the clip's own samples.
    at: f64,
    step: f64,
    /// It goes round between these two.
    round: Option<(isize, isize)>,
    /// Samples until it begins.
    wait: u32,
    here: Here,
    /// None for what is in no place.
    way: Option<Way>,
    pub level: Glide,
    pub speed: Glide,
    /// What is left of it, and what it loses with each sample.
    left: f32,
    pub falls: f32,
    /// It is to end: in so many samples, and then losing so much with each.
    ends: Option<(u32, f32)>,
    /// The smaller, the older.
    pub born: u32,
}

impl Voice {
    pub fn new(clip: Arc<Clip>, (slot, tag): (u16, u32), how: Play, hearing: &Hearing) -> Voice {
        let rate = hearing.rate;
        let clip_rate = clip.rate;
        Voice {
            step: f64::from(clip.rate / rate),
            clip,
            slot,
            tag,
            how,
            at: f64::from(how.from.max(0.0) * clip_rate),
            round: None,
            wait: (how.after.max(0.0) * rate) as u32,
            here: hearing.place(&how),
            way: how.at.map(|_| Way::new(hearing.head, rate)),
            level: Glide::at(1.0),
            speed: Glide::at(how.speed),
            left: 1.0,
            falls: 0.0,
            ends: None,
            born: 0,
        }
    }

    /// Goes round, but for so many seconds at either end, and begins where it goes back to.
    pub fn rounds(&mut self, ends: f32) {
        let skip = (ends * self.clip.rate) as isize;
        let to = self.clip.frames as isize - skip;
        if to > skip + 4 {
            (self.round, self.at) = (Some((skip, to)), skip as f64);
        }
    }

    pub fn leaves(&mut self, rate: f32) {
        if self.falls == 0.0 {
            self.falls = 1.0 / (LEAVES * rate);
        }
        // It has not even begun.
        if self.wait > 0 {
            self.left = 0.0;
        }
    }

    /// Goes silent in so many samples, within so many more.
    pub fn end(&mut self, after: f32, within: f32) {
        self.ends = Some((after.max(0.0) as u32, 1.0 / within.max(1.0)));
    }

    /// Adds `n` samples of it to `to`, and to `echo` what the room gets. `share`: how much of all
    /// this is to be heard. False: that was the end of it.
    pub fn add(&mut self, to: &mut [[f32; 2]], echo: &mut [f32], share: f32, hearing: &Hearing) -> bool {
        let n = to.len();
        let skip = (self.wait as usize).min(n);
        self.wait -= skip as u32;
        if skip == n {
            return self.left > 0.0;
        }
        if let Some((after, falls)) = self.ends {
            let n = n as u32;
            (self.falls, self.ends) =
                if after < n { (falls.max(self.falls), None) } else { (self.falls, Some((after - n, falls))) };
        }
        let (was, goal) = (self.here, hearing.place(&self.how));
        if let Some(way) = &mut self.way {
            way.step_back(goal.air, hearing.rate);
        }
        let part = 1.0 / n.max(1) as f32;
        let clip = &*self.clip;
        let gain = clip.gain * share;
        for (k, (to, wet)) in to.iter_mut().zip(echo).enumerate().skip(skip) {
            let t = (k + 1) as f32 * part;
            let level = self.level.step() * self.left * gain;
            let step = self.step * f64::from(self.speed.step());
            let between = |of: fn(&Ear) -> f32| -> [f32; 2] {
                std::array::from_fn(|e| of(&was.ears[e]) + (of(&goal.ears[e]) - of(&was.ears[e])) * t)
            };
            let late = between(|e| e.late);
            let dry: [f32; 2] = std::array::from_fn(|e| {
                let at = self.at - f64::from(late[e]) * step;
                level
                    * match self.round {
                        Some(round) => clip.read_round(at, round, e),
                        None => clip.read_at(at, e),
                    }
            });
            let heard = match &mut self.way {
                Some(way) => way.pass(dry, between(|e| e.clear)),
                None => dry,
            };
            let gain = between(|e| e.gain);
            to[0] += heard[0] * gain[0];
            to[1] += heard[1] * gain[1];
            *wet += (dry[0] + dry[1]) * 0.5 * (was.echo + (goal.echo - was.echo) * t);
            self.at += step;
            if let Some((from, end)) = self.round
                && self.at >= end as f64
            {
                self.at -= (end - from) as f64;
            }
            self.left = (self.left - self.falls).max(0.0);
        }
        self.here = goal;
        let faded = self.level.to == 0.0 && self.level.now < 1e-4;
        // The far ear may still be waiting for the end of it.
        self.left > 0.0 && !faded && (self.round.is_some() || self.at <= clip.frames as f64 + 64.0)
    }
}
