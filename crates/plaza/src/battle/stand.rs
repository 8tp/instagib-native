//! Where the two of a case battle stand while it is shown: far enough apart for the cases to fall between
//! them, face to face, and where nothing of the map is in front of them. Only a picture, the same for
//! everybody; for the server both stay where they are. Whoever walks off is let go.

use std::collections::{BTreeMap, HashMap};
use std::f64::consts::FRAC_PI_2;

use ig_sim::{Aabb, Vec3};

use super::beats::{ARRIVES, CALL, known_at};
use crate::lot::Lot;
use crate::pose::Pose;
use crate::tables::tables;
use crate::view::trade::{BATTLE, whole_view};
use crate::view::{clear_line, flat, minus, mix, mixed, raised, round, towards};
use crate::wire::{End, Seen, SeenWon};

const APART: f64 = 3.6;
pub const CASE_OFF: f64 = 0.74;
/// What is theirs floats over their heads, and the sum over that.
pub const OVER_ALL: f64 = 3.02;
/// Higher than this one of them stands on something.
const LEVEL: f64 = 0.12;
/// Up or down to the floor they go to.
const STEP: f64 = 0.35;
/// Half of one.
const BODY: f64 = 0.34;
const EASE: f64 = 5.0;
/// From where they stood: they are leaving.
const OFF: f64 = 0.7;
const WIDE: f64 = 16.0 / 9.0;
const GOOD: f64 = 0.999;
/// More would be a jerk in the picture.
const LOOKS: u32 = 40;
/// Rather a step to the side than a foot behind something.
const HIDES: f64 = 4.0;

/// Metres from the middle to each case, with `half` from there to each of the two.
pub fn case_off(half: f64) -> f64 {
    (half * 0.41).clamp(0.3, CASE_OFF)
}

/// Is there floor for both and for the cases, all on one level, and nothing where they stand or between
/// them?
fn has_room(a: Vec3, b: Vec3, lot: &Lot) -> bool {
    let far = flat(a, b);
    let half = case_off(far / 2.0) / far.max(0.01);
    let level = |t: f64| {
        let y = lot.floor_at(mix(a[0], b[0], t), mix(a[2], b[2], t), a[1], STEP);
        y.is_some_and(|y| (y - a[1]).abs() <= LEVEL)
    };
    let blocks = |p: Vec3, o: &Aabb| {
        [0, 2].iter().all(|i| p[*i] > o.min[*i] - BODY && p[*i] < o.max[*i] + BODY)
            && p[1] + 1.8 > o.min[1]
            && p[1] + LEVEL < o.max[1]
    };
    [0.0, 0.5 - half, 0.5 + half, 1.0].into_iter().all(level)
        && ![a, b].iter().any(|p| lot.boxes.iter().any(|o| blocks(*p, o)))
        && [0.5, 1.4].iter().all(|h| clear_line(&lot.boxes, raised(a, *h), raised(b, *h)))
}

/// Where they go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub a: Vec3,
    pub b: Vec3,
    pub mid: Vec3,
}

impl Ground {
    pub fn of(&self, end: End) -> Vec3 {
        match end {
            End::A => self.a,
            End::B => self.b,
        }
    }
}

struct Try {
    turn: f64,
    far: f64,
    x: f64,
    z: f64,
    cost: f64,
}

/// The cheapest first: the ends of the line they stand on, then closer together, turned, or a step to
/// the side.
fn tries() -> Vec<Try> {
    const ASIDE: [(f64, f64); 9] =
        [(0., 0.), (0., 0.9), (0., -0.9), (0.9, 0.), (-0.9, 0.), (0., 1.8), (0., -1.8), (1.8, 0.), (-1.8, 0.)];
    let mut all = Vec::new();
    for turn in [0.0, 0.4, -0.4, 0.8, -0.8, 1.2, -1.2, FRAC_PI_2] {
        for far in [APART, 3.1, 2.6, 2.2] {
            for (x, z) in ASIDE {
                let cost = f64::abs(turn) * 0.06 + (APART - far) * 0.1 + x.hypot(z) * 0.08;
                all.push(Try { turn, far, x, z, cost });
            }
        }
    }
    all.sort_by(|p, q| p.cost.total_cmp(&q.cost));
    all
}

fn ground_for(from: Vec3, yaw: f64, lot: &Lot) -> Option<Ground> {
    let close = lot.near(from, [10.0, 9.0, 10.0]);
    let (sin, cos) = yaw.sin_cos();
    let mut best = None;
    // What is wrong with it.
    let mut least = 2.0;
    let mut looks = LOOKS;
    for Try { turn, far, x, z, cost } in tries() {
        if cost >= least || looks == 0 {
            // Nothing better comes.
            break;
        }
        let mut mid = [from[0] - sin * x + cos * z, from[1], from[2] - cos * x - sin * z];
        let Some(y) = close.floor_at(mid[0], mid[2], from[1], STEP) else { continue };
        mid[1] = y;
        let (dx, dz) = (-(yaw + turn).sin(), -(yaw + turn).cos());
        let at = |far: f64| [mid[0] + dx * far, mid[1], mid[2] + dz * far];
        let (a, b) = (at(-far / 2.0), at(far / 2.0));
        let free = |p: Vec3| clear_line(&close.boxes, raised(from, 1.4), raised(p, 1.4));
        if !has_room(a, b, &close) || !free(a) || !free(b) {
            continue;
        }
        let (_, whole) = whole_view(a, b, &close.boxes, WIDE, &BATTLE, true);
        looks -= 1;
        let wrong = cost + (1.0 - whole) * HIDES;
        if wrong >= least {
            continue;
        }
        (least, best) = (wrong, Some(Ground { a, b, mid }));
        if whole > GOOD {
            break;
        }
    }
    best
}

