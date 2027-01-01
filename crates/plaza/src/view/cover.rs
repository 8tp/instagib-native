//! What of a name stands behind a wall, as in the app's `hud/cover.rs`. The web game's names hang in the
//! world, where the depth of the picture cuts them. Ours lie on the picture, and are cut where the walls end
//! that everybody collides with.

use aim_ui::prelude::*;
use ig_sim::{Aabb, Vec3};

use crate::inside::signs::Lens;

/// Logical pixels from one line to the next along which is looked.
const LINE: f32 = 2.0;
/// A triangle that six planes have cut.
const MOST: usize = 9;

#[derive(Clone, Debug, Default)]
pub struct Cover {
    /// What may be in the way at all.
    near: Vec<Aabb>,
    /// From where to where a line is covered, and the one before it.
    lines: [Vec<[f32; 2]>; 2],
    open: Vec<Rect>,
}

impl Cover {
    /// The parts of `r` that can be seen if it hangs upright so far ahead.
    pub fn open<'a>(&mut self, lens: &Lens, (r, far): (Rect, f64), boxes: impl Iterator<Item = &'a Aabb>) -> &[Rect] {
        let (at, eye) = (|x: f32, y: f32| lens.there([x, y], far), lens.shot.at);
        let all = [eye, at(r.x, r.y), at(r.right(), r.y), at(r.x, r.bottom()), at(r.right(), r.bottom())];
        let (min, max) = all.iter().fold(([f64::MAX; 3], [f64::MIN; 3]), |(min, max), p| {
            (std::array::from_fn(|i| min[i].min(p[i])), std::array::from_fn(|i| max[i].max(p[i])))
        });
        let touches = |b: &&Aabb| {
            (0..3).all(|i| b.min[i] < max[i] && b.max[i] > min[i])
                // A wall that the eye is in hides nothing.
                && !(0..3).all(|i| b.min[i] - 0.01 < eye[i] && eye[i] < b.max[i] + 0.01)
        };
        self.near.clear();
        self.near.extend(boxes.filter(touches));
        self.open.clear();
        if self.near.is_empty() {
            self.open.push(r);
            return &self.open;
        }
        let count = (r.h / LINE).ceil().max(1.0);
        let high = r.h / count;
        for line in 0..=count as u32 {
            let y = r.y + high * line as f32;
            self.lines.swap(0, 1);
            self.lines[0].clear();
            let ends = [at(r.x, y), at(r.right(), y)];
            self.lines[0].extend(self.near.iter().filter_map(|b| covered(lens, ends, b)));
            if line > 0 {
                self.strip(r, y - high, high);
            }
        }
        &self.open
    }

    /// What no wall covers on the lines above and below it.
    fn strip(&mut self, r: Rect, y: f32, high: f32) {
        let mut x = r.x;
        while x < r.right() {
            let lines = self.lines.iter().flatten();
            // Half a pixel more than the wall: its edge is a soft one.
            if let Some(over) = lines.clone().find(|c| c[0] - 0.5 <= x && x < c[1] + 0.5) {
                x = over[1] + 0.5;
                continue;
            }
            let to = lines.map(|c| c[0] - 0.5).filter(|from| *from > x).fold(r.right(), f32::min);
            let same = |o: &&mut Rect| {
                (o.x - x).abs() < 0.01 && (o.right() - to).abs() < 0.01 && (o.bottom() - y).abs() < 0.01
            };
            match self.open.iter_mut().find(same) {
                Some(above) => above.h += high,
                None => self.open.push(rect(x, y, to - x, high)),
            }
            x = to;
        }
    }
}

/// From where to where on the page a box covers the line between those two, as seen from the eye.
fn covered(lens: &Lens, [a, b]: [Vec3; 2], with: &Aabb) -> Option<[f32; 2]> {
    let mut shape = ([[0.0; 3]; MOST], 3);
    shape.0[..3].copy_from_slice(&[lens.shot.at, a, b]);
    for axis in 0..3 {
        for (sign, edge) in [(1.0, with.min[axis]), (-1.0, with.max[axis])] {
            shape = cut(shape, |p| (p[axis] - edge) * sign);
        }
    }
    let (points, count) = shape;
    let ends = points[..count].iter().map(|p| lens.across(*p));
    let ends = ends.fold([f32::MAX, f32::MIN], |e, x| [e[0].min(x), e[1].max(x)]);
    (count > 2).then_some(ends)
}

/// The part of it where `inside` is not below nothing.
fn cut((points, count): ([Vec3; MOST], usize), inside: impl Fn(&Vec3) -> f64) -> ([Vec3; MOST], usize) {
    let (mut kept, mut n) = ([[0.0; 3]; MOST], 0);
    let mut keep = |p: Vec3| {
        if n < MOST {
            kept[n] = p;
            n += 1;
        }
    };
    for i in 0..count {
        let (p, next) = (points[i], points[(i + 1) % count]);
        let (here, there) = (inside(&p), inside(&next));
        if here >= 0.0 {
            keep(p);
        }
        if (here >= 0.0) != (there >= 0.0) {
            let k = here / (here - there);
            keep(std::array::from_fn(|i| p[i] + (next[i] - p[i]) * k));
        }
    }
    (kept, n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Shot;

    #[test]
    fn a_wall_cuts_a_name_where_it_ends() {
        let shot = Shot { at: [0.0, 1.0, 0.0], yaw: 0.0, pitch: 0.0, fov: 90.0 };
        let (lens, mut cover) = (Lens { shot, size: [1440.0, 810.0] }, Cover::default());
        let name = rect(620.0, 300.0, 200.0, 20.0);
        // Ten metres ahead, 405 pixels are ten metres.
        let wall = |x0: f64, x1: f64, y0: f64, y1: f64, z: f64| [Aabb::from_six([x0, y0, z - 1.0, x1, y1, z])];
        let mut open = |boxes: &[Aabb]| cover.open(&lens, (name, 10.0), boxes.iter()).to_vec();
        assert_eq!(open(&[]), [name]);
        assert_eq!(open(&wall(-50.0, 50.0, 0.0, 50.0, -12.0)), [name], "behind it");
        assert!(open(&wall(-50.0, 50.0, 0.0, 50.0, -5.0)).is_empty(), "in front of all of it");
        assert_eq!(open(&wall(-50.0, 50.0, -5.0, 0.5, -5.0)), [name], "below it");
        // Everything left of the middle.
        let right = open(&wall(-50.0, 0.0, 0.0, 50.0, -5.0));
        assert!(right.len() == 1 && (right[0].x - 720.5).abs() < 0.1 && right[0].right() == 820.0, "{right:?}");
        // A post in the middle leaves both ends.
        let post = open(&wall(-0.1, 0.1, 0.0, 50.0, -5.0));
        assert!(post.len() == 2 && post[0].right() < 720.0 && post[1].x > 720.0, "{post:?}");
    }
}
