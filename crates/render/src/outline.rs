//! The line around every enemy, in the colour a player picked and as wide as they like: the body once
//! more, seen from behind and blown up by so many pixels, drawn before the body itself covers all of it
//! but the rim. Walls hide it as they hide the body, and it hides nothing.

use std::collections::HashMap;

use aim_gpu::Gpu;

use crate::make::{Blend, Kind, Manner, buffer};
use crate::math::{V3, cross, dot, unit};

/// Just under what begins to glow, or the line would be a cloud.
const BRIGHTEST: f32 = 1.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    /// As the screen is to show it, in linear numbers.
    pub color: [f32; 3],
    /// In pixels of the picture that is drawn.
    pub width: f32,
}

/// Behind what is nearer, from behind, and nothing is behind it.
pub const LINE: Kind = Kind::Own(Manner {
    blend: Blend::Covers,
    cull: Some(wgpu::Face::Front),
    writes_depth: false,
    compare: wgpu::CompareFunction::GreaterEqual,
    lies_on: false,
});
/// A cape has no behind.
pub const SHEET: Kind = Kind::Own(Manner {
    blend: Blend::Covers,
    cull: None,
    writes_depth: false,
    compare: wgpu::CompareFunction::GreaterEqual,
    lies_on: false,
});
/// A cape's line is the cape itself, moved so many ways.
pub const WAYS: u32 = 8;

pub const CORNER: wgpu::VertexBufferLayout = wgpu::VertexBufferLayout {
    array_stride: 7 * 4,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 4 => Uint32],
};

