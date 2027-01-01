//! Which play of the match everybody watches, and what a single shot is worth: `replay-pick.ts`.
//! Online the server scores every kill as it lands and names one play for the whole room; alone the
//! same is done here, over our own recording.
//!
//! A play is judged by how hard it was, not only by how many fell.

use std::collections::BTreeMap;

use ig_sim::hill::HillKill;
use ig_sim::{Aabb, Vec3, constants::PLAYER_RADIUS};

use crate::Actor;
use crate::recorder::{Kill, Point};
use crate::vec::{far, ramp, sub, turn};

/// Seconds between two kills that still belong together.
pub const TOGETHER: f64 = 3.5;
/// The longest run of kills one clip can hold, in seconds of the match.
pub const LONGEST: f64 = 12.0;
/// Below this a play is ordinary: it is still shown, but shorter.
pub const GOOD: f64 = 2.4;
/// Holding a hill, kills may lie this far apart and are still one stand.
const STAND: f64 = 6.0;
/// And clearing it this close to the end, for the side that then wins, decided the match.
const LAST_CLEAR: f64 = 8.0;
/// Off the ground for real: a hop over a kerb does not count.
const GROUNDED: f64 = 0.12;
const AIR_MOST: f64 = 6.0;
const FLICK: f64 = 0.3;
/// Nobody goes this far between two frames: that was a door, or a new life.
const BREAK: f64 = 4.0;

/// What a shot was, measured at the trigger. Heights are those of the feet above the floor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    /// Metres.
    pub dist: f64,
    /// Metres a second, over the ground.
    pub speed: f64,
    pub air: f64,
    pub victim_speed: f64,
    pub victim_air: f64,
    /// Degrees the shooter's view turned just before the shot.
    pub flick: f64,
}

#[derive(Clone, Debug)]
pub struct Play<K> {
    pub star: K,
    pub kills: Vec<Kill<K>>,
    pub score: f64,
    pub good: bool,
}

/// How far the feet are above whatever is under them.
pub fn above_floor(boxes: &[Aabb], p: Vec3) -> f64 {
    let r = PLAYER_RADIUS * 0.8;
    let mut gap = AIR_MOST;
    for b in boxes {
        if p[0] + r < b.min[0] || p[0] - r > b.max[0] || p[2] + r < b.min[2] || p[2] - r > b.max[2] {
            continue;
        }
        let d = p[1] - b.max[1];
        if d > -0.3 && d < gap {
            gap = d.max(0.0);
        }
    }
    if gap < GROUNDED { 0.0 } else { gap }
}

/// Over the ground in the last moments before `t`.
pub fn speed_at(track: &[Point], t: f64) -> f64 {
    let Some(b) = track.iter().rposition(|p| p.t <= t + 1e-3).filter(|b| *b > 0) else { return 0.0 };
    let mut a = b - 1;
    while a > 0 && track[b].t - track[a].t < 0.14 {
        a -= 1;
    }
    let (dt, d) = (track[b].t - track[a].t, sub(track[b].at, track[a].at));
    if dt < 1e-3 {
        return 0.0;
    }
    let v = d[0].hypot(d[2]) / dt;
    // A respawn, not a run.
    if v > 45.0 { 0.0 } else { v }
}

/// Degrees the view turned towards the shot in the last moments.
pub fn flick_at(track: &[Point], t: f64, x: f64, z: f64) -> f64 {
    let from = track.iter().take_while(|p| p.t <= t).find(|p| p.t >= t - FLICK);
    match from {
        Some(from) if x.hypot(z) >= 0.05 => turn(from.yaw, (-x).atan2(-z)).abs().to_degrees(),
        _ => 0.0,
    }
}

/// The part of a track since its last jump: neither the way nor the turn a door gave us is something
/// we did.
pub fn unbroken(track: &[Point]) -> &[Point] {
    let jump = track.windows(2).rposition(|w| far(w[0].at, w[1].at) > BREAK);
    jump.map_or(track, |i| &track[i + 1..])
}

/// `from` and `at` are the feet of both as the shot was fired.
pub fn facts(boxes: &[Aabb], t: f64, [from, at]: [Vec3; 2], [shooter, victim]: [&[Point]; 2]) -> Facts {
    let tenth = |n: f64| (n * 10.0 + 0.5).floor() / 10.0;
    let (shooter, d) = (unbroken(shooter), sub(at, from));
    Facts {
        dist: tenth(far(from, at)),
        speed: tenth(speed_at(shooter, t)),
        air: tenth(above_floor(boxes, from)),
        victim_speed: tenth(speed_at(unbroken(victim), t)),
        victim_air: tenth(above_floor(boxes, at)),
        flick: (flick_at(shooter, t, d[0], d[2]) + 0.5).floor(),
    }
}

