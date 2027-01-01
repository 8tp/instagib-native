//! What every shader is told about a picture: the eye, the lamps, the air.

use bytemuck::{Pod, Zeroable};
use ig_pack::Rgb;
use serde::Deserialize;

use crate::math::{Mat4, V3, dot, unit};

/// How near to the eye something may come and still be drawn.
pub const NEAR: f32 = 0.05;
const NEAR_HANDS: f32 = 0.01;

/// `Frame` in common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Frame {
    pub view_proj: Mat4,
    pub shadow: Mat4,
    pub eye: [f32; 4],
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub forward: [f32; 4],
    pub sun_dir: [f32; 4],
    pub sun: [f32; 4],
    pub fill_dir: [f32; 4],
    pub fill: [f32; 4],
    pub hemi_sky: [f32; 4],
    pub hemi_ground: [f32; 4],
    pub fog: [f32; 4],
    pub range: [f32; 4],
    pub share: [f32; 4],
    pub grade: [f32; 4],
    pub lamp_at: [f32; 4],
    pub lamp_way: [f32; 4],
    pub lamp: [f32; 4],
    pub studio: [[f32; 4]; 9],
    pub pulse_at: [[f32; 4]; 2],
    pub pulse: [[f32; 4]; 2],
    pub view: Mat4,
    pub proj: Mat4,
    pub rim_dir: [f32; 4],
    pub rim: [f32; 4],
    pub line: [f32; 4],
    pub marks: [f32; 4],
}

/// No surface mirrors more than this. In a match that is out of reach.
pub const MIRRORS: f32 = 1e4;

pub fn with(v: [f32; 3], w: f32) -> [f32; 4] {
    [v[0], v[1], v[2], w]
}

/// Where a view looks: right, up, forward.
pub fn axes(yaw: f32, pitch: f32) -> [V3; 3] {
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    [[cy, 0.0, -sy], [sy * sp, cp, cy * sp], [-cp * sy, sp, -cp * cy]]
}

/// From the world to the picture: near is 1 and infinity 0.
pub fn looking(eye: V3, [right, up, forward]: [V3; 3], half: f32, aspect: f32, near: f32) -> Mat4 {
    let row = |axis: V3, k: f32| [axis[0] * k, axis[1] * k, axis[2] * k, -dot(axis, eye) * k];
    let rows = [row(right, 1.0 / (half * aspect)), row(up, 1.0 / half), [0.0, 0.0, 0.0, near], row(forward, 1.0)];
    std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]))
}

/// The two halves of [`looking`]: into the camera's space, which looks along -z, and from there to
/// the picture.
pub fn halves(eye: V3, [right, up, forward]: [V3; 3], half: f32, aspect: f32, near: f32) -> (Mat4, Mat4) {
    let back = forward.map(|v| -v);
    let row = |axis: V3| [axis[0], axis[1], axis[2], -dot(axis, eye)];
    let rows = [row(right), row(up), row(back), [0.0, 0.0, 0.0, 1.0]];
    let view = std::array::from_fn(|c| std::array::from_fn(|r| rows[r][c]));
    let proj = [
        [1.0 / (half * aspect), 0.0, 0.0, 0.0],
        [0.0, 1.0 / half, 0.0, 0.0],
        [0.0, 0.0, 0.0, -1.0],
        [0.0, 0.0, near, 0.0],
    ];
    (view, proj)
}

/// The same light for what is in our hands. Its space has our eye in the middle, so that it does not
/// shake far from the middle of the map, and a near plane that is closer. Also how the camera is
/// turned in it.
pub fn in_hands(world: &Frame, axes: [V3; 3], half: f32, aspect: f32) -> (Frame, Mat4) {
    let [right, up, forward] = axes;
    let back = forward.map(|v| -v);
    let turn = [with(right, 0.0), with(up, 0.0), with(back, 0.0), [0.0, 0.0, 0.0, 1.0]];
    let (view, proj) = halves([0.0; 3], axes, half, aspect, NEAR_HANDS);
    // A soft light from the upper left goes with the view, so that its shape always reads.
    let lead = [-1.2, 1.4, 1.5];
    let lead = unit(std::array::from_fn(|i| right[i] * lead[0] + up[i] * lead[1] + back[i] * lead[2]));
    let sky = world.hemi_sky;
    let pale = |i: usize| (1.0 + sky[i] / sky[3].max(1e-3)) * 0.5 * 0.55;
    let [_, _, exposure, env] = world.range;
    let mut nowhere = [[0.0; 4]; 4];
    nowhere[3] = [-9.0, -9.0, 0.0, 1.0];
    let frame = Frame {
        view_proj: looking([0.0; 3], axes, half, aspect, NEAR_HANDS),
        view,
        proj,
        eye: [0.0, 0.0, 0.0, world.eye[3]],
        // No shadow falls on it, no fog is before it, and no lamp of the map reaches it.
        shadow: nowhere,
        range: [1e8, 2e8, exposure, env.max(0.42)],
        lamp: [0.0; 4],
        pulse_at: [[0.0; 4]; 2],
        rim_dir: with(lead, 1.0),
        rim: [pale(0), pale(1), pale(2), MIRRORS],
        ..*world
    };
    (frame, turn)
}

/// A lamp far away.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Far {
    dir: V3,
    color: Rgb,
}

