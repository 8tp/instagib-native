//! Points, angles and curves, as the web's replays count them.

use std::f64::consts::{PI, TAU};

use ig_sim::Vec3;

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] + b[i])
}

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    std::array::from_fn(|i| a[i] - b[i])
}

pub fn along(p: Vec3, d: Vec3, k: f64) -> Vec3 {
    std::array::from_fn(|i| p[i] + d[i] * k)
}

pub fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

pub fn between(a: Vec3, b: Vec3, k: f64) -> Vec3 {
    std::array::from_fn(|i| mix(a[i], b[i], k))
}

pub fn len(d: Vec3) -> f64 {
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

pub fn far(a: Vec3, b: Vec3) -> f64 {
    len(sub(b, a))
}

pub fn up(p: Vec3, by: f64) -> Vec3 {
    [p[0], p[1] + by, p[2]]
}

/// 0 at `from`, 1 at `to`, and no more than that.
pub fn ramp(x: f64, from: f64, to: f64) -> f64 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

pub fn smooth(x: f64) -> f64 {
    x * x * (3.0 - 2.0 * x)
}

pub fn smoother(x: f64) -> f64 {
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// The same way, as the shortest turn.
pub fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// The turn from `a` to `b`.
pub fn turn(a: f64, b: f64) -> f64 {
    let d = b - a;
    if d.abs() <= PI { d } else { d - TAU * (d / TAU).round() }
}

/// How much of the way is gone after `dt` seconds, at any frame rate.
pub fn share(k: f64, dt: f64) -> f64 {
    1.0 - (-k * dt).exp()
}