pub fn kill_score<K>(k: &Kill<K>) -> f64 {
    let mut s = 1.0;
    if k.headshot {
        s += 0.4;
    }
    if let Some(f) = &k.shot {
        s += 0.8 * ramp(f.dist, 18.0, 55.0);
        s += 0.7 * ramp(f.victim_air, 0.6, 2.5) * ramp(f.dist, 5.0, 14.0);
        s += 0.5 * ramp(f.air, 0.6, 2.5);
        s += 0.5 * ramp(f.victim_speed, 7.0, 16.0) * ramp(f.dist, 5.0, 14.0);
        s += 0.4 * ramp(f.speed, 9.0, 18.0);
        s += 0.9 * ramp(f.flick, 35.0, 130.0);
    }
    s += match k.streak_ended {
        10.. => 1.0,
        5.. => 0.5,
        _ => 0.0,
    };
    if k.last {
        s += 0.6;
    }
    match k.hill {
        Some(HillKill::Clear) => s + 0.5,
        Some(HillKill::Hold) => s + 0.35,
        None => s,
    }
}

/// Extra for the count itself, on top of what each kill was worth.
fn chain_bonus(n: usize) -> f64 {
    const BONUS: [f64; 6] = [0.0, 0.0, 1.0, 2.8, 5.2, 8.0];
    BONUS.get(n).copied().unwrap_or(8.0 + (n as f64 - 5.0) * 2.5)
}

pub fn play_score<K>(kills: &[Kill<K>]) -> f64 {
    let mut s = chain_bonus(kills.len());
    for (i, k) in kills.iter().enumerate() {
        s += kill_score(k);
        // Back to back beats spread out.
        if i > 0 {
            s += 0.6 * (1.0 - ramp(k.t - kills[i - 1].t, 1.6, TOGETHER));
        }
    }
    (s * 100.0 + 0.5).floor() / 100.0
}

/// Every run of kills by one player, unbroken by their own death, that fits a clip.
pub fn all_plays<K: Actor>(kills: &[Kill<K>]) -> Vec<Play<K>> {
    let mut sorted: Vec<&Kill<K>> = kills.iter().collect();
    sorted.sort_by(|a, b| a.t.total_cmp(&b.t));
    let (mut open, mut runs) = (Vec::<(K, Vec<Kill<K>>)>::new(), Vec::new());
    for k in sorted {
        let mut close = |open: &mut Vec<(K, Vec<Kill<K>>)>, who: K| {
            if let Some(i) = open.iter().position(|(id, _)| *id == who) {
                runs.push(open.remove(i).1);
            }
        };
        let last = open.iter().find(|(id, _)| *id == k.killer).and_then(|(_, run)| run.last());
        if last.is_some_and(|l| k.t - l.t > if k.hill.is_some() && l.hill.is_some() { STAND } else { TOGETHER }) {
            close(&mut open, k.killer);
        }
        match open.iter_mut().find(|(id, _)| *id == k.killer) {
            Some((_, run)) => run.push(k.clone()),
            None => open.push((k.killer, vec![k.clone()])),
        }
        close(&mut open, k.victim);
    }
    runs.extend(open.into_iter().map(|(_, run)| run));
    runs.into_iter().map(play_of).collect()
}

/// Judged as a whole. A rampage too long for one clip shows its best stretch.
fn play_of<K: Actor>(run: Vec<Kill<K>>) -> Play<K> {
    let whole = play_score(&run);
    let (mut best, mut most) = (run.len() - 1..run.len(), -1.0);
    for a in 0..run.len() {
        for b in a..run.len() {
            if run[b].t - run[a].t > LONGEST {
                break;
            }
            let s = play_score(&run[a..=b]);
            if s > most {
                (best, most) = (a..b + 1, s);
            }
        }
    }
    Play { star: run[0].killer, kills: run[best].to_vec(), score: whole, good: whole >= GOOD }
}

/// The play of the match. A tie goes to the later play, never to the viewer.
pub fn best_play<K: Actor>(kills: &[Kill<K>]) -> Option<Play<K>> {
    let end = |p: &Play<K>| p.kills.last().map_or(0.0, |k| k.t);
    let better = |p: &Play<K>, q: &Play<K>| {
        let by = p.score.total_cmp(&q.score).then(end(p).total_cmp(&end(q))).then(q.star.cmp(&p.star));
        by.is_gt()
    };
    all_plays(kills).into_iter().reduce(|best, p| if better(&p, &best) { p } else { best })
}

/// This kill opened the hill for the seconds that won the match.
pub fn decided<K>(k: &Kill<K>, won: bool, end: f64) -> bool {
    won && k.hill == Some(HillKill::Clear) && end - k.t < LAST_CLEAR
}

/// Kills since each one's last death.
#[derive(Clone, Debug)]
pub struct Streaks<K>(BTreeMap<K, u32>);

impl<K> Default for Streaks<K> {
    fn default() -> Streaks<K> {
        Streaks(BTreeMap::new())
    }
}

impl<K: Actor> Streaks<K> {
    /// The streak this kill ended.
    pub fn kill(&mut self, killer: K, victim: K) -> u32 {
        let ended = self.0.remove(&victim).unwrap_or(0);
        *self.0.entry(killer).or_default() += 1;
        ended
    }

    pub fn of(&self, who: K) -> u32 {
        self.0.get(&who).copied().unwrap_or(0)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}