/// The lamps everything on a page is shown under (`screens/stage/studio.ts`).
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Lamps {
    key: Far,
    rim: Far,
    fill: Far,
    env: f32,
    sky: Rgb,
    ground: Rgb,
}

/// Where something on a page is looked at from: straight ahead of `look`, and a little above it.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub look: [f32; 3],
    pub dist: f32,
    pub up: f32,
    /// Up and down, in radians.
    pub fov: f32,
    /// The camera on its side.
    pub roll: f32,
}

impl Camera {
    /// Where this is in a picture `aspect` times as wide as high, from the left and from the upper edge: 0 to 1.
    pub fn sees(&self, p: V3, aspect: f32) -> [f32; 2] {
        let long = self.up.hypot(self.dist);
        let (sin, cos) = (self.up / long, self.dist / long);
        let [x, y, z] = std::array::from_fn(|i| p[i] - self.look[i]);
        // From the camera, which looks at `look` from in front and above.
        let (up, away) = (y * cos - z * sin, long - z * cos - y * sin);
        let (turn_sin, turn_cos) = self.roll.sin_cos();
        let seen = 2.0 * (self.fov / 2.0).tan() * away;
        let (x, up) = (x * turn_cos + up * turn_sin, up * turn_cos - x * turn_sin);
        [0.5 + x / seen / aspect, 0.5 - up / seen]
    }
}

/// On a page a body fills the picture: the web game's `large()`.
const MIRRORS_LARGE: f32 = 0.7;

/// The light and the eye of something on a page, in a place of `size` pixels.
pub fn on_page(lamps: &Lamps, camera: &Camera, size: [f32; 2], sh: [f32; 9], (time, calm): (f32, bool)) -> Frame {
    let eye = [camera.look[0], camera.look[1] + camera.up, camera.look[2] + camera.dist];
    let [right, up, forward] = axes(0.0, -(camera.up / camera.dist).atan());
    let (sin, cos) = camera.roll.sin_cos();
    let right_now = std::array::from_fn(|i| right[i] * cos + up[i] * sin);
    let up_now = std::array::from_fn(|i| up[i] * cos - right[i] * sin);
    let axes = [right_now, up_now, forward];
    let half = (camera.fov / 2.0).tan();
    let aspect = size[0] / size[1].max(1.0);
    let (view, proj) = halves(eye, axes, half, aspect, NEAR);
    let mut nowhere = [[0.0; 4]; 4];
    nowhere[3] = [-9.0, -9.0, 0.0, 1.0];
    Frame {
        view_proj: looking(eye, axes, half, aspect, NEAR),
        view,
        proj,
        shadow: nowhere,
        eye: with(eye, time),
        right: with(right_now, 2.0 * half / size[1].max(1.0)),
        up: with(up_now, size[1]),
        forward: with(forward, f32::from(u8::from(calm))),
        sun_dir: with(lamps.key.dir, aspect),
        sun: with(lamps.key.color, 1.0),
        fill_dir: with(lamps.fill.dir, 0.0),
        fill: with(lamps.fill.color, 1.0),
        hemi_sky: with(lamps.sky, 1.0),
        hemi_ground: with(lamps.ground, 1.0),
        range: [1e8, 2e8, 1.0, lamps.env],
        share: [1.0; 4],
        studio: sh.map(|v| [v, 0.0, 0.0, 0.0]),
        rim_dir: with(lamps.rim.dir, 1.0),
        rim: with(lamps.rim.color, MIRRORS_LARGE),
        ..Frame::zeroed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(m: &Mat4, p: V3) -> [f32; 3] {
        let row = |r: usize| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r];
        [row(0) / row(3), row(1) / row(3), row(2) / row(3)]
    }

    #[test]
    fn a_camera_knows_where_something_is_in_its_picture() {
        let lamp = || Far { dir: [0.0, 1.0, 0.0], color: [1.0; 3] };
        let lamps = Lamps { key: lamp(), rim: lamp(), fill: lamp(), env: 1.0, sky: [1.0; 3], ground: [1.0; 3] };
        let camera = Camera { look: [0.1, 1.75, 0.2], dist: 9.0, up: 0.35, fov: 0.48, roll: 0.3 };
        let drawn = on_page(&lamps, &camera, [300.0, 200.0], [0.0; 9], (0.0, false)).view_proj;
        for p in [[0.0, 1.6, 0.0], [-1.2, 0.3, 0.6], [1.3, 2.9, -1.0]] {
            let (at, seen) = (project(&drawn, p), camera.sees(p, 1.5));
            assert!((at[0] - (seen[0] * 2.0 - 1.0)).abs() < 1e-5 && (at[1] - (1.0 - seen[1] * 2.0)).abs() < 1e-5);
        }
    }

    #[test]
    fn the_crosshair_is_where_a_shot_goes() {
        let (eye, yaw, pitch) = ([1.0, 2.0, 3.0], 0.7f32, -0.3f32);
        let m = looking(eye, axes(yaw, pitch), 1.0, 16.0 / 9.0, NEAR);
        let dir = [-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()];
        let at = project(&m, std::array::from_fn(|i| eye[i] + dir[i] * 9.0));
        assert!(at[0].abs() < 1e-5 && at[1].abs() < 1e-5, "{at:?}");
        assert!((at[2] - NEAR / 9.0).abs() < 1e-6);
    }
}