/// The same for the robots, the cases and the picture: worked out once for each battle.
#[derive(Debug, Default)]
pub struct Grounds(HashMap<i64, Option<Ground>>);

impl Grounds {
    pub fn of(&mut self, b: &Seen, lot: &Lot) -> Option<Ground> {
        if self.0.len() > 20 && !self.0.contains_key(&b.id) {
            self.0.clear();
        }
        *self.0.entry(b.id).or_insert_with(|| ground_for(b.at.into(), b.yaw, lot))
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Who won, as one of the two sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Me,
    Them,
    Both,
}

impl For {
    pub fn end(won: SeenWon, end: End) -> For {
        match (won, end) {
            (SeenWon::Both, _) => For::Both,
            (SeenWon::A, End::A) | (SeenWon::B, End::B) => For::Me,
            _ => For::Them,
        }
    }

    pub fn other(self) -> For {
        match self {
            For::Me => For::Them,
            For::Them => For::Me,
            For::Both => For::Both,
        }
    }
}

/// Whoever has lost lets their head hang as soon as it is said, shrugs and claps. Whoever has won has both
/// arms up at the moment the first thing arrives. Equal: a shrug from both.
pub fn pose_of(start: f64, rounds: u32, clock: f64, won: Option<For>) -> Pose {
    let t = clock - known_at(start, rounds - 1);
    let Some(won) = won.filter(|_| t >= CALL) else { return Pose::Trade };
    let poses = &tables().poses;
    let since = (t - CALL) / 1000.0;
    match won {
        For::Me if t < ARRIVES - poses.arms_up_ms => Pose::Trade,
        For::Me => Pose::Won,
        For::Both if since < poses.shrugs => Pose::Even,
        For::Both => Pose::Trade,
        For::Them if since < poses.lets_go => Pose::Lost,
        For::Them => Pose::Claps,
    }
}

#[derive(Clone, Debug)]
struct One {
    battle: i64,
    home: Vec3,
    to: Vec3,
    yaw: f64,
    k: f64,
    left: bool,
}

/// Where somebody is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stood {
    pub feet: Vec3,
    pub yaw: f64,
    pub pose: Pose,
}

#[derive(Debug, Default)]
pub struct Stands(HashMap<String, One>);

impl Stands {
    /// Everybody else, once a frame each: where to draw them, or None: where they are.
    #[expect(clippy::too_many_arguments, reason = "somebody, the battles and the place")]
    pub fn place(
        &mut self,
        id: &str,
        feet: Vec3,
        yaw: f64,
        battles: &BTreeMap<i64, Seen>,
        grounds: &mut Grounds,
        clock: f64,
        lot: &Lot,
        dt: f64,
    ) -> Option<Stood> {
        let on = battles.values().rev().find_map(|b| {
            let end = End::BOTH.into_iter().find(|e| b.of(*e).id == id)?;
            Some((b, end))
        });
        if let Some((b, end)) = on
            && self.0.get(id).is_none_or(|one| one.battle != b.id)
        {
            let near = flat(feet, b.at.into()) < APART;
            let ground = if near { grounds.of(b, lot) } else { None };
            let to = ground.map_or(feet, |g| g.of(end));
            let look = match ground {
                Some(g) => towards(to, g.of(end.other())),
                None if end == End::A => b.yaw,
                None => b.yaw + std::f64::consts::PI,
            };
            self.0.insert(id.into(), One { battle: b.id, home: feet, to, yaw: look, k: 0.0, left: !near });
        }
        let one = self.0.get_mut(id)?;
        one.left |= flat(feet, one.home) > OFF;
        let goal = if on.is_some() && !one.left { 1.0 } else { 0.0 };
        one.k += (goal - one.k) * (1.0 - (-EASE * dt).exp());
        if goal == 0.0 && one.k < 0.01 {
            if on.is_none() {
                self.0.remove(id);
            }
            return None;
        }
        Some(Stood {
            feet: mixed(feet, one.to, one.k),
            yaw: yaw + round(one.yaw - yaw) * one.k,
            pose: on
                .map_or(Pose::Trade, |(b, end)| pose_of(b.start_at, b.rounds, clock, b.won.map(|w| For::end(w, end)))),
        })
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// Where the cases fall between two who stand there.
pub fn cases(a: Vec3, b: Vec3) -> [Vec3; 2] {
    let way = minus(b, a);
    let far = way[0].hypot(way[2]);
    let k = case_off(far / 2.0) / far.max(0.01);
    let y = a[1].min(b[1]);
    [-k, k].map(|s| [a[0] + way[0] * (0.5 + s), y, a[2] + way[2] * (0.5 + s)])
}
