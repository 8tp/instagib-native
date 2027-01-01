//! A body's pose, mixed from poses the web game's animator was photographed in: running eight ways,
//! standing, rising and falling, each looking up and down.

use ig_pack::{Character, Pack};

use crate::figures::Figure;
use crate::math::{Mat4, from_rows, mul};

pub const BONES: usize = 21;
const POSE: usize = BONES * 12;

/// Three rows a bone.
pub type Pose = [f32; POSE];

pub struct Clips {
    run: Vec<f32>,
    idle: Vec<f32>,
    rise: Vec<f32>,
    fall: Vec<f32>,
    pitches: Vec<f32>,
    frames: usize,
    directions: usize,
    cycle: f32,
    speed: f32,
    hand: usize,
    gun: Mat4,
    names: Vec<String>,
    middles: [[f32; 3]; BONES],
    sizes: [f32; BONES],
}

/// Two neighbours and how far it is to the second.
fn between(at: f32, count: usize) -> [(usize, f32); 2] {
    let at = at.rem_euclid(count as f32);
    let i = (at as usize).min(count - 1);
    let share = at - i as f32;
    [(i, 1.0 - share), ((i + 1) % count, share)]
}

impl Clips {
    pub fn new(pack: &Pack<Character>) -> Clips {
        let h = &pack.head;
        assert_eq!(h.bones.len(), BONES, "figures.wgsl counts them too");
        let corners = || pack.floats(h.vertices).as_chunks::<17>().0.iter().map(|v| (v[16].round() as usize, v));
        let mut middles = [[0.0; 3]; BONES];
        let mut counts = [0.0f32; BONES];
        for (bone, v) in corners() {
            counts[bone] += 1.0;
            middles[bone] = std::array::from_fn(|i| middles[bone][i] + v[i]);
        }
        let middles: [[f32; 3]; BONES] = std::array::from_fn(|b| middles[b].map(|v| v / counts[b].max(1.0)));
        let mut sizes = [0.0f32; BONES];
        for (bone, v) in corners() {
            let off = (0..3).map(|i| (v[i] - middles[bone][i]).powi(2)).sum::<f32>();
            sizes[bone] = sizes[bone].max(off.sqrt());
        }
        Clips {
            run: pack.floats(h.run).to_vec(),
            idle: pack.floats(h.idle).to_vec(),
            rise: pack.floats(h.rise).to_vec(),
            fall: pack.floats(h.fall).to_vec(),
            pitches: h.pitches.clone(),
            frames: h.frames,
            directions: h.directions,
            cycle: h.cycle,
            speed: h.speed,
            hand: h.hand,
            gun: std::array::from_fn(|c| std::array::from_fn(|r| h.gun[c * 4 + r])),
            names: h.bones.clone(),
            middles,
            sizes,
        }
    }

    /// The bone of that name.
    pub fn bone(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }

    /// Where the middle of a bone's part is on the resting body, and how far it reaches from there:
    /// 0 when nothing hangs on it.
    pub fn part(&self, bone: usize) -> ([f32; 3], f32) {
        (self.middles[bone], self.sizes[bone])
    }

    /// The bones and the gun, in the world.
    pub fn pose(&self, f: &Figure) -> (Pose, Mat4) {
        let mut local = [0.0; POSE];
        let mut add = |clip: &[f32], index: usize, weight: f32| {
            if weight > 1e-3 {
                for (to, from) in local.iter_mut().zip(&clip[index * POSE..]) {
                    *to += from * weight;
                }
            }
        };
        let (sin, cos) = f.yaw.sin_cos();
        let ahead = -f.vel[0] * sin - f.vel[2] * cos;
        let left = -f.vel[0] * cos + f.vel[2] * sin;
        let speed = ahead.hypot(left);
        let run = (speed / self.speed).min(1.0) * (1.0 - f.air);
        let way = between(left.atan2(ahead) / std::f32::consts::TAU * self.directions as f32, self.directions);
        let step = between(f.run / self.cycle * self.frames as f32, self.frames);
        // From going up to coming down.
        let down = (0.5 - f.vel[1] / 8.0).clamp(0.0, 1.0);

        let last = self.pitches.len() - 1;
        let spread = (self.pitches[last] - self.pitches[0]) / last as f32;
        let at = ((f.pitch - self.pitches[0]) / spread).clamp(0.0, last as f32);
        let low = (at as usize).min(last - 1);
        for (p, by_pitch) in [(low, 1.0 - (at - low as f32)), (low + 1, at - low as f32)] {
            add(&self.idle, p, by_pitch * (1.0 - run - f.air).max(0.0));
            add(&self.rise, p, by_pitch * f.air * (1.0 - down));
            add(&self.fall, p, by_pitch * f.air * down);
            for (d, by_way) in way {
                for (s, by_step) in step {
                    let index = (d * self.pitches.len() + p) * self.frames + s;
                    add(&self.run, index, by_pitch * run * by_way * by_step);
                }
            }
        }

        let mut world = [0.0; POSE];
        for (from, to) in local.as_chunks::<12>().0.iter().zip(world.as_chunks_mut::<12>().0) {
            for c in 0..4 {
                let at = if c == 3 { f.feet } else { [0.0; 3] };
                to[c] = cos * from[c] + sin * from[8 + c] + at[0];
                to[4 + c] = from[4 + c] + at[1];
                to[8 + c] = -sin * from[c] + cos * from[8 + c] + at[2];
            }
        }
        let hand = from_rows(&world[self.hand * 12..]);
        (world, mul(&hand, &self.gun))
    }
}
