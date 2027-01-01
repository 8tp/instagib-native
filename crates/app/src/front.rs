//! Behind the first page: a street in the evening, our robot in it, and further back somebody who
//! runs in, jumps and is shot out of the air. The places are the web game's
//! (`src/screens/stage/places.ts` and `street-life.ts`), but here nothing of it is a painting.

use ig_render::{Clips, Dress, Fallen, Figure, Lamp, Now, Scene, View};
use ig_sim::constants::EYE_HEIGHT;

use crate::fx::{Fx, Much, Shot};
use crate::world::World;

pub const MAP: &str = "nuketown";

type V3 = [f32; 3];

const EYE: V3 = [0.6, 1.2, 23.1];
const LOOK: V3 = [0.4, 1.22, -5.5];
const FOV: f32 = 42.0;
/// Wider windows see less above and below instead of more at the sides.
const WIDEST: f32 = 2.2;
/// Light on our robot alone.
const LAMP: Lamp = Lamp {
    at: [4.0, 6.0, 27.5],
    to: [0.0, 1.0, 17.5],
    // #ffe2bd, 24 times.
    color: [24.0, 18.1, 12.1],
    angle: 0.5,
};

/// Seconds from one shot to the next, of running before it, and in the air when hit.
const LOOP: f32 = 9.0;
const RUN: f32 = 1.15;
const AIR: f32 = 0.4;
const SPEED: f32 = 8.5;
const JUMP: f32 = 10.6;
const GRAVITY: f32 = 25.0;

const SHOOTER: V3 = [0.102, 0.238, 0.434];
const RUNNER: V3 = [0.768, 0.509, 0.216];

pub struct Front {
    /// Seconds since the last shot.
    t: f32,
    time: f32,
    shot: bool,
    aim: [f32; 2],
    view: View,
    ours: Option<Dress>,
    /// Us, whoever shoots, and while they run, whoever runs in.
    people: [Figure; 3],
    runs: bool,
    fx: Fx,
}

/// The direction through a spot of the window, 0 to 1 from the top left. As long as it is deep.
fn through(view: &View, aspect: f32, u: f32, v: f32) -> V3 {
    let half = (view.fov / 2.0).tan();
    let (x, y) = ((u * 2.0 - 1.0) * half * aspect, (1.0 - v * 2.0) * half);
    let ((sy, cy), (sp, cp)) = (view.yaw.sin_cos(), view.pitch.sin_cos());
    [cy * x + sy * sp * y - cp * sy, cp * y + sp, -sy * x + cy * sp * y - cp * cy]
}

fn ahead(view: &View, aspect: f32, u: f32, v: f32, deep: f32) -> V3 {
    let d = through(view, aspect, u, v);
    std::array::from_fn(|i| view.eye[i] + d[i] * deep)
}

fn somebody(color: V3, seed: f32) -> Figure {
    Figure::new(&Dress::plain(color, crate::show::plain_rail().glow), seed, false)
}

fn now(feet: V3, yaw: f32, pitch: f32) -> Now {
    Now { feet, yaw, pitch, floor: [0.0; 2] }
}

impl Default for Front {
    fn default() -> Front {
        let to: V3 = std::array::from_fn(|i| LOOK[i] - EYE[i]);
        let view = View {
            eye: EYE,
            yaw: (-to[0]).atan2(-to[2]),
            pitch: to[1].atan2(to[0].hypot(to[2])),
            fov: FOV.to_radians(),
        };
        Front {
            t: LOOP - RUN - 0.5,
            time: 0.0,
            shot: false,
            aim: [0.0; 2],
            view,
            ours: None,
            people: [somebody([1.0; 3], 0.2), somebody(SHOOTER, 0.5), somebody(RUNNER, 0.8)],
            runs: false,
            fx: Fx::new(Much { calm: false, fine: true }),
        }
    }
}

impl Front {
    /// What our robot wears from now on.
    pub fn dress(&mut self, dress: &Dress) {
        self.ours = Some(*dress);
    }

