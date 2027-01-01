//! `src/game/world/wall-tone.ts`: how light the wall is that one sees behind somebody far away. Worked
//! out from what the wall is painted with and from the baked light at the very spot; nothing is read back
//! from the screen. [`super::far`] asks it a few times a second for each robot.

use ig_pack::{Face, Map, Pack, Rgb};
use ig_sim::Vec3;
use ig_sim::doors::{DoorWay, HALF, HEIGHT};

use crate::world::look::{WallLight, WallLook, to_scene};

/// Lightness, green to red, blue to yellow: a distance is a difference somebody sees.
pub type Lab = [f64; 3];

/// Light lost on its way down through the water, by the metre, and on its way back up.
const LIT: [f64; 3] = [0.26, 0.085, 0.05];
const VEIL: [f64; 3] = [0.36, 0.062, 0.04];
const DEEP: [f64; 3] = [0.35, 0.62, 0.95];
/// Boots to head: metres sideways and up.
const BODY: [[f64; 2]; 7] =
    [[0.2, 0.05], [-0.2, 0.35], [0.2, 0.65], [-0.2, 0.95], [0.2, 1.25], [-0.2, 1.55], [0.0, 1.8]];
/// The black sheet in a door.
const DOORWAY: Lab = [8.0, 0.0, 0.0];
/// As bright a bake as the studio needs to be all there.
const LIT_WHOLE: f64 = 1.2;
/// `flat.ts`: walls that face along x against those along z, and the least and the most light.
pub const TURN: f32 = 0.88;
pub const DARK: f32 = 0.42;
pub const BRIGHT: f32 = 1.05;

fn luma(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// What a colour in light looks like on the screen: the film curve, then CIE Lab.
pub fn seen(c: [f64; 3], exposure: f64) -> Lab {
    let times = |m: [[f64; 3]; 3], v: [f64; 3]| m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);
    let into = [[0.59719, 0.35458, 0.04823], [0.076, 0.90834, 0.01566], [0.0284, 0.13383, 0.83777]];
    let out = [[1.60475, -0.53108, -0.07367], [-0.10208, 1.10813, -0.00605], [-0.00327, -0.07276, 1.07602]];
    let curve = |x: f64| (x * (x + 0.0245786) - 0.000090537) / (x * (0.983729 * x + 0.432951) + 0.238081);
    lab_of(times(out, times(into, c.map(|v| v * exposure / 0.6)).map(curve)).map(|v| v.clamp(0.0, 1.0)))
}