/// A body whose plates hold together when it is blown up.
pub struct Hull {
    corners: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

/// Where a corner is, where it goes when the body is blown up, and its bone.
type Joint = ([f32; 3], [f32; 3], u32);

/// `corners`: 14 words each, as `figures::CORNER` has them, three to a triangle. Corners in one place on
/// one bone become one, which goes the way the faces around it look on average, each by its angle there.
fn joints(corners: &[[u32; 14]]) -> (Vec<Joint>, Vec<u32>) {
    let at = |c: &[u32; 14]| [0, 1, 2].map(|i| f32::from_bits(c[i]));
    let mut known = HashMap::with_capacity(corners.len() / 4);
    let mut joints: Vec<Joint> = Vec::with_capacity(corners.len() / 4);
    let indices: Vec<u32> = corners
        .iter()
        .map(|c| {
            let (place, bone) = (at(c), c[13] & 31);
            *known.entry((place.map(|v| (v * 1e4).round() as i32), bone)).or_insert_with(|| {
                joints.push((place, [0.0; 3], bone));
                joints.len() as u32 - 1
            })
        })
        .collect();
    for (three, which) in corners.as_chunks::<3>().0.iter().zip(indices.as_chunks::<3>().0) {
        let p = [0, 1, 2].map(|i| at(&three[i]));
        let side = |from: usize, to: usize| -> V3 { std::array::from_fn(|i| p[to][i] - p[from][i]) };
        let n = cross(side(0, 1), side(0, 2));
        if dot(n, n) < 1e-14 {
            continue;
        }
        let n = unit(n);
        for i in 0..3 {
            let (a, b) = (side(i, (i + 1) % 3), side(i, (i + 2) % 3));
            let long = (dot(a, a) * dot(b, b)).sqrt();
            if long >= 1e-12 {
                let angle = (dot(a, b) / long).clamp(-1.0, 1.0).acos();
                let way = &mut joints[which[i] as usize].1;
                *way = std::array::from_fn(|k| way[k] + n[k] * angle);
            }
        }
    }
    for (_, way, _) in &mut joints {
        *way = if dot(*way, *way) < 1e-12 { [0.0; 3] } else { unit(*way) };
    }
    (joints, indices)
}

impl Hull {
    pub fn new(gpu: &Gpu, corners: &[u32]) -> Hull {
        let (joints, mut indices) = joints(corners.as_chunks::<14>().0);
        // What has no area is no triangle.
        let whole = |t: &[u32; 3]| t[0] != t[1] && t[1] != t[2] && t[2] != t[0];
        indices = indices.as_chunks::<3>().0.iter().copied().filter(whole).flatten().collect();
        let flat = joints
            .iter()
            .flat_map(|(at, way, bone)| at.iter().chain(way).map(|v| v.to_bits()).chain([*bone]))
            .collect::<Vec<u32>>();
        Hull {
            corners: buffer(gpu, "hull", wgpu::BufferUsages::VERTEX, &flat),
            indices: buffer(gpu, "hull", wgpu::BufferUsages::INDEX, &indices),
            count: indices.len() as u32,
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass, who: std::ops::Range<u32>) {
        pass.set_vertex_buffer(0, self.corners.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.count, 0, who);
    }
}

type Rows = [[f64; 3]; 3];

fn times(m: &Rows, v: [f64; 3]) -> [f64; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

fn inverse(m: &Rows) -> Rows {
    let part = |r: usize, c: usize| {
        let (r1, r2, c1, c2) = ((r + 1) % 3, (r + 2) % 3, (c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let size: f64 = (0..3).map(|c| m[0][c] * part(0, c)).sum();
    std::array::from_fn(|r| std::array::from_fn(|c| part(c, r) / size))
}

/// The light that the film curve (`film` in post.wgsl) turns into this colour: otherwise red would
/// come out orange.
pub fn light_of(color: [f32; 3], exposure: f32) -> [f32; 3] {
    const TO_CURVE: Rows = [[0.59719, 0.35458, 0.04823], [0.076, 0.90834, 0.01566], [0.0284, 0.13383, 0.83777]];
    const TO_SCREEN: Rows =
        [[1.60475, -0.53108, -0.07367], [-0.10208, 1.10813, -0.00605], [-0.00327, -0.07276, 1.07602]];
    let back = |y: f64| {
        let y = y.clamp(0.0, 0.98);
        let (a, b, c) = (1.0 - 0.983729 * y, 0.0245786 - 0.432951 * y, -(0.000090537 + 0.238081 * y));
        (-b + (b * b - 4.0 * a * c).max(0.0).sqrt()) / (2.0 * a)
    };
    let curve = times(&inverse(&TO_SCREEN), color.map(f64::from)).map(back);
    let light = times(&inverse(&TO_CURVE), curve).map(|v| (v * 0.6 / f64::from(exposure.max(0.05))).max(0.0) as f32);
    let peak = light.iter().copied().fold(1e-6, f32::max);
    light.map(|v| if peak > BRIGHTEST { v * BRIGHTEST / peak } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As post.wgsl does it.
    fn film(light: [f32; 3], exposure: f32) -> [f32; 3] {
        let v = light.map(|v| v * exposure / 0.6);
        let to = |m: [[f32; 3]; 3], v: [f32; 3]| m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2]);
        let v = to([[0.59719, 0.35458, 0.04823], [0.076, 0.90834, 0.01566], [0.0284, 0.13383, 0.83777]], v);
        let c = v.map(|v| (v * (v + 0.0245786) - 0.000090537) / (v * (0.983729 * v + 0.432951) + 0.238081));
        to([[1.60475, -0.53108, -0.07367], [-0.10208, 1.10813, -0.00605], [-0.00327, -0.07276, 1.07602]], c)
            .map(|v| v.clamp(0.0, 1.0))
    }

    #[test]
    fn the_line_has_the_colour_that_was_picked() {
        for color in [[0.3, 0.05, 0.02], [0.02, 0.3, 0.08], [0.1, 0.1, 0.4], [0.25, 0.25, 0.25]] {
            for exposure in [0.8, 1.0, 1.3] {
                let seen = film(light_of(color, exposure), exposure);
                assert!((0..3).all(|i| (seen[i] - color[i]).abs() < 0.01), "{color:?} is {seen:?}");
            }
        }
        // The one it comes in, #ff2bd6, is at the edge of what the curve can make.
        let (pink, seen) = ([1.0, 0.024, 0.672], film(light_of([1.0, 0.024, 0.672], 1.0), 1.0));
        assert!((0..3).all(|i| (seen[i] - pink[i]).abs() < 0.1), "{seen:?}");
        // White would glow; it stays as bright as a line may be.
        assert!(light_of([1.0; 3], 1.0).iter().all(|v| *v <= BRIGHTEST + 1e-6));
    }

    #[test]
    fn a_blown_up_box_stays_a_box() {
        // Six faces of two triangles whose corners each know only their own face.
        let corner = |p: [f32; 3]| {
            let mut c = [0u32; 14];
            (0..3).for_each(|i| c[i] = (p[i] - 0.5).to_bits());
            c[13] = 7 | 64;
            c
        };
        let mut all = Vec::new();
        for axis in 0..3 {
            for side in [0.0, 1.0] {
                let at = |u: f32, v: f32| {
                    let mut p = [0.0; 3];
                    (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (side, u, v);
                    corner(p)
                };
                let [a, b, c, d] = [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)];
                all.extend(if side == 1.0 { [a, b, c, a, c, d] } else { [a, c, b, a, d, c] });
            }
        }
        let (joints, indices) = joints(&all);
        assert_eq!((joints.len(), indices.len()), (8, 36));
        for (at, way, bone) in joints {
            assert_eq!(bone, 7);
            let long = 3f32.sqrt() * 0.5;
            assert!((0..3).all(|i| (way[i] - at[i] / long).abs() < 1e-3), "{at:?} goes {way:?}");
        }
    }
}