    /// `aspect` of the window, `color` of our robot if it was not told what it wears. With calm
    /// effects nobody is shot.
    pub fn step(&mut self, (world, clips): (&World, &Clips), dt: f32, aspect: f32, color: V3, much: Much) {
        self.time += dt;
        let half = (FOV.to_radians() / 2.0).tan();
        self.view.fov = 2.0 * if aspect > WIDEST { half * WIDEST / aspect } else { half }.atan();
        let view = self.view;

        let d = through(&view, aspect, 757.0 / 1440.0, 690.0 / 810.0);
        let far = (-EYE[1] / d[1].min(-0.02)).clamp(1.5, 30.0);
        let us = [EYE[0] + d[0] * far, 0.0, EYE[2] + d[2] * far];
        let ours = self.ours.unwrap_or_else(|| Dress::plain(color, crate::show::plain_rail().glow));
        self.people[0].wear(&ours);
        self.people[0].step(&now(us, std::f32::consts::PI - 0.45, -0.1), EYE, much.calm, dt);

        let level = |p: V3| [p[0], 0.0, p[2]];
        let shooter = level(ahead(&view, aspect, 0.9, 0.8, 12.0));
        let hit = ahead(&view, aspect, 0.58, 0.36, 10.5);
        if !much.calm {
            self.t += dt;
        }
        let run = self.t - (LOOP - RUN);
        let mut target = [hit[0], 1.2, hit[2]];
        let mut quick = 2.0;
        if run >= 0.0 {
            let left = (RUN - run).max(0.0);
            let air = AIR - left;
            let up = if air > 0.0 { JUMP * air - GRAVITY / 2.0 * air * air } else { 0.0 };
            let at = [hit[0] + left * SPEED, up, hit[2]];
            (target, quick) = ([at[0], at[1] + 1.0, at[2]], 14.0);
            if !self.runs {
                self.people[2] = somebody(RUNNER, 0.8);
            }
            self.runs = run < RUN;
            self.people[2].step(&now(at, std::f32::consts::FRAC_PI_2, 0.0), EYE, much.calm, dt);
            if run >= RUN {
                self.t -= LOOP;
                let rising = if air > 0.0 { JUMP - GRAVITY * air } else { 0.0 };
                let body = Fallen { vel: [-SPEED, rising, 0.0], ..self.people[2].fallen() };
                self.fire(world, shooter, target, body);
            }
        }
        let to: V3 = std::array::from_fn(|i| target[i] - shooter[i]);
        let want = [(-to[0]).atan2(-to[2]), (to[1] - 1.45).atan2(to[0].hypot(to[2]))];
        let k = if self.shot || run >= 0.0 { 1.0 - (-quick * dt).exp() } else { 1.0 };
        self.shot = true;
        for (now, want) in self.aim.iter_mut().zip(want) {
            *now += (want - *now) * k;
        }
        let [yaw, pitch] = self.aim;
        self.people[1].since_shot = self.t.max(0.0);
        self.people[1].step(&now(shooter, yaw, pitch), EYE, much.calm, dt);
        self.fx.step(world, clips, EYE, much, dt);
    }

    fn fire(&mut self, world: &World, from: V3, chest: V3, runner: Fallen) {
        let [yaw, pitch] = self.aim;
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        let (ahead, right) = ([-sy * cp, sp, -cy * cp], [cy, 0.0, -sy]);
        let eye = [from[0], from[1] + EYE_HEIGHT as f32 - 0.42, from[2]];
        let muzzle: V3 = std::array::from_fn(|i| eye[i] + right[i] * 0.13 + ahead[i] * 0.75);
        // Through them and a little further.
        let to: V3 = std::array::from_fn(|i| chest[i] + (chest[i] - muzzle[i]) * 0.2);
        let rail = crate::show::plain_rail();
        self.fx.shot(world, Shot { eye: muzzle, muzzle, to, wall: false, ours: false, rail });
        self.fx.killed(runner, rail.glow, false, false);
    }

    pub fn moments(&self) -> &ig_render::moments::Moments {
        self.fx.moments()
    }

    pub fn scene(&self) -> Scene<'_> {
        Scene {
            view: self.view,
            time: self.time,
            people: &self.people[..if self.runs { 3 } else { 2 }],
            hands: None,
            beams: self.fx.beams(),
            wrecks: self.fx.wrecks(),
            paper: self.fx.paper(),
            lamp: Some(LAMP),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn somebody_is_shot_every_nine_seconds() {
        let world = World::load(MAP).unwrap();
        let clips = Clips::new(&crate::picture::assets().unwrap().body);
        let mut front = Front::default();
        let (mut shots, mut before) = (0, 0);
        for i in 0..60 * 20 {
            front.step((&world, &clips), 1.0 / 60.0, 16.0 / 9.0, [1.0; 3], Much { calm: false, fine: true });
            let wrecks = front.fx.wrecks().len();
            shots += usize::from(wrecks > before);
            before = wrecks;
            let feet = front.people[0].fallen().feet;
            assert!(feet[1] == 0.0 && feet[2] < EYE[2] - 2.0, "{i}: {feet:?}");
        }
        assert_eq!(shots, 3);
    }
}
