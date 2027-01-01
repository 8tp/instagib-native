//! Where the replay cameras stand: pure geometry against the map's boxes, so that no lens ends up in
//! a wall. `replay-camera.ts`.

use std::f64::consts::PI;

use ig_sim::constants::EYE_HEIGHT;
use ig_sim::{Aabb, Vec3, ray_box};

use crate::recorder::Point;
use crate::vec::{along, len, ramp, sub, up};

/// The lens stays this far off walls.
pub(crate) const MARGIN: f64 = 0.3;
pub(crate) const CHEST: f64 = 1.1;

/// How far a lens can go along `dir`, of any length, before a wall, up to `dist`. It is as thick as
/// `margin`, so it cannot graze a corner or slip through a crack.
pub fn room(boxes: &[Aabb], from: Vec3, dir: Vec3, dist: f64, margin: f64) -> f64 {
    let long = len(dir);
    if long < 1e-6 {
        return 0.0;
    }
    let d = dir.map(|x| x / long);
    let mut best = dist;
    for b in boxes {
        let wide = Aabb { min: b.min.map(|x| x - margin), max: b.max.map(|x| x + margin) };
        if let Some(t) = ray_box(from, d, &wide)
            && t < best
        {
            best = t.max(0.0);
        }
    }
    best
}

pub fn clear_line(boxes: &[Aabb], a: Vec3, b: Vec3) -> bool {
    let d = sub(b, a);
    let long = len(d);
    long < 1e-3 || room(boxes, a, d, long, 0.0) >= long - 0.05
}

fn turned(x: f64, z: f64, a: f64) -> Vec3 {
    let (s, c) = a.sin_cos();
    [x * c + z * s, 0.0, -x * s + z * c]
}

/// 1, -1, 2, -2 ... steps either side of the first.
fn either(i: u32) -> f64 {
    let step = f64::from(i.div_ceil(2));
    if i % 2 == 1 { -step } else { step }
}

// The portraits: the killcam, the winner, and whoever's play it is.

/// Radians either side of the lens's axis, at 16:9.
const HALF_VIEW: f64 = 0.47;
/// The axis points this far left of the robot, which stands on the right.
const LEAN: f64 = 0.17;

/// How far one sees along the unit vector `d`.
fn sight(boxes: &[Aabb], from: Vec3, d: Vec3, far: f64) -> f64 {
    boxes.iter().filter_map(|b| ray_box(from, d, b)).fold(far, f64::min)
}

/// How good a background is, from 0 to 1: a wall close behind is a black slab, a view into the map is
/// the point. The left side counts for more: nothing stands in front of it.
fn backdrop(boxes: &[Aabb], lens: Vec3, yaw: f64) -> f64 {
    let (mut sum, mut of) = (0.0, 0.0);
    for i in -2..=2 {
        let a = yaw + LEAN + f64::from(i) / 2.0 * HALF_VIEW;
        let deep = sight(boxes, lens, [-a.sin(), 0.0, -a.cos()], 45.0);
        let w = if i > 0 { 1.4 } else { 1.0 };
        // Only sky is a little plain.
        sum += w * ramp(deep, 5.0, 15.0) * if deep >= 45.0 { 0.75 } else { 1.0 };
        of += w;
    }
    sum / of
}

