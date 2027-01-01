//! `src/game/hill/marker.ts`: where the lines of a hill lie and how far its column goes up.

use bytemuck::{Pod, Zeroable};
use ig_pack::HillSpec;
use ig_sim::Aabb;

/// The line, and the dark on both sides of it, so that white reads on a white roof. In metres, as all
/// of these.
const WIDE: f64 = 0.16;
const RIM: f64 = 0.05;
/// The room it has to stay a point and a half wide from far away.
const BAND: f64 = 0.7;
const LIFT: f64 = 0.025;
/// The pieces it is laid in, so that it climbs a crate or a step.
const STEP: f64 = 0.25;
/// The column begins so far over the floor.
const HEAD_ROOM: f64 = 4.2;
const TALL: f64 = 36.0;
/// Its radius at most.
const THIN: f64 = 0.3;
/// The next one's: how high, its pieces, and what is left out between them.
const NEXT_TALL: f64 = 16.0;
const DASH: f64 = 1.1;
const GAP: f64 = 0.9;
/// The seconds may come down as far as this.
const ON_HEAD: f64 = 2.1;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Corner {
    pub at: [f32; 3],
    /// Of the edge: whether it stands, and how high up this is. Of a column: which way out from its
    /// middle.
    pub more: [f32; 2],
    /// 0 edge, 1 column, 2 column in dashes.
    pub kind: f32,
}

impl Corner {
    pub const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: 6 * 4,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
    };
}

/// The floor at a point of the hill: the highest thing there that still counts as on it.
fn floor_at(boxes: &[Aabb], h: &HillSpec, x: f64, z: f64) -> Option<f64> {
    let there = boxes.iter().filter(|b| x >= b.min[0] && x <= b.max[0] && z >= b.min[2] && z <= b.max[2]);
    there.map(|b| b.max[1]).filter(|y| *y > h.at[1] - 0.7 && *y < h.at[1] + 3.0).reduce(f64::max)
}

/// Flat pieces from just outside the edge to some way inside, in which the line is drawn, and a low
/// strip standing on it. In dashes every other metre is left out, and nothing stands.
pub fn edge(boxes: &[Aabb], h: &HillSpec, dashes: bool) -> Vec<Corner> {
    let (mut flat, mut strip) = (Vec::new(), Vec::new());
    let [hx, _, hz] = h.at;
    for side in [1.0, -1.0] {
        for along_x in [true, false] {
            let (len, at) =
                if along_x { (h.size[0], side * h.size[1] / 2.0) } else { (h.size[1], side * h.size[0] / 2.0) };
            let n = (len / STEP).round() as usize;
            let (out, into) = (at + side * RIM, at - side * BAND);
            let (lo, hi) = (out.min(into), out.max(into));
            let line = at - side * WIDE / 2.0;
            for i in 0..n {
                let s = -len / 2.0 + i as f64 * len / n as f64;
                let e = s + len / n as f64;
                if dashes && ((s + len / 2.0) / 0.75).floor() as i64 % 2 != 0 {
                    continue;
                }
                let m = (s + e) / 2.0;
                let (x, z) = if along_x { (hx + m, hz + line) } else { (hx + line, hz + m) };
                // Over the edge of the building there is nothing to lie on.
                let Some(floor) = floor_at(boxes, h, x, z) else { continue };
                let y = floor + LIFT;
                let corner =
                    |x: f64, z: f64, more: [f32; 2]| Corner { at: [x, y, z].map(|v| v as f32), more, kind: 0.0 };
                let [x0, x1, z0, z1] =
                    if along_x { [hx + s, hx + e, hz + lo, hz + hi] } else { [hx + lo, hx + hi, hz + s, hz + e] };
                let quad = [(x0, z0), (x0, z1), (x1, z1), (x0, z0), (x1, z1), (x1, z0)];
                flat.extend(quad.map(|(x, z)| corner(x, z, [0.0, 0.0])));
                if dashes {
                    continue;
                }
                let (a, b) =
                    if along_x { ((x0, hz + line), (x1, hz + line)) } else { ((hx + line, z0), (hx + line, z1)) };
                let quad = [(a, 0.0), (b, 0.0), (b, 1.0), (a, 0.0), (b, 1.0), (a, 1.0)];
                strip.extend(quad.map(|((x, z), up)| corner(x, z, [1.0, up])));
            }
        }
    }
    // After all of the floor's, or it would cover only some of it.
    flat.extend(strip);
    flat
}

/// The heights a thin tube has free from over the heads to the roof. With a roof right over the hill
/// it goes on above that, so that it is still found from across the map.
pub fn free(boxes: &[Aabb], h: &HillSpec) -> Vec<[f64; 2]> {
    let [x, y, z] = h.at;
    let mut over: Vec<&Aabb> = boxes
        .iter()
        .filter(|b| x > b.min[0] - THIN && x < b.max[0] + THIN && z > b.min[2] - THIN && z < b.max[2] + THIN)
        .filter(|b| b.max[1] > y + HEAD_ROOM)
        .collect();
    over.sort_by(|p, q| p.min[1].total_cmp(&q.min[1]));
    let (mut parts, mut from, mut got) = (Vec::new(), y + HEAD_ROOM, 0.0);
    for b in over {
        if b.min[1] > from {
            parts.push([from, b.min[1]]);
            got += b.min[1] - from;
        }
        if got > 2.0 {
            break;
        }
        from = from.max(b.max[1] + HEAD_ROOM);
    }
    if got <= 2.0 && from < y + TALL {
        parts.push([from, y + TALL]);
    }
    parts
}

