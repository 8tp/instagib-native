//! Writes the match down as it is played, for the replays at its end: `replay-recorder.ts`. It keeps
//! the last half minute and the surroundings of the best plays so far, never the whole match.

use ig_sim::Vec3;
use ig_sim::hill::HillKill;

use crate::Actor;
use crate::pick::{Facts, Streaks, all_plays, best_play, decided};

const DT: f64 = 1.0 / 30.0;
/// So that no match, however odd, fills the memory.
const MOST_FRAMES: usize = 9000;
const MOST_SHOTS: usize = 2000;
const MOST_TAUNTS: usize = 400;
const MOST_KILLS: usize = 1000;
/// Whoever is gone for so long has left, and is not written down any more.
const AWAY: f64 = 8.0;
/// What an ordinary match keeps: its last seconds, and so much around its best plays.
const RECENT: f64 = 30.0;
const PLAYS: usize = 6;
const BEFORE: f64 = 3.0;
const AFTER: f64 = 2.0;
const TIDY: f64 = 15.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// The feet.
    pub at: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub visible: bool,
}

#[derive(Clone, Debug)]
pub struct Frame<K> {
    pub t: f64,
    pub poses: Vec<(K, Pose)>,
}

impl<K: Actor> Frame<K> {
    pub fn of(&self, who: K) -> Option<&Pose> {
        self.poses.iter().find(|(id, _)| *id == who).map(|(_, p)| p)
    }
}

/// Where somebody was, and which way they looked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub t: f64,
    pub at: Vec3,
    pub yaw: f64,
}

#[derive(Clone, Debug)]
pub struct Kill<K> {
    pub t: f64,
    pub killer: K,
    pub victim: K,
    pub headshot: bool,
    /// The server's time of it in milliseconds: how it names a play.
    pub server: Option<f64>,
    /// The victim's feet where the shooter saw and hit them.
    pub hit: Option<Vec3>,
    pub shot: Option<Facts>,
    /// The victim's kills since their last death.
    pub streak_ended: u32,
    /// It ended the match.
    pub last: bool,
    pub hill: Option<HillKill>,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot<K> {
    pub t: f64,
    pub by: K,
    pub from: Vec3,
    pub to: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Taunt<K> {
    pub t: f64,
    pub by: K,
}

/// Something with a time, kept in order.
pub(crate) trait Timed {
    fn t(&self) -> f64;
}

macro_rules! timed {
    ($($name:ident)*) => { $(impl<K> Timed for $name<K> { fn t(&self) -> f64 { self.t } })* };
}
timed!(Frame Kill Shot Taunt);

/// Two shooters' events can come out of order: each is stamped with the moment it will be seen.
fn insert<T: Timed>(list: &mut Vec<T>, item: T) {
    let i = list.iter().rposition(|old| old.t() <= item.t()).map_or(0, |i| i + 1);
    list.insert(i, item);
}

/// A stretch of a match around some kills of one player.
#[derive(Clone, Debug)]
pub struct Clip<K> {
    pub star: K,
    pub from: f64,
    pub to: f64,
    pub kills: Vec<Kill<K>>,
}

/// What a film is made of.
#[derive(Clone, Debug)]
pub struct Tape<K> {
    /// Ourselves: the one who is seen without delay.
    pub me: K,
    pub frames: Vec<Frame<K>>,
    pub kills: Vec<Kill<K>>,
    pub shots: Vec<Shot<K>>,
    pub taunts: Vec<Taunt<K>>,
    /// Online, others are drawn a little in the past while we are drawn now. How far apart the two
    /// clocks are, so that a film through somebody else's eyes can put us back on theirs.
    pub lag: f64,
}

#[derive(Clone, Debug)]
pub struct Recorder<K> {
    pub tape: Tape<K>,
    /// While the world steps: how long after the clock's last frame what it does will be on screen.
    pub lead: f64,
    /// The whole run is stored: nothing may be dropped.
    pub keep_all: bool,
    clock: f64,
    due: f64,
    tidy: f64,
    streaks: Streaks<K>,
    /// Who is not there now, and since when.
    away: Vec<(K, f64)>,
    /// Frames that were dropped, for the next ones.
    spare: Vec<Vec<(K, Pose)>>,
}

/// A play as the server names it: whose, and its times of their kills in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Named<K> {
    pub star: K,
    pub times: Vec<f64>,
}

/// How the match ended, for the choice of its play.
#[derive(Clone, Copy)]
pub enum Ending<'a, K> {
    /// The clock ran out.
    Time,
    /// The last kill reached the limit.
    Kill,
    /// On a hill, and who won it.
    Hill(&'a dyn Fn(K) -> bool),
}

impl<K: Actor> Recorder<K> {
    pub fn new(me: K) -> Recorder<K> {
        Recorder {
            tape: Tape { me, frames: Vec::new(), kills: Vec::new(), shots: Vec::new(), taunts: Vec::new(), lag: 0.0 },
            lead: 0.0,
            keep_all: false,
            clock: 0.0,
            due: 0.0,
            tidy: 0.0,
            streaks: Streaks::default(),
            away: Vec::new(),
            spare: Vec::new(),
        }
    }