/// Of light as the screen gives it.
pub fn lab_of([r, g, b]: [f64; 3]) -> Lab {
    let root = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let x = root((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505);
    let y = root(0.2126 * r + 0.7152 * g + 0.0722 * b);
    let z = root((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

/// Once for each map. What it says holds for the look it was given last.
pub struct WallTone {
    /// The first face of each box, and one more for the end.
    first: Vec<usize>,
    /// The faces in the order of their boxes.
    order: Vec<usize>,
    light: WallLight,
    ways: Vec<DoorWay>,
    /// In flat colours: of each role, in light; how much of the map's light is left; the sky.
    flat: Option<([Rgb; 5], f64, Lab)>,
}

impl WallTone {
    pub fn new(map: &Map) -> WallTone {
        let (boxes, faces) = (&map.bake.boxes, &map.bake.faces);
        let mut order: Vec<usize> = (0..faces.len()).collect();
        order.sort_by_key(|i| faces[*i][0] as usize);
        let first = (0..=boxes.len()).map(|b| order.partition_point(|i| (faces[*i][0] as usize) < b)).collect();
        WallTone { first, order, light: WallLight::of(map), ways: map.rules.ways(), flat: None }
    }

    /// Tint and brightness of a painted map do not count, as on the web.
    pub fn look(&mut self, map: &Map, look: &WallLook) {
        self.flat = match look {
            WallLook::Painted { .. } => None,
            WallLook::Flat(f) => {
                let top = super::look::linear(f.colors[usize::from(Face::CEILING)]);
                let colors = f.colors.map(|c| to_scene(c, map.light.exposure));
                Some((colors, f64::from(f.light), lab_of(top.map(f64::from))))
            }
        };
    }

    /// On average over the body of somebody whose feet are at `feet`, seen from `eye`. `map` is the one
    /// this was made of, and `level` how high its water stands, if it has any.
    pub fn behind(&self, map: &Pack<Map>, level: Option<f64>, eye: Vec3, feet: Vec3) -> Lab {
        let (x, z) = (feet[0] - eye[0], feet[2] - eye[2]);
        let flat = x.hypot(z);
        let flat = if flat > 0.0 { flat } else { 1.0 };
        let mut sum = [0.0; 3];
        for [side, up] in BODY {
            let way = [x + z / flat * side, feet[1] + up - eye[1], z - x / flat * side];
            let one = self.past(map, level, eye, way);
            sum = std::array::from_fn(|i| sum[i] + one[i] / BODY.len() as f64);
        }
        sum
    }

    fn sky(&self, map: &Map) -> Lab {
        self.flat.map_or_else(|| map.faces.as_ref().map_or([0.0; 3], |f| f.sky), |f| f.2)
    }

    /// The first wall that a ray meets beyond the one it is aimed at.
    fn past(&self, map: &Pack<Map>, level: Option<f64>, eye: Vec3, way: Vec3) -> Lab {
        let bake = &map.head.bake;
        let mut best = (f64::INFINITY, None);
        for (i, (b, drawn)) in bake.boxes.iter().zip(&bake.drawn).enumerate() {
            let (mut near, mut far, mut axis) = (f64::NEG_INFINITY, best.0, 0);
            if !drawn {
                continue;
            }
            for a in 0..3 {
                if near > far {
                    break;
                }
                if way[a].abs() < 1e-9 {
                    if eye[a] < b[a] || eye[a] > b[a + 3] {
                        far = f64::NEG_INFINITY;
                    }
                    continue;
                }
                let (t0, t1) = ((b[a] - eye[a]) / way[a], (b[a + 3] - eye[a]) / way[a]);
                if t0.min(t1) > near {
                    (near, axis) = (t0.min(t1), a);
                }
                far = far.min(t0.max(t1));
            }
            if near <= far && near > 1.0 && near < best.0 {
                best = (near, Some((i, axis)));
            }
        }
        if self.ways.iter().any(|w| into(w, eye, way, best.0)) {
            return DOORWAY;
        }
        let (t, Some((i, axis))) = best else { return self.sky(&map.head) };
        let at: Vec3 = std::array::from_fn(|k| eye[k] + way[k] * t);
        let sign = if way[axis] > 0.0 { -1.0 } else { 1.0 };
        let lies = |f: &[f64; 14]| {
            let (u, v) = (at[f[4] as usize], at[f[5] as usize]);
            let on = |v: f64, from: f64, to: f64| v >= from - 0.01 && v <= to + 0.01;
            f[1] as usize == axis && f[2] == sign && on(u, f[6], f[7]) && on(v, f[8], f[9])
        };
        let Some(face) = self.order[self.first[i]..self.first[i + 1]].iter().find(|f| lies(&bake.faces[**f])) else {
            return self.sky(&map.head);
        };
        let c = self.wall(map, *face, at);
        seen(wet(&map.head, level, c, way, at), f64::from(map.head.light.exposure))
    }

    /// The wall itself at this spot, in light.
    fn wall(&self, map: &Pack<Map>, face: usize, at: Vec3) -> [f64; 3] {
        let (head, l) = (&map.head, &self.light);
        let f = &head.bake.faces[face];
        let (axis, sign) = (f[1] as usize, f[2]);
        let texture = &head.textures[head.lightmap.texture];
        let along = |v: f64, from: f64, to: f64| ((v - from) / (to - from)).clamp(0.0, 1.0);
        let u = f[10] + along(at[f[4] as usize], f[6], f[7]) * (f[12] - 1.0) + 0.5;
        let v = f[11] + along(at[f[5] as usize], f[8], f[9]) * (f[13] - 1.0) + 0.5;
        let i = (v as usize * texture.size[0] as usize + u as usize) * 4;
        // A spot the light map has not would be a file that `check` refused.
        let texel = map.bytes(texture.data).get(i..i + 4).map_or([0.0; 4], |t| [t[0], t[1], t[2], t[3]].map(f64::from));
        let up = if axis == 1 { sign * 0.5 + 0.5 } else { 0.5 };
        let sun = (sign * f64::from(l.sun_dir[axis])).max(0.0) * (texel[3] / 255.0);
        let baked: [f64; 3] = std::array::from_fn(|k| (texel[k] / 255.0).powi(2) * f64::from(head.lightmap.scale));
        let lit = (luma(baked) / LIT_WHOLE).min(1.0);
        let falls: [f64; 3] = std::array::from_fn(|k| {
            let [from_sun, sky, ground] = [l.sun, l.sky, l.ground].map(|c| f64::from(c[k]));
            baked[k] / std::f64::consts::PI
                + f64::from(l.studio) * (0.05 + 0.95 * lit)
                + sun * from_sun
                + ground * (1.0 - up)
                + sky * up
        });
        let Some(faces) = &head.faces else { return falls.map(|v| v * 0.5) };
        let kind = map.bytes(faces.kinds)[face];
        if let Some((colors, left, _)) = &self.flat {
            let k = (luma(falls) * f64::from(faces.gain)).sqrt().clamp(f64::from(DARK), f64::from(BRIGHT));
            let k = (1.0 + (k - 1.0) * left) * if axis == 0 { f64::from(TURN) } else { 1.0 };
            return colors[usize::from(kind & Face::ROLE)].map(|v| f64::from(v) * k);
        }
        let on = |p: &&ig_pack::Inlay| {
            let [x0, z0, x1, z1] = p.area;
            at[0] >= x0 && at[0] <= x1 && at[2] >= z0 && at[2] <= z1 && (at[1] - p.y).abs() < 0.1
        };
        let paint = faces.paint.iter().find(on).filter(|_| axis == 1 && sign > 0.0).map(|p| p.color);
        let own = paint.unwrap_or_else(|| {
            let c = &map.floats(faces.colors)[face * 3..][..3];
            let tiles = head.looks.water.as_ref().and_then(|w| w.tiled_to);
            let tiles =
                tiles.filter(|t| kind & Face::TILED != 0 && at[1] < f64::from(t.y)).map_or([1.0; 3], |t| t.color);
            std::array::from_fn(|k| f64::from(c[k]) * f64::from(tiles[k]))
        });
        let c: [f64; 3] = std::array::from_fn(|k| own[k] * falls[k]);
        // Duller, and never very colourful: as map.wgsl has it.
        let (grey, shading) = (luma(c), &head.shading);
        let dull = c.map(|v| grey + (v - grey) * f64::from(shading.saturation));
        let most = dull.iter().copied().fold(f64::MIN, f64::max);
        let least = dull.iter().copied().fold(f64::MAX, f64::min);
        let colorful = if most > 1e-5 { (most - least) / most } else { 0.0 };
        let k = (f64::from(shading.chroma_cap) / colorful.max(1e-5)).min(1.0);
        dull.map(|v| most - (most - v) * k)
    }
}

/// Whether the ray goes into a doorway before it meets a wall at `t`.
fn into(w: &DoorWay, eye: Vec3, way: Vec3, t: f64) -> bool {
    let out = w.from.out;
    let towards = way[0] * out[0] + way[2] * out[1];
    let at = -w.from.out_of(eye) / towards;
    if towards >= 0.0 || at <= 1.0 || at >= t {
        return false;
    }
    let p: Vec3 = std::array::from_fn(|i| eye[i] + way[i] * at);
    let door = w.from.at;
    let along = (p[0] - door[0]) * out[1] - (p[2] - door[2]) * out[0];
    along.abs() <= HALF && p[1] >= door[1] - 0.2 && p[1] <= door[1] + HEIGHT
}

/// Seen through the water, from above.
fn wet(map: &Map, level: Option<f64>, c: [f64; 3], way: Vec3, at: Vec3) -> [f64; 3] {
    let (Some(level), Some(water), Some(look)) = (level, &map.rules.water, &map.looks.water) else { return c };
    let deep = level - at[1];
    let [x0, z0, x1, z1] = water.area;
    if deep <= 0.0 || at[0] < x0 - 0.03 || at[0] > x1 + 0.03 || at[2] < z0 - 0.03 || at[2] > z1 + 0.03 {
        return c;
    }
    let down = -way[1] / way.iter().map(|v| v * v).sum::<f64>().sqrt();
    let path = deep / (1.0 - (1.0 - down * down) / 1.77).sqrt();
    let far = (-0.16 * path).exp();
    std::array::from_fn(|k| {
        let haze = f64::from(look.haze[k]);
        c[k] * (-LIT[k] * deep - VEIL[k] * path).exp()
            + (haze * DEEP[k] + haze * (1.0 - DEEP[k]) * far) * (1.0 - (-0.24 * path).exp())
    })
}
