//! `src/game/collision.ts`: a body sliding along boxes, and rays against them.

pub type Vec3 = [f64; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// From `[min x, y, z, max x, y, z]`.
    pub fn from_six(v: [f64; 6]) -> Aabb {
        Aabb { min: [v[0], v[1], v[2]], max: [v[3], v[4], v[5]] }
    }

    fn overlaps(&self, min: Vec3, max: Vec3) -> bool {
        (0..3).all(|a| min[a] < self.max[a] && max[a] > self.min[a])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Moved {
    pub pos: Vec3,
    pub blocked: [bool; 3],
    pub on_ground: bool,
    /// Of the last wall touched on the way.
    pub wall: Option<Vec3>,
}

/// Move a body with its feet at `pos`, one axis after the other: x, z, then y.
pub fn slide(pos: Vec3, size: Vec3, delta: Vec3, boxes: &[Aabb]) -> Moved {
    const EPS: f64 = 1e-4;
    let half = [size[0] / 2.0, 0.0, size[2] / 2.0];
    // The feet are at the bottom, the middle everywhere else.
    let above = [half[0], size[1], half[2]];
    let mut out = Moved { pos, blocked: [false; 3], on_ground: false, wall: None };
    for axis in [0, 2, 1] {
        out.pos[axis] += delta[axis];
        for b in boxes {
            let p = out.pos;
            let min = [p[0] - half[0], p[1], p[2] - half[2]];
            let max = [p[0] + half[0], p[1] + size[1], p[2] + half[2]];
            if !b.overlaps(min, max) {
                continue;
            }
            if delta[axis] > 0.0 {
                out.pos[axis] = b.min[axis] - above[axis] - EPS;
            } else if delta[axis] < 0.0 {
                out.pos[axis] = b.max[axis] + half[axis] + EPS;
            }
            if axis == 1 {
                out.on_ground |= delta[1] < 0.0;
            } else if delta[axis] != 0.0 {
                let mut normal = [0.0; 3];
                normal[axis] = -delta[axis].signum();
                out.wall = Some(normal);
            }
            out.blocked[axis] = true;
        }
    }
    out
}

/// The same move, but a ledge up to `step_up` above the floor is walked onto. It is measured from that
/// floor and not from the feet, so a jump reaches nothing that walking couldn't. Also says how far the
/// feet were lifted.
pub fn slide_stepped(pos: Vec3, size: Vec3, delta: Vec3, boxes: &[Aabb], step_up: f64) -> (Moved, f64) {
    let plain = slide(pos, size, delta, boxes);
    if !plain.blocked[0] && !plain.blocked[2] {
        return (plain, 0.0);
    }
    let Some(floor) = floor_under(pos, size, step_up, boxes) else { return (plain, 0.0) };
    let lifted = slide(pos, size, [0.0, floor + step_up + 2e-4 - pos[1], 0.0], boxes).pos;
    if lifted[1] <= pos[1] {
        return (plain, 0.0);
    }
    let over = slide(lifted, size, [delta[0], 0.0, delta[2]], boxes);
    let gain = |p: Vec3| (p[0] - pos[0]).abs() + (p[2] - pos[2]).abs();
    if gain(over.pos) <= gain(plain.pos) + 1e-4 {
        return (plain, 0.0);
    }
    let rising = delta[1] > 0.0;
    let down = slide(over.pos, size, [0.0, pos[1] + delta[1] - lifted[1], 0.0], boxes);
    if !down.on_ground && !rising {
        return (plain, 0.0);
    }
    let on_ground = down.on_ground && !rising;
    let stepped = if down.on_ground { (down.pos[1] - pos[1]).max(0.0) } else { 0.0 };
    let blocked = [over.blocked[0], on_ground, over.blocked[2]];
    (Moved { pos: down.pos, blocked, on_ground, wall: over.wall }, stepped)
}

/// The highest floor under a body, at most `reach` below its feet.
pub fn floor_under(pos: Vec3, size: Vec3, reach: f64, boxes: &[Aabb]) -> Option<f64> {
    let (hx, hz) = (size[0] / 2.0, size[2] / 2.0);
    let mut top: Option<f64> = None;
    for b in boxes {
        let y = b.max[1];
        if y > pos[1] + 1e-3 || y < pos[1] - reach || top.is_some_and(|top| y <= top) {
            continue;
        }
        let over = |a: usize, h: f64| pos[a] - h < b.max[a] && pos[a] + h > b.min[a];
        if over(0, hx) && over(2, hz) {
            top = Some(y);
        }
    }
    top
}

/// How far along `d` the box begins, 0 from inside.
pub fn ray_box(o: Vec3, d: Vec3, b: &Aabb) -> Option<f64> {
    let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
    for a in 0..3 {
        if d[a].abs() < 1e-9 {
            if o[a] < b.min[a] || o[a] > b.max[a] {
                return None;
            }
            continue;
        }
        let (mut t1, mut t2) = ((b.min[a] - o[a]) / d[a], (b.max[a] - o[a]) / d[a]);
        if t1 > t2 {
            (t1, t2) = (t2, t1);
        }
        near = if t1 > near { t1 } else { near };
        far = if t2 < far { t2 } else { far };
        if near > far {
            return None;
        }
    }
    (far >= 0.0).then(|| near.max(0.0))
}

/// The same with the outward normal of the face it enters. It divides once and multiplies, as the
/// web's does, so the last bits agree too.
pub fn ray_box_normal(o: Vec3, d: Vec3, b: &Aabb) -> Option<(f64, Vec3)> {
    let (mut near, mut far) = (f64::NEG_INFINITY, f64::INFINITY);
    let (mut axis, mut sign) = (0, 0.0);
    for a in 0..3 {
        if d[a].abs() < 1e-9 {
            if o[a] < b.min[a] || o[a] > b.max[a] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / d[a];
        let (mut t1, mut t2) = ((b.min[a] - o[a]) * inv, (b.max[a] - o[a]) * inv);
        if t1 > t2 {
            (t1, t2) = (t2, t1);
        }
        if t1 > near {
            near = t1;
            axis = a;
            sign = if d[a] > 0.0 { -1.0 } else { 1.0 };
        }
        far = if t2 < far { t2 } else { far };
        if near > far {
            return None;
        }
    }
    if far < 0.0 {
        return None;
    }
    let mut normal = [0.0; 3];
    normal[axis] = sign;
    Some((near.max(0.0), normal))
}