/// Where a portrait is taken: which of the places, best first, and the yaw of the lens around whoever
/// stands there. Room for the lens comes first, then the background, then the side that was `wanted`,
/// then the order of the places.
pub fn portrait_spot(boxes: &[Aabb], places: &[Vec3], wanted: Option<f64>, dist: f64) -> (Vec3, f64) {
    struct Best {
        s: f64,
        n: usize,
        off: f64,
        spot: (Vec3, f64),
    }
    let first = places.first().copied().unwrap_or_default();
    let mut best = Best { s: f64::NEG_INFINITY, n: 0, off: 0.0, spot: (first, wanted.unwrap_or(0.0)) };
    let judge = |best: &mut Best, n: usize, off: f64| {
        let Some(p) = places.get(n) else { return };
        let focus = up(*p, CHEST);
        let yaw = wanted.unwrap_or(0.0) + off;
        let d = [yaw.sin(), 0.0, yaw.cos()];
        let reach = room(boxes, focus, d, dist, MARGIN);
        let front = reach / dist;
        let base = front * 2.0 - n as f64 * 0.06 - if wanted.is_none() { 0.0 } else { off.abs() * 0.35 };
        // The best background would not save it.
        if base + if front > 0.6 { 2.4 } else { 0.0 } <= best.s {
            return;
        }
        let behind = if front > 0.6 { backdrop(boxes, along(focus, d, reach), yaw) * 2.4 } else { 0.0 };
        if base + behind > best.s + 1e-6 {
            *best = Best { s: base + behind, n, off, spot: (*p, yaw) };
        }
    };
    // Eight ways round each place, then a little either side of the best.
    for n in 0..places.len() {
        for i in 0..8 {
            judge(&mut best, n, either(i) * (PI / 4.0));
        }
    }
    let (n, off) = (best.n, best.off);
    judge(&mut best, n, off + PI / 8.0);
    judge(&mut best, n, off - PI / 8.0);
    best.spot
}

// The killer's card stands behind them as a real board.

/// Metres. `side`: its middle is this far right of them; `lens`: how far the camera stands, looking
/// level from `eye`, with them `off` right of the middle of the picture.
pub mod board {
    pub const W: f64 = 4.2;
    pub const H: f64 = 1.83;
    pub const FRAME: f64 = 0.1;
    pub const THICK: f64 = 0.08;
    pub const BACK: f64 = 0.9;
    pub const SIDE: f64 = 0.87;
    pub const WALL: f64 = 1.5;
    pub const LENS: f64 = 7.0;
    pub const EYE: f64 = 1.25;
    pub const OFF: f64 = 0.54;
}
const LENS_MIN: f64 = 4.2;
const REACH: f64 = board::W / 2.0 + board::FRAME;
/// A step or two aside may be all it takes.
const NUDGES: [f64; 2] = [1.0, 2.0];
const HEIGHTS: [f64; 3] = [0.35, 1.1, 1.9];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoardSpot {
    pub feet: Vec3,
    pub yaw: f64,
    pub dist: f64,
}

/// The board's own axes for a lens at `yaw`: x to the right in the picture, z away.
pub fn board_at(feet: Vec3, yaw: f64, x: f64, y: f64, z: f64) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    [feet[0] + c * x - s * z, feet[1] + y, feet[2] - s * x - c * z]
}

/// `p` is half a metre above the feet.
fn floor_near(boxes: &[Aabb], p: Vec3) -> bool {
    let deep = sight(boxes, p, [0.0, -1.0, 0.0], 2.0);
    deep > 0.2 && deep < 0.75
}

/// Room for the board behind `feet` seen from `yaw`: nothing close behind them, nothing in the board,
/// floor under it, and the lens sees it. How far the lens may stand.
fn board_fits(boxes: &[Aabb], feet: Vec3, yaw: f64) -> Option<f64> {
    use board::*;
    let p = |x, y, z| board_at(feet, yaw, x, y, z);
    let (s, c) = yaw.sin_cos();
    let (back, right, left) = ([-s, 0.0, -c], [c, 0.0, -s], [-c, 0.0, s]);
    let free = |from, dir, dist, margin| room(boxes, from, dir, dist, margin) >= dist;
    if !HEIGHTS.iter().all(|y| free(p(0.0, *y, 0.0), back, WALL, 0.2)) {
        return None;
    }
    if !floor_near(boxes, p(-1.0, 0.5, BACK)) || !floor_near(boxes, p(SIDE, 0.5, BACK)) {
        return None;
    }
    let sides = |y: &f64| {
        let from = p(0.0, *y, BACK);
        free(from, left, REACH - SIDE, 0.1) && free(from, right, REACH + SIDE, 0.1)
    };
    if !HEIGHTS.iter().all(sides) {
        return None;
    }
    let (from, to) = (p(0.0, EYE, 0.0), p(-OFF, EYE, -LENS));
    let open = room(boxes, from, [to[0] - from[0], 0.0, to[2] - from[2]], LENS, MARGIN) / LENS;
    let dist = (open * LENS * 10.0).floor() / 10.0;
    if dist < LENS_MIN {
        return None;
    }
    let lens = p(-OFF, EYE, -dist);
    let corners = [-1.1, SIDE, 2.4].into_iter().flat_map(|x| [0.5, 1.6].map(|y| p(x, y, BACK - 0.1)));
    let hidden = corners.filter(|c| !clear_line(boxes, lens, *c)).count();
    (hidden <= 1).then_some(dist)
}