    /// Seconds since the recording began.
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Time goes by. `sample` says where everybody is now; it is asked thirty times a second. Whoever
    /// was there and is no longer named stays where they were, unseen.
    pub fn tick(&mut self, dt: f64, sample: impl FnOnce(&mut Vec<(K, Pose)>)) {
        self.clock += dt;
        self.due += dt;
        if self.due < DT {
            return;
        }
        self.due -= DT;
        if self.due > DT {
            // After a long frame nothing is made up.
            self.due = 0.0;
        }
        if self.keep_all {
            if self.tape.frames.len() >= MOST_FRAMES {
                return;
            }
        } else {
            self.tidy += DT;
            if self.tidy >= TIDY {
                self.tidy = 0.0;
                self.drop_old();
            }
        }
        let mut poses = self.spare.pop().unwrap_or_default();
        poses.clear();
        sample(&mut poses);
        self.away.retain(|(gone, _)| poses.iter().all(|(there, _)| there != gone));
        for (who, pose) in self.tape.frames.last().map_or(&[][..], |f| &f.poses) {
            if poses.iter().any(|(there, _)| there == who) {
                continue;
            }
            let since = match self.away.iter().find(|a| a.0 == *who) {
                Some(away) => away.1,
                None => {
                    self.away.push((*who, self.clock));
                    self.clock
                }
            };
            if self.clock - since < AWAY {
                poses.push((*who, Pose { visible: false, ..*pose }));
            }
        }
        let clock = self.clock;
        self.away.retain(|a| clock - a.1 < AWAY);
        self.tape.frames.push(Frame { t: self.clock, poses });
    }

    /// Time went by that nobody drew: nothing of it can be shown again.
    pub fn skip(&mut self, seconds: f64) {
        self.clock += seconds;
    }

    /// Whatever no replay at the end of this match can need.
    fn drop_old(&mut self) {
        let recent = self.clock - RECENT;
        if self.tape.frames.first().is_none_or(|f| f.t >= recent) {
            return;
        }
        let mut plays = all_plays(&self.tape.kills);
        plays.sort_by(|a, b| b.score.total_cmp(&a.score));
        let keep: Vec<_> = plays
            .iter()
            .take(PLAYS)
            .filter_map(|p| Some(p.kills.first()?.t - BEFORE..=p.kills.last()?.t + AFTER))
            .collect();
        let stays = |f: &mut Frame<K>| f.t >= recent || keep.iter().any(|k| k.contains(&f.t));
        let old = self.tape.frames.extract_if(.., |f| !stays(f));
        self.spare.extend(old.map(|f| f.poses));
    }

    fn now(&self) -> f64 {
        self.clock + if self.keep_all { 0.0 } else { self.lead }
    }

    /// `delay`: seconds until this moment is on screen. Online we are told of a shot before the
    /// bodies we draw, which run behind, get there.
    pub fn shot(&mut self, by: K, from: Vec3, to: Vec3, delay: f64) {
        let t = self.now() + delay.max(0.0);
        insert(&mut self.tape.shots, Shot { t, by, from, to });
        if self.tape.shots.len() > MOST_SHOTS {
            self.tape.shots.remove(0);
        }
    }

    /// Its time and the streak it ended are filled in here. A kill belongs to the same instant as
    /// the shot that made it.
    pub fn kill(&mut self, mut kill: Kill<K>, delay: f64) -> u32 {
        let shot = self.last_shot(kill.killer).filter(|s| (s.t - self.clock).abs() < 1.0);
        kill.t = shot.map_or(self.now() + delay.max(0.0), |s| s.t);
        kill.streak_ended = self.streaks.kill(kill.killer, kill.victim);
        let ended = kill.streak_ended;
        insert(&mut self.tape.kills, kill);
        if self.tape.kills.len() > MOST_KILLS {
            self.tape.kills.remove(0);
        }
        ended
    }

    pub fn taunt(&mut self, by: K) {
        self.tape.taunts.push(Taunt { t: self.clock, by });
        if self.tape.taunts.len() > MOST_TAUNTS {
            self.tape.taunts.remove(0);
        }
    }

    pub fn last_shot(&self, by: K) -> Option<&Shot<K>> {
        self.tape.shots.iter().rev().find(|s| s.by == by)
    }

