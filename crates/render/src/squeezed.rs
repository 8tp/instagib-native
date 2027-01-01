//! Meshes as `tools/export/squeeze.ts` packs them: 16 bytes a corner, one list after the other, and
//! a table of what the corners are made of.

use std::collections::HashMap;

use ig_pack::{Pack, Part};
use serde::Deserialize;

use crate::looks::Squeezed;

pub struct Corner {
    pub at: [f32; 3],
    pub normal: [f32; 3],
    /// Eight numbers of its kind.
    pub row: [f32; 8],
    /// Of its own.
    pub bits: u16,
}

/// The square a sphere was unfolded onto, folded again.
fn folded(u: f32, v: f32) -> [f32; 3] {
    let z = 1.0 - u.abs() - v.abs();
    let over = (-z).max(0.0);
    let pull = |k: f32| if k >= 0.0 { k - over } else { k + over };
    let (x, y) = (pull(u), pull(v));
    let long = (x * x + y * y + z * z).sqrt().max(1e-6);
    [x / long, y / long, z / long]
}

pub fn unpacked<T: serde::de::DeserializeOwned>(pack: &Pack<T>, mesh: &Squeezed) -> (Vec<Corner>, Vec<u32>) {
    let numbers = pack.shorts(mesh.vertices);
    let count = numbers.len() / 8;
    let table = pack.floats(mesh.table).as_chunks::<8>().0;
    let span = table[0][0] / 32767.0;
    let corner = |i: usize| {
        let n = |k: usize| numbers[k * count + i];
        let part = |k: usize| f32::from(n(k)) / 32767.0;
        Corner {
            at: [0, 1, 2].map(|k| f32::from(n(k)) * span),
            normal: folded(part(4), part(5)),
            row: table[usize::from(n(6).cast_unsigned())],
            bits: n(7).cast_unsigned(),
        }
    };
    let indices = match mesh.indices {
        Some(part) => pack.words(part).to_vec(),
        None => (0..mesh.count).collect(),
    };
    ((0..count).map(corner).collect(), indices)
}

/// One mesh in several shapes, as `tools/export/variants.ts` packs it.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Variants {
    grid: f32,
    folds: f32,
    corners: usize,
    pub indices: usize,
    /// How many of the indices always belong to it.
    pub solid: u32,
    members: usize,
    numbers: Part,
    table: Part,
}

pub fn variant<T: serde::de::DeserializeOwned>(pack: &Pack<T>, m: &Variants, member: usize) -> (Vec<Corner>, Vec<u32>) {
    let bytes = pack.bytes(m.numbers);
    // Every list has its low bytes first, then its high ones.
    let number = |from: usize, count: usize, i: usize| i16::from_le_bytes([bytes[from + i], bytes[from + count + i]]);
    let mut came = 0;
    let index = |i: usize| {
        let back = number(0, m.indices, i);
        came += u32::from(back == 0);
        // 0 is a corner that was not there before; the others say how many came since.
        if back == 0 { came - 1 } else { came - u32::from(back.cast_unsigned()) }
    };
    let indices = (0..m.indices).map(index).collect();
    // Differences from one corner to the next.
    let list = |which: usize| {
        let from = (m.indices + which * m.corners) * 2;
        (0..m.corners).scan(0i32, move |sum, i| {
            *sum += i32::from(number(from, m.corners, i));
            Some(*sum)
        })
    };
    let table = pack.floats(m.table).as_chunks::<8>().0;
    let mut corners: Vec<[i32; 5]> = vec![[0; 5]; m.corners];
    // Each shape but the first is told by how far it is from that.
    let shapes = [0, member];
    for shape in &shapes[..1 + usize::from(member > 0)] {
        for k in 0..5 {
            for (corner, v) in corners.iter_mut().zip(list(1 + shape * 5 + k)) {
                corner[k] += v;
            }
        }
    }
    debug_assert!(member < m.members);
    let corner = |([x, y, z, u, v], kind): ([i32; 5], i32)| Corner {
        at: [x, y, z].map(|v| v as f32 / m.grid),
        normal: folded(u as f32 / m.folds, v as f32 / m.folds),
        row: table[kind as usize],
        bits: 0,
    };
    (corners.into_iter().zip(list(0)).map(corner).collect(), indices)
}

/// Corners that are the same become one: the graphics card works each out once.
pub fn welded<const N: usize>(floats: &[f32]) -> (Vec<[f32; N]>, Vec<u32>) {
    let mut seen = HashMap::new();
    let mut corners = Vec::new();
    let all = floats.as_chunks::<N>().0;
    let indices = all.iter().map(|c| {
        *seen.entry(c.map(f32::to_bits)).or_insert_with(|| {
            corners.push(*c);
            corners.len() as u32 - 1
        })
    });
    let indices = indices.collect();
    (corners, indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_direction_survives_the_square() {
        // `unfolded` of squeeze.ts for (0.48, -0.6, -0.64).
        let (x, y, z) = (0.48f32, -0.6f32, -0.64f32);
        let long = x.abs() + y.abs() + z.abs();
        let (u, v) = (x / long, y / long);
        let square = ((1.0 - v.abs()) * u.signum(), (1.0 - u.abs()) * v.signum());
        let back = folded(square.0, square.1);
        for (a, b) in back.iter().zip([x, y, z]) {
            assert!((a - b).abs() < 1e-5, "{back:?}");
        }
    }
}