/// Where the killer and their board can stand: at `at`, or a step aside, seen from as near to `wanted`
/// (where we fell) as the walls allow.
pub fn board_spot(all: &[Aabb], at: Vec3, wanted: f64) -> Option<BoardSpot> {
    let far = board::LENS + 4.0;
    let near = |b: &&Aabb| {
        let beside = [0, 2].iter().all(|&i| b.max[i] > at[i] - far && b.min[i] < at[i] + far);
        beside && b.max[1] > at[1] - 1.6 && b.min[1] < at[1] + 3.0
    };
    let boxes: Vec<Aabb> = all.iter().filter(near).copied().collect();
    let best = |feet: Vec3, ways: u32| {
        let (mut spot, mut top) = (None, f64::NEG_INFINITY);
        for i in 0..ways {
            let off = either(i) * (PI * 2.0 / f64::from(ways));
            // They only get worse from here.
            if 1.0 - off.abs() * 0.2 <= top {
                break;
            }
            let Some(dist) = board_fits(&boxes, feet, wanted + off) else { continue };
            let s = dist / board::LENS - off.abs() * 0.2;
            if s > top {
                (spot, top) = (Some(BoardSpot { feet, yaw: wanted + off, dist }), s);
            }
        }
        spot
    };
    let aside = || {
        let ways = NUDGES.iter().flat_map(|far| (0..8).map(move |i| (*far, i)));
        ways.into_iter().find_map(|(far, i)| {
            let a = wanted + f64::from(i) * PI / 4.0;
            let d = [a.sin(), 0.0, a.cos()];
            let feet = along(at, d, far);
            let free = room(&boxes, up(at, CHEST), d, far, MARGIN) >= far && floor_near(&boxes, up(feet, 0.5));
            free.then(|| best(feet, 12))?
        })
    };
    best(at, 24).or_else(aside)
}

// The run-in.

/// Where a run-in should start so that it opens on something: just before the target comes into the
/// shooter's view for good, between `least` and `most` seconds before the shot.
pub fn lead_in(boxes: &[Aabb], [shooter, victim]: [&[Point]; 2], kill: f64, (least, most): (f64, f64)) -> f64 {
    let (mut from, mut missed, mut j) = (kill, 0, victim.len().saturating_sub(1));
    for s in shooter.iter().rev() {
        if s.t < kill - most {
            break;
        }
        while j > 0 && victim[j].t > s.t + 1e-3 {
            j -= 1;
        }
        // They had not come back yet.
        let Some(q) = victim.get(j).filter(|q| (q.t - s.t).abs() <= 0.1) else { break };
        let (dx, dz) = (q.at[0] - s.at[0], q.at[2] - s.at[2]);
        let facing = (-s.yaw.sin() * dx - s.yaw.cos() * dz) / dx.hypot(dz).max(1e-3);
        let eye = up(s.at, EYE_HEIGHT);
        let seen = || clear_line(boxes, eye, up(q.at, CHEST)) || clear_line(boxes, eye, up(q.at, 1.7));
        if facing > 0.75 && seen() {
            (from, missed) = (s.t, 0);
        } else {
            missed += 1;
            // Out of view for a fifth of a second: that was another moment.
            if missed > 6 {
                break;
            }
        }
    }
    (from - 0.25).min(kill - least).max(kill - most)
}

// Views of a kill from outside.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outside {
    /// The lens at the cut, and where it has drifted to by the last frame.
    pub from: Vec3,
    pub to: Vec3,
    pub look: Vec3,
    /// Degrees.
    pub fov: f64,
    /// Over the shoulder: the head it was set up behind, and moves with.
    pub rides: Option<Vec3>,
}