    pub fn streak(&self, of: K) -> u32 {
        self.streaks.of(of)
    }

    /// The last seconds of somebody's movement, for judging a shot.
    pub fn track(&self, who: K, until: f64, seconds: f64) -> Vec<Point> {
        let late = |f: &&Frame<K>| f.t > until + 0.02;
        let near = self.tape.frames.iter().rev().skip_while(late).take_while(|f| f.t >= until - seconds);
        let mut out: Vec<Point> = near
            .filter_map(|f| {
                let p = f.of(who).filter(|p| p.visible)?;
                Some(Point { t: f.t, at: p.at, yaw: p.yaw })
            })
            .collect();
        out.reverse();
        out
    }

    /// Nothing of the last match, on a clock that begins anew.
    pub fn reset(&mut self, me: K) {
        let old = std::mem::take(&mut self.tape.frames);
        let spare = old.into_iter().map(|f| f.poses).chain(self.spare.drain(..)).collect();
        *self = Recorder { spare, ..Recorder::new(me) };
    }

    fn clip(kills: Vec<Kill<K>>) -> Option<Clip<K>> {
        let (first, last) = (kills.first()?, kills.last()?);
        Some(Clip { star: first.killer, from: first.t, to: last.t, kills })
    }

    /// How far back somebody can be followed without a break before `t`: to a gap in the recording, or
    /// to when they came back last.
    pub fn from(&self, t: f64, who: K) -> f64 {
        let frames = &self.tape.frames;
        let Some(mut i) = frames.len().checked_sub(1) else { return t };
        while i > 0 && frames[i].t > t {
            i -= 1;
        }
        while i > 0 && frames[i].t - frames[i - 1].t < 0.25 && frames[i - 1].of(who).is_some_and(|p| p.visible) {
            i -= 1;
        }
        frames[i].t
    }

    /// Somebody's kills and deaths as far as we saw.
    pub fn tally(&self, who: K) -> (u32, u32) {
        let count = |f: &dyn Fn(&Kill<K>) -> bool| self.tape.kills.iter().filter(|k| f(k)).count() as u32;
        (count(&|k| k.killer == who), count(&|k| k.killer != who && k.victim == who))
    }

    fn recorded(&self, t: f64) -> bool {
        self.tape.frames.iter().any(|f| (f.t - t).abs() < 0.2)
    }

    /// The play of the match, from its first kill to its last. `named` is the server's choice for the
    /// whole room; without one the same is done here. None when it is not in this recording, because
    /// we joined after it.
    pub fn play(&self, named: Option<&Named<K>>, ending: Ending<K>) -> Option<Clip<K>> {
        let end = self.tape.frames.last()?.t;
        let all = &self.tape.kills;
        let kills: Vec<Kill<K>> = match named {
            Some(named) => {
                let is = |k: &&Kill<K>| {
                    let same = |t: f64| named.times.iter().any(|n| (n - t).abs() <= 2.0);
                    k.killer == named.star && k.server.is_some_and(same)
                };
                // Whoever came in the middle of it has only a part, and that is another play.
                let whole = named.times.iter().all(|n| {
                    all.iter().any(|k| k.killer == named.star && k.server.is_some_and(|t| (t - n).abs() <= 2.0))
                });
                all.iter().filter(|k| whole && is(k)).cloned().collect()
            }
            None => {
                let mut all = all.clone();
                let count = all.len();
                for (i, k) in all.iter_mut().enumerate() {
                    k.last = match ending {
                        Ending::Time => false,
                        Ending::Kill => i + 1 == count,
                        Ending::Hill(won) => decided(k, won(k.killer), self.clock),
                    };
                }
                best_play(&all)?.kills
            }
        };
        // What comes after the end is still being recorded.
        let there = self.recorded(kills.first()?.t) && kills.iter().all(|k| k.t > end || self.recorded(k.t));
        there.then(|| Recorder::clip(kills))?
    }

    /// The shot that ended the match. None when there was none.
    pub fn finale(&self) -> Option<Clip<K>> {
        let last = self.tape.kills.last().filter(|k| self.recorded(k.t))?;
        Recorder::clip(vec![last.clone()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_has_left_is_forgotten_in_the_end() {
        let mut r = Recorder::new(0u32);
        let pose = Pose { visible: true, ..Pose::default() };
        for i in 0..60 * 60 {
            // Every second somebody else comes, and the one before them goes.
            r.tick(1.0 / 60.0, |poses| poses.extend([(0, pose), (1 + i / 60, pose)]));
        }
        let last = &r.tape.frames.last().unwrap().poses;
        assert!((3..=12).contains(&last.len()), "{}", last.len());
        assert!(last.iter().filter(|p| p.1.visible).count() == 2 && r.away.len() <= 10);
    }
}
