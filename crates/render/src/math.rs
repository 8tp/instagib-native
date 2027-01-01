//! Matrices as the graphics card takes them: four columns.

pub type Mat4 = [[f32; 4]; 4];
pub type V3 = [f32; 3];

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn unit(a: V3) -> V3 {
    let long = dot(a, a).sqrt();
    a.map(|v| v / long)
}

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..4).map(|k| a[k][r] * b[c][k]).sum()))
}

/// Three rows of a matrix as a whole one.
pub fn from_rows(m: &[f32]) -> Mat4 {
    let row = |r: usize, c: usize| if r < 3 { m[r * 4 + c] } else { f32::from(u8::from(c == 3)) };
    std::array::from_fn(|c| std::array::from_fn(|r| row(r, c)))
}

/// Turned around x, then y, then z as three.js does with "XYZ", scaled, and moved.
pub fn placed(at: V3, [x, y, z]: V3, scale: f32) -> Mat4 {
    let ((a, b), (c, d), (e, f)) = ((x.cos(), x.sin()), (y.cos(), y.sin()), (z.cos(), z.sin()));
    let s = |v: f32| v * scale;
    [
        [s(c * e), s(a * f + b * e * d), s(b * f - a * e * d), 0.0],
        [s(-c * f), s(a * e - b * f * d), s(b * e + a * f * d), 0.0],
        [s(d), s(-b * c), s(a * c), 0.0],
        [at[0], at[1], at[2], 1.0],
    ]
}

/// A turn: x, y, z, w.
pub type Quat = [f32; 4];
pub const STILL: Quat = [0.0, 0.0, 0.0, 1.0];

pub fn plus(a: V3, b: V3, k: f32) -> V3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

pub fn minus(a: V3, b: V3) -> V3 {
    plus(a, b, -1.0)
}

pub fn mixed(a: V3, b: V3, k: f32) -> V3 {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

pub fn long(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// First `b`, then `a`.
pub fn both(a: Quat, b: Quat) -> Quat {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        ax * bw + aw * bx + ay * bz - az * by,
        ay * bw + aw * by + az * bx - ax * bz,
        az * bw + aw * bz + ax * by - ay * bx,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

pub fn undone([x, y, z, w]: Quat) -> Quat {
    [-x, -y, -z, w]
}

pub fn turned([x, y, z, w]: Quat, v: V3) -> V3 {
    let t = cross([x, y, z], v).map(|k| k * 2.0);
    plus(plus(v, t, w), cross([x, y, z], t), 1.0)
}

pub fn about(axis: V3, angle: f32) -> Quat {
    let (sin, cos) = (angle / 2.0).sin_cos();
    [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos]
}

/// Turned as three.js does with "YXZ".
pub fn yxz([x, y, z]: V3) -> Quat {
    let ((s1, c1), (s2, c2), (s3, c3)) = ((x / 2.0).sin_cos(), (y / 2.0).sin_cos(), (z / 2.0).sin_cos());
    [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3]
}

/// On the shortest way from `a` to `b`.
pub fn slerp(a: Quat, b: Quat, k: f32) -> Quat {
    let along: f32 = (0..4).map(|i| a[i] * b[i]).sum();
    let (along, b) = if along < 0.0 { (-along, b.map(|v| -v)) } else { (along, b) };
    let (mut p, mut q) = (1.0 - k, k);
    if along < 0.9995 {
        let angle = along.acos();
        let sin = angle.sin();
        (p, q) = ((p * angle).sin() / sin, (q * angle).sin() / sin);
    }
    let sum: Quat = std::array::from_fn(|i| a[i] * p + b[i] * q);
    let long = sum.iter().map(|v| v * v).sum::<f32>().sqrt();
    sum.map(|v| v / long)
}

/// The turn that takes the axes to these three.
pub fn to_axes(x: V3, y: V3, z: V3) -> Quat {
    let trace = x[0] + y[1] + z[2];
    if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        [(y[2] - z[1]) * s, (z[0] - x[2]) * s, (x[1] - y[0]) * s, 0.25 / s]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = 2.0 * (1.0 + x[0] - y[1] - z[2]).sqrt();
        [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    } else if y[1] > z[2] {
        let s = 2.0 * (1.0 + y[1] - x[0] - z[2]).sqrt();
        [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    } else {
        let s = 2.0 * (1.0 + z[2] - x[0] - y[1]).sqrt();
        [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
    }
}

/// Scaled, turned and moved.
pub fn turn_of(m: &Mat4) -> Quat {
    let axis = |i: usize| unit([m[i][0], m[i][1], m[i][2]]);
    to_axes(axis(0), axis(1), axis(2))
}

pub fn set(at: V3, turn: Quat, scale: f32) -> Mat4 {
    let axis = |v: V3| {
        let [x, y, z] = turned(turn, v);
        [x * scale, y * scale, z * scale, 0.0]
    };
    [axis([1.0, 0.0, 0.0]), axis([0.0, 1.0, 0.0]), axis([0.0, 0.0, 1.0]), [at[0], at[1], at[2], 1.0]]
}

/// The first three rows of a matrix, as shaders take them.
pub fn rows(m: &Mat4) -> [[f32; 4]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| m[c][r]))
}

pub fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// The share of the way to a goal that is gone in `dt`, however it is cut into frames.
pub fn eased(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}