/// The next one's: half as high, in dashes from the foot up.
pub fn dashed(h: &HillSpec, whole: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut parts = Vec::new();
    for [y0, y1] in whole {
        let end = y1.min((h.at[1] + NEXT_TALL).max(y0 + 6.0));
        let mut y = *y0;
        while y < end {
            parts.push([y, end.min(y + DASH)]);
            y += DASH + GAP;
        }
    }
    parts
}

pub fn column(h: &HillSpec, parts: &[[f64; 2]], dashes: bool) -> Vec<Corner> {
    const SIDES: usize = 6;
    let mut corners = Vec::new();
    for [y0, y1] in parts {
        for i in 0..SIDES {
            let turn = |i: usize| i as f64 / SIDES as f64 * std::f64::consts::TAU;
            let (a, b) = (turn(i), turn(i + 1));
            let quad = [(a, y0), (a, y1), (b, y1), (a, y0), (b, y1), (b, y0)];
            corners.extend(quad.map(|(at, y)| Corner {
                at: [h.at[0], *y, h.at[2]].map(|v| v as f32),
                more: [at.cos() as f32, at.sin() as f32],
                kind: if dashes { 2.0 } else { 1.0 },
            }));
        }
    }
    corners
}

/// Where the seconds go.
#[derive(Debug, PartialEq)]
pub struct Above {
    pub y: f64,
    /// As far as they slide down when one is so near that they would be out of the picture.
    pub low: f64,
    /// Down from a ceiling, and not on top of the column.
    pub hangs: bool,
    /// As large as they can get there and stay over everyone's head.
    pub most: f64,
}

pub fn above(boxes: &[Aabb], h: &HillSpec, parts: &[[f64; 2]]) -> Above {
    let [x, y, z] = h.at;
    // The lowest one there: out of a shaft it would only be seen from below.
    let (w, d) = (h.size[0] / 2.0 + 1.0, h.size[1] / 2.0 + 1.0);
    let ceiling = boxes
        .iter()
        .filter(|b| x + w > b.min[0] && x - w < b.max[0] && z + d > b.min[2] && z - d < b.max[2])
        .map(|b| b.min[1])
        .filter(|low| *low > y + 2.6)
        .fold(f64::INFINITY, f64::min);
    let low = y + ON_HEAD;
    if ceiling < y + NEXT_TALL + 3.0 {
        return Above { y: ceiling - 0.05, low, hangs: true, most: ceiling - low };
    }
    Above { y: parts.last().map_or(y + HEAD_ROOM, |p| p[1]), low: y + HEAD_ROOM, hangs: false, most: 5.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hill() -> HillSpec {
        HillSpec { id: "x".into(), at: [0.0, 2.0, 0.0], size: [7.0, 6.0] }
    }

    fn floor() -> Aabb {
        Aabb { min: [-20.0, 1.0, -20.0], max: [20.0, 2.0, 20.0] }
    }

    #[test]
    fn under_the_open_sky() {
        let boxes = [floor()];
        let parts = free(&boxes, &hill());
        assert_eq!(parts, [[6.2, 38.0]]);
        let dashes = dashed(&hill(), &parts);
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-9;
        assert!(dashes.len() == 6 && near(dashes[0], [6.2, 7.3]) && near(dashes[5], [16.2, 17.3]), "{dashes:?}");
        assert_eq!(above(&boxes, &hill(), &dashes), Above { y: 17.3, low: 6.2, hangs: false, most: 5.0 });
        // 28 pieces along x and 24 along z on two sides each, lying and standing.
        assert_eq!(edge(&boxes, &hill(), false).len(), 2 * (28 + 24) * 12);
        assert!(edge(&boxes, &hill(), true).iter().all(|c| c.more == [0.0; 2]), "dashes only lie");
    }

    #[test]
    fn under_a_roof_it_goes_on_above_and_the_seconds_hang() {
        let roof = Aabb { min: [-20.0, 7.0, -20.0], max: [20.0, 8.0, 20.0] };
        let boxes = [floor(), roof];
        let parts = free(&boxes, &hill());
        assert_eq!(parts, [[6.2, 7.0], [12.2, 38.0]]);
        let at = above(&boxes, &hill(), &dashed(&hill(), &parts));
        assert!(at.hangs && (at.y - 6.95).abs() < 1e-9 && (at.most - 2.9).abs() < 1e-9, "{at:?}");
    }

    #[test]
    fn the_edge_climbs_a_crate_and_stops_where_the_floor_does() {
        let half = Aabb { min: [-20.0, 1.0, -20.0], max: [0.0, 2.0, 20.0] };
        let crate_ = Aabb { min: [-3.6, 2.0, -1.0], max: [-2.0, 3.0, 1.0] };
        let corners = edge(&[half, crate_], &hill(), false);
        assert!(corners.iter().all(|c| c.at[0] <= 0.01), "nothing in the air");
        let high = corners.iter().filter(|c| (c.at[1] - 3.025).abs() < 1e-5);
        assert_eq!(high.count(), 8 * 12, "two metres of it are on the crate");
    }
}
