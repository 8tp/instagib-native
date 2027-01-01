//! How the gun moves in our hands: it swings with the steps, trails the mouse, dips on a landing
//! and kicks with a shot. Nothing here touches the aim. Ported from the web game's
//! `src/game/viewmodel-motion.ts`; its inspect animation is not in yet.

use std::f32::consts::{PI, TAU};

use ig_render::{Mat4, placed};

const WALK: f32 = 10.0;
/// Where the gun is held: the web game's base and its resting place on top.
const BASE: [f32; 3] = [0.12 + 0.306, -0.31 - 0.096, -0.5 + 0.02];
const SCALE: f32 = 0.8;

/// A spring that is right after any time step.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    x: f32,
    v: f32,
}

impl Spring {
    fn step(&mut self, target: f32, omega: f32, zeta: f32, dt: f32) -> f32 {
        let d = self.x - target;
        let (xp, xv, vp, vv);
        if zeta >= 1.0 {
            let e = (-omega * dt).exp();
            (xp, xv) = (e * (1.0 + omega * dt), e * dt);
            (vp, vv) = (-e * omega * omega * dt, e * (1.0 - omega * dt));
        } else {
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            let e = (-zeta * omega * dt).exp();
            let (c, s) = ((wd * dt).cos(), (wd * dt).sin() / wd);
            (xp, xv) = (e * (c + zeta * omega * s), e * s);
            (vp, vv) = (-e * omega * omega * s, e * (c - zeta * omega * s));
        }
        self.x = target + d * xp + self.v * xv;
        self.v = d * vp + self.v * vv;
        self.x
    }
}

/// What the body does this frame.
#[derive(Clone, Copy, Debug)]
pub struct Moving {
    pub dt: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub speed: f32,
    /// Towards our right.
    pub sideways: f32,
    pub grounded: bool,
    /// 0 to 1.
    pub zoom: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Motion {
    time: f32,
    look: Option<[f32; 2]>,
    bob: f32,
    bob_size: f32,
    sway: [Spring; 5],
    land: Spring,
    lean: Spring,
    dash: [Spring; 2],
    kick: f32,
    settle: Spring,
    side: f32,
    pub flare: f32,
    tuck: f32,
}

impl Motion {
    pub fn fired(&mut self) {
        (self.kick, self.flare) = (1.0, 1.0);
        self.settle.v += 35.0;
        self.side = if self.side > 0.0 { -1.0 } else { 1.0 };
    }

    pub fn landed(&mut self, speed: f32) {
        if speed.abs() >= 2.5 {
            self.land.v -= speed.abs().min(18.0) * 0.045;
        }
    }

    pub fn jumped(&mut self) {
        self.land.v -= 0.15;
    }

    pub fn dashed(&mut self, forward: f32, right: f32) {
        self.dash[1].v += forward * 0.37;
        self.dash[0].v -= right * 0.37;
        self.lean.v -= right * 1.35;
    }

    /// The gun in the camera's space, and how far the landing tips the camera.
    pub fn step(&mut self, m: Moving) -> (Mat4, f32) {
        let dt = m.dt.clamp(0.0, 0.05);
        self.time += dt;
        let [mut yaw_rate, mut pitch_rate] = [0.0; 2];
        if let Some([yaw, pitch]) = self.look
            && dt > 1e-4
        {
            yaw_rate = ((m.yaw - yaw + PI).rem_euclid(TAU) - PI) / dt;
            pitch_rate = (m.pitch - pitch) / dt;
        }
        self.look = Some([m.yaw, m.pitch]);

        let k = 1.0 - 0.5 * m.zoom;
        let clamped = |v: f32, most: f32| v.clamp(-most, most) * k;
        let targets = [
            clamped(-yaw_rate * 0.006, 0.052),
            clamped(-pitch_rate * 0.006, 0.052),
            clamped(yaw_rate * 0.0012, 0.012),
            clamped(-pitch_rate * 0.0012, 0.012),
            clamped(yaw_rate * 0.003, 0.026),
        ];
        let mut sway = [0.0; 5];
        for i in 0..5 {
            sway[i] = self.sway[i].step(targets[i], 18.0, 1.0, dt);
        }

        // One swing every eight metres, gone in the air.
        let x = (m.speed / WALK).clamp(0.0, 1.0);
        let size = if m.grounded { x * x * (3.0 - 2.0 * x) } else { 0.0 };
        let tau = if size > self.bob_size { 0.12 } else { 0.045 };
        self.bob_size += (size - self.bob_size) * (1.0 - (-dt / tau).exp());
        if m.grounded {
            self.bob = (self.bob + m.speed / 8.0 * TAU * dt) % TAU;
        }
        let swing = self.bob.sin() * self.bob_size * (1.0 - 0.75 * m.zoom);

        let land = self.land.step(0.0, 20.0, 0.6, dt);
        let lean = self.lean.step(-(m.sideways / WALK).clamp(-1.0, 1.0) * 0.021, 14.0, 0.7, dt);
        let dash = [self.dash[0].step(0.0, 16.0, 0.55, dt), self.dash[1].step(0.0, 16.0, 0.55, dt)];
        self.kick *= (-18.0 * dt).exp();
        let (a, b) = (self.kick, self.settle.step(0.0, 20.0, 0.45, dt));
        self.flare *= (-28.0 * dt).exp();
        if self.flare < 0.01 {
            self.flare = 0.0;
        }
        self.tuck += (m.zoom - self.tuck) * (1.0 - (-9.0 * dt).exp());
        let tuck = self.tuck;
        let breath = [(self.time * TAU * 0.27).sin(), (self.time * TAU * 0.17 + 1.7).sin()];

        let at = [
            BASE[0] + 0.006 * swing + sway[2] + dash[0] + tuck * 0.035 + 0.0012 * breath[1],
            BASE[1] - 0.005 * swing.abs() + sway[3] + land + a * 0.012 + b * 0.005 - tuck * 0.07 + 0.0018 * breath[0],
            BASE[2] + dash[1] + a * 0.06 + b * 0.025 - tuck * 0.02,
        ];
        let turn = [
            0.035 + sway[1] + land * 1.2 + a * 0.17 + b * 0.05 - tuck * 0.04 + 0.0018 * breath[0],
            0.075 + sway[0],
            0.008 * swing + sway[4] + lean + b * 0.022 * self.side + 0.0035 * breath[1],
        ];
        (placed(at, turn, SCALE), (land * 0.9).clamp(-0.026, 0.026))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The feel must not depend on the frame rate.
    #[test]
    fn a_kick_is_the_same_at_any_frame_rate() {
        let after = |fps: u32| {
            let mut motion = Motion::default();
            motion.fired();
            motion.landed(9.0);
            let still = Moving {
                dt: 1.0 / fps as f32,
                yaw: 0.0,
                pitch: 0.0,
                speed: 0.0,
                sideways: 0.0,
                grounded: true,
                zoom: 0.0,
            };
            (0..fps / 10).fold(placed([0.0; 3], [0.0; 3], 1.0), |_, _| motion.step(still).0)
        };
        let (slow, fast) = (after(60), after(1000));
        for (a, b) in slow.as_flattened().iter().zip(fast.as_flattened()) {
            assert!((a - b).abs() < 2e-4, "{a} {b}");
        }
    }
}
