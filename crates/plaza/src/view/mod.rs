//! Where the picture is taken from: over the shoulder, from the side of two who trade, behind a seat, at
//! a car. Turns are in radians, 0 looks to -z; an eye is a place, a yaw, a pitch and how much it sees.

pub mod car;
pub mod cover;
pub mod facing;
pub mod pair;
pub mod seat;
pub mod shoulder;
pub mod swing;
pub mod trade;

use ig_sim::{Aabb, Vec3, ray_box};

pub use std::f64::consts::PI;
const DEG: f64 = PI / 180.0;
/// The eyes over the feet.
pub const EYE: f64 = 1.6;

/// One picture. `fov`: up and down, in degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shot {
    pub at: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub fov: f64,
}

pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

pub fn mixed(a: Vec3, b: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| mix(a[i], b[i], t))
}

/// From `from` to `to`, the same way whatever the frames are like.
pub fn eased(from: f64, to: f64, rate: f64, dt: f64) -> f64 {
    from + (to - from) * (1.0 - (-rate * dt).exp())
}

pub fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// An angle between half a turn to one side and half a turn to the other.
pub fn round(a: f64) -> f64 {
    a - (a / (PI * 2.0)).round() * PI * 2.0
}

/// How far on the floor.
pub fn flat(a: Vec3, b: Vec3) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

pub fn raised(p: Vec3, up: f64) -> Vec3 {
    [p[0], p[1] + up, p[2]]
}

pub fn along(o: Vec3, d: Vec3, t: f64) -> Vec3 {
    std::array::from_fn(|i| o[i] + d[i] * t)
}

pub fn len(v: Vec3) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

pub fn minus(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

/// The yaw somebody at `a` has who looks at `b`.
pub fn towards(a: Vec3, b: Vec3) -> f64 {
    (a[0] - b[0]).atan2(a[2] - b[2])
}

pub fn way_of(yaw: f64, pitch: f64) -> Vec3 {
    [-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()]
}

/// Nothing stands between the two points.
pub fn clear_line(boxes: &[Aabb], a: Vec3, b: Vec3) -> bool {
    let way = minus(b, a);
    let far = len(way);
    if far < 1e-3 {
        return true;
    }
    let dir = way.map(|v| v / far);
    !boxes.iter().any(|b| ray_box(a, dir, b).is_some_and(|t| t < far - 0.05))
}

/// The boxes that reach within `r` of a place.
pub fn near(boxes: &[Aabb], o: Vec3, r: f64) -> Vec<Aabb> {
    let by = |b: &&Aabb| (0..3).all(|i| b.min[i] < o[i] + r && b.max[i] > o[i] - r);
    boxes.iter().filter(by).copied().collect()
}

pub(crate) fn tan(fov: f64) -> f64 {
    (fov * DEG / 2.0).tan()
}
