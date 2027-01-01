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
