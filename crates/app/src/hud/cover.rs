//! What of a name stands behind a wall. The web game's names hang in the world, where the depth of the
//! picture cuts them. Ours lie on the picture, so that their letters stay sharp, and are cut here: exactly
//! where the walls end that everybody collides with, as it is in this very frame.

use aim_ui::prelude::*;
use ig_sim::{Aabb, Vec3};

use super::Camera;

/// Logical pixels from one line to the next along which is looked.
const LINE: f32 = 2.0;
/// A triangle that six planes have cut.
const MOST: usize = 9;

pub struct Cover {
    /// What may be in the way at all.
    near: Vec<Aabb>,
    /// From where to where a line is covered, and the one before it.
    lines: [Vec<[f32; 2]>; 2],
    open: Vec<Rect>,
}

impl Default for Cover {
    /// With room for more than there is between two people anywhere.
    fn default() -> Cover {
        let line = || Vec::with_capacity(64);
        Cover { near: Vec::with_capacity(64), lines: [line(), line()], open: Vec::with_capacity(64) }
    }
}

impl Cover {
    /// The parts of `r` that can be seen if it hangs upright `deep` metres ahead. `size`: of the window.
    pub fn open<'a>(
        &mut self,
        (camera, size): (&Camera, Vec2),
        (r, deep): (Rect, f32),
        boxes: impl Iterator<Item = &'a Aabb>,
    ) -> &[Rect] {
        let at = |x: f32, y: f32| camera.at([x - size.x / 2.0, size.y / 2.0 - y], size.y, deep);
        let corners = [at(r.x, r.y), at(r.right(), r.y), at(r.x, r.bottom()), at(r.right(), r.bottom())];
        let all = corners.iter().chain([&camera.eye]);
        let (min, max) = all.fold(([f64::MAX; 3], [f64::MIN; 3]), |(min, max), p| {
            (std::array::from_fn(|i| min[i].min(p[i])), std::array::from_fn(|i| max[i].max(p[i])))
        });
        let touches = |b: &&Aabb| {
            (0..3).all(|i| b.min[i] < max[i] && b.max[i] > min[i])
                // A wall that the camera is in hides nothing.
                && !(0..3).all(|i| b.min[i] - 0.01 < camera.eye[i] && camera.eye[i] < b.max[i] + 0.01)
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
            for b in &self.near {
                if let Some(covered) = covered(camera, ends, b) {
                    self.lines[0].push(covered.map(|k| size.x / 2.0 + k * size.y / 2.0));
                }
            }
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

/// From where to where a box covers the line between those two, as seen from the eye: to the right of the
/// middle, in halves of the picture's height.
fn covered(camera: &Camera, [a, b]: [Vec3; 2], with: &Aabb) -> Option<[f32; 2]> {
    let mut shape = ([[0.0; 3]; MOST], 3);
    shape.0[..3].copy_from_slice(&[camera.eye, a, b]);
    for axis in 0..3 {
        for (sign, edge) in [(1.0, with.min[axis]), (-1.0, with.max[axis])] {
            shape = cut(shape, |p| (p[axis] - edge) * sign);
        }
    }
    let (points, count) = shape;
    let mut ends = [f32::MAX, f32::MIN];
    for p in &points[..count] {
        let [right, _, ahead] = camera.sees(*p);
        let k = right / ahead.max(1e-4) / camera.half;
        ends = [ends[0].min(k), ends[1].max(k)];
    }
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
    use ig_render::View;
    use ig_sim::nearest_wall;

    use super::*;

    const SIZE: Vec2 = vec2(1440.0, 810.0);

    fn area(open: &[Rect]) -> f32 {
        open.iter().map(|r| r.w * r.h).sum()
    }

    #[test]
    fn a_wall_cuts_a_name_where_it_ends() {
        let view = View { eye: [0.0, 1.0, 0.0], yaw: 0.0, pitch: 0.0, fov: 90f32.to_radians() };
        let (camera, mut cover) = (Camera::new(&view), Cover::default());
        let name = rect(620.0, 300.0, 200.0, 20.0);
        // Ten metres ahead, 405 pixels are ten metres.
        let wall = |x0: f64, x1: f64, y0: f64, y1: f64, z: f64| [Aabb::from_six([x0, y0, z - 1.0, x1, y1, z])];
        let mut open = |boxes: &[Aabb]| cover.open((&camera, SIZE), (name, 10.0), boxes.iter()).to_vec();
        assert_eq!(open(&[]), [name]);
        assert_eq!(open(&wall(-50.0, 50.0, 0.0, 50.0, -12.0)), [name], "behind it");
        assert!(open(&wall(-50.0, 50.0, 0.0, 50.0, -5.0)).is_empty(), "in front of all of it");
        assert_eq!(open(&wall(-50.0, 50.0, -5.0, 0.5, -5.0)), [name], "below it");
        // Everything left of the middle. The far edge of the wall is the one in the way.
        let right = open(&wall(-50.0, 0.0, 0.0, 50.0, -5.0));
        assert!(right.len() == 1 && (right[0].x - 720.5).abs() < 0.1 && right[0].right() == 820.0, "{right:?}");
        // A post in the middle leaves both ends.
        let post = open(&wall(-0.1, 0.1, 0.0, 50.0, -5.0));
        assert_eq!(post.len(), 2);
        assert!(post[0].right() < 720.0 && post[1].x > 720.0);
        // The top of a wall, with what is above it.
        let above = open(&wall(-50.0, 50.0, 0.0, 1.0 + 1.2, -5.0));
        assert!(above.len() == 1 && above[0].y == 300.0 && (area(&above) / 200.0 - 7.8).abs() < 2.1, "{above:?}");
    }

    /// Point by point as a shot would go there, from many places of a real map.
    #[test]
    fn nothing_shows_where_a_wall_is_in_between() {
        let world = crate::world::World::load("containeryard").unwrap();
        let (mut cover, mut dice) = (Cover::default(), crate::bots::Dice::new(5));
        let (mut cut, mut points) = (0, 0);
        for from in &world.arena.spawns {
            for to in world.arena.spawns.iter().filter(|s| *s != from) {
                let eye: Vec3 = [from[0], from[1] + 1.6, from[2]];
                let d: Vec3 = std::array::from_fn(|i| to[i] + [0.0, 2.0, 0.0][i] - eye[i]);
                let (yaw, pitch) = ((-d[0]).atan2(-d[2]), d[1].atan2(d[0].hypot(d[2])));
                let (yaw, pitch) = (yaw as f32 + 0.3, pitch as f32 - 0.1);
                let camera = Camera::new(&View { eye: eye.map(|v| v as f32), yaw, pitch, fov: 1.2 });
                let [x, y, deep] = camera.sees(std::array::from_fn(|i| eye[i] + d[i]));
                let k = SIZE.y / 2.0 / camera.half / deep;
                let name = rect(SIZE.x / 2.0 + x * k - 70.0, SIZE.y / 2.0 - y * k - 20.0, 140.0, 24.0);
                let open = cover.open((&camera, SIZE), (name, deep), world.walls.iter()).to_vec();
                cut += i32::from(!open.is_empty() && open != [name]);
                for _ in 0..40 {
                    let p = vec2(name.x + name.w * dice.roll() as f32, name.y + name.h * dice.roll() as f32);
                    let at = camera.at([p.x - SIZE.x / 2.0, SIZE.y / 2.0 - p.y], SIZE.y, deep);
                    let way: Vec3 = std::array::from_fn(|i| at[i] - camera.eye[i]);
                    let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
                    let wall = nearest_wall(camera.eye, way.map(|v| v / far), &world.walls);
                    let hidden = wall.is_some_and(|w| w.0 < far - 0.01);
                    let shows = open.iter().any(|r| r.contains(p));
                    // A wall may hide up to a line more than it covers, never less than all but a line.
                    let near = |by: f32| open.iter().any(|r| r.inset(by).contains(p));
                    assert!(!(hidden && shows && near(LINE)), "{from:?} {to:?} {p:?}");
                    points += i32::from(!hidden && !shows && near(-LINE - 1.0));
                }
            }
        }
        assert!(cut > 10, "{cut}");
        assert!(points < 60, "{points} that could be seen were not");
    }
}
