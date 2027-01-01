//! Flat shapes that stand and tumble in the street: each is a rectangle laid on the page by three of
//! its corners. Near things are a little wrong at their far corners; they are small.

use aim_ui::draw::Painter;
use aim_ui::prelude::*;

use super::eye::{V3, View, add, times};

/// A turn: where the three axes of the thing point.
pub type Turn = [V3; 3];

fn times3(a: Turn, b: Turn) -> Turn {
    b.map(|c| add(add(times(a[0], c[0]), times(a[1], c[1])), times(a[2], c[2])))
}

fn around(axis: usize, angle: f32) -> Turn {
    let (s, c) = angle.sin_cos();
    match axis {
        0 => [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]],
        1 => [[c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c]],
        _ => [[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]],
    }
}

/// The order three.js calls "XYZ", and "YXZ".
pub fn turn(by: V3) -> Turn {
    times3(times3(around(0, by[0]), around(1, by[1])), around(2, by[2]))
}

pub fn turn_yxz(by: V3) -> Turn {
    times3(times3(around(1, by[1]), around(0, by[0])), around(2, by[2]))
}

/// A point of the thing, in the street.
pub fn of(at: V3, t: &Turn, p: V3) -> V3 {
    add(at, add(add(times(t[0], p[0]), times(t[1], p[1])), times(t[2], p[2])))
}

/// Lays `w` by `h` logical pixels so that their corners come to lie at these three places.
pub fn lay(tl: Vec2, tr: Vec2, bl: Vec2, w: f32, h: f32) -> Affine {
    let (x, y) = ((tr - tl) * (1.0 / w), (bl - tl) * (1.0 / h));
    Affine { a: x.x, b: x.y, c: y.x, d: y.y, tx: tl.x, ty: tl.y }
}

/// The same in other light.
pub fn shaded(c: Color, k: f32) -> Color {
    Color { r: (c.r * k).min(1.0), g: (c.g * k).min(1.0), b: (c.b * k).min(1.0), a: c.a }
}

/// Two colours, mixed as light is.
pub fn mixed(a: Color, b: Color, k: f32) -> Color {
    let mix = |a: f32, b: f32| (a.powf(2.2) * (1.0 - k) + b.powf(2.2) * k).powf(1.0 / 2.2);
    Color { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: a.a }
}

/// How much light falls on a side that looks this way: the evening sun from the left, over the
/// shoulder of whoever looks on.
pub fn lit(normal: V3) -> f32 {
    let sun = normal[0] * -0.33 + normal[1] * 0.75 + normal[2] * 0.57;
    0.5 + 0.55 * sun.max(0.0)
}

/// A box. `half`: half of its width, height and depth.
pub fn solid(p: &mut Painter, view: &View, at: V3, t: &Turn, half: V3, color: Color) {
    let eye = add(view.pos, times(at, -1.0));
    if view.deep(at) < 0.3 {
        return;
    }
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let toward = t[axis][0] * eye[0] + t[axis][1] * eye[1] + t[axis][2] * eye[2];
        if toward.abs() <= half[axis] {
            continue;
        }
        let side = toward.signum();
        let corner = |a: f32, b: f32| {
            let mut c = [0.0; 3];
            (c[axis], c[u], c[v]) = (side * half[axis], a * half[u], b * half[v]);
            view.on(of(at, t, c)).0
        };
        let light = lit(times(t[axis], side));
        // A quarter at each corner, well over the middle: so its edges may lean as they do.
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let m = lay(corner(a, b), corner(0.0, b), corner(a, 0.0), 16.0, 16.0);
            p.transformed(m, |p| p.fill(rect(0.0, 0.0, 22.0, 22.0), shaded(color, light)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turned_things_point_where_three_js_has_them() {
        // `new Vector3(0, 0, 1).applyEuler(new Euler(.3, .5, .7, order))`.
        let near = |a: V3, b: V3| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3);
        let (x, y): (f32, f32) = (0.3, 0.5);
        let xyz = [y.sin(), -x.sin() * y.cos(), x.cos() * y.cos()];
        assert!(near(turn([x, y, 0.7])[2], xyz), "{:?}", turn([x, y, 0.7])[2]);
        let yxz = [y.sin() * x.cos(), -x.sin(), y.cos() * x.cos()];
        assert!(near(turn_yxz([x, y, 0.7])[2], yxz), "{:?}", turn_yxz([x, y, 0.7])[2]);
    }

    #[test]
    fn a_rectangle_lies_on_its_corners() {
        let (a, b, c) = (vec2(10.0, 5.0), vec2(90.0, 25.0), vec2(0.0, 65.0));
        let m = lay(a, b, c, 200.0, 100.0);
        for (at, want) in [((0.0, 0.0), a), ((200.0, 0.0), b), ((0.0, 100.0), c)] {
            assert!((m.apply(vec2(at.0, at.1)) - want).length() < 1e-3);
        }
    }
}