/// A point to look at: between two others as they are seen from here, `k` towards the second, and as
/// far away as the first.
fn look_between(from: Vec3, a: Vec3, b: Vec3, k: f64) -> Vec3 {
    let (to_a, to_b) = (sub(a, from), sub(b, from));
    let (la, lb) = (len(to_a), len(to_b));
    std::array::from_fn(|i| from[i] + (to_a[i] / la * (1.0 - k) + to_b[i] / lb * k) * la)
}

/// By the victim: they stand in the foreground, the rail arrives from the shooter behind them. None
/// when the walls leave no such view.
pub fn victim_view(boxes: &[Aabb], shooter: Vec3, victim: Vec3) -> Option<Outside> {
    const WANT: f64 = 3.6;
    let (chest, eye) = (up(victim, CHEST), up(shooter, EYE_HEIGHT));
    let (dx, dz) = (victim[0] - shooter[0], victim[2] - shooter[2]);
    let flat = dx.hypot(dz);
    if flat < 1.5 {
        return None;
    }
    let range = flat.hypot(victim[1] - shooter[1]);
    let (mut best, mut top) = (None, 0.0);
    for deg in [38.0, 55.0, 24.0, 75.0, 95.0, 120.0_f64] {
        for side in [1.0, -1.0] {
            let mut d = turned(dx / flat, dz / flat, side * deg.to_radians());
            d[1] = 0.16;
            let r = room(boxes, chest, d, WANT, MARGIN);
            if r < 2.3 {
                continue;
            }
            let from = along(chest, d, r);
            let mut s = r / WANT - (deg - 38.0).abs() / 160.0;
            if clear_line(boxes, from, eye) {
                s += 0.9;
            }
            if clear_line(boxes, from, up(shooter, 0.6)) {
                s += 0.2;
            }
            if s <= top {
                continue;
            }
            top = s;
            // Between the two, nearer the victim: both stay in the picture.
            let look = look_between(from, chest, eye, 0.38);
            let mut d2 = turned(d[0], d[2], side * 0.12);
            d2[1] = d[1];
            let to = along(chest, d2, r.min(room(boxes, chest, d2, WANT, MARGIN)) * 0.94);
            best = Some(Outside { from, to, look, fov: if range < 8.0 { 62.0 } else { 54.0 }, rides: None });
        }
    }
    best
}

/// Past this the victim is a speck from behind anyone's shoulder.
const FAR: f64 = 42.0;

/// Over the shooter's shoulder: their robot in the foreground, the victim down range. None without room
/// behind them.
pub fn shoulder_view(boxes: &[Aabb], shooter: Vec3, victim: Vec3) -> Option<Outside> {
    let (head, chest) = (up(shooter, EYE_HEIGHT - 0.05), up(victim, CHEST));
    let [dx, dy, dz] = sub(chest, head);
    let flat = dx.hypot(dz);
    let range = flat.hypot(dy);
    if flat < 2.0 || range > FAR {
        return None;
    }
    let (fx, fz) = (dx / flat, dz / flat);
    let (mut best, mut top) = (None, 0.0);
    // Over the left shoulder first: they stand on the right, the plate is on the left.
    for side in [-1.0, -0.75, 1.0] {
        let back = [-fx * 2.9 - fz * 1.35 * side, 0.45 - dy / range * 1.4, -fz * 2.9 + fx * 1.35 * side];
        let want = len(back);
        let r = room(boxes, head, back, want, MARGIN);
        if r < if side < 0.0 { 1.7 } else { 2.0 } {
            continue;
        }
        let from = along(head, back, r / want);
        let mut s = r / want + if side < 0.0 { 0.6 } else { 0.0 };
        if clear_line(boxes, from, chest) {
            s += 0.8;
        }
        if s <= top {
            continue;
        }
        top = s;
        best = Some(Outside {
            from,
            to: [from[0] + fx * 0.35, from[1] + 0.02, from[2] + fz * 0.35],
            // The victim, a little toward the shooter.
            look: look_between(from, chest, head, 0.12),
            // A long shot is watched through a longer lens, so the hit is seen.
            fov: (62.0 - range * 0.75).clamp(32.0, 56.0),
            rides: Some(head),
        });
    }
    best
}
