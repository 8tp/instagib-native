//! Our own end, as the killcam sees it (`runKillcam` and `fallApart` in `src/game/game.ts`): we are
//! thrown out of our robot, the colours go out of the world, the robot bursts once it is in the
//! picture, and there is a blink before we are back. The flight itself is `play/reel.rs`.

use ig_render::{Dress, Fallen, Figure, Now, View};

use super::parting::Parting;
use crate::fx::{Finisher, Fx, Shows};
use crate::play::{Lens, Who};

/// How far the killcam's flight is: [`crate::play::Game`] knows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    /// Seconds since the hit.
    pub since: f32,
    /// When the camera is with whoever got us.
    pub there: f32,
    /// Seconds until we are back.
    pub left: f32,
}

pub(super) struct Fall {
    pub by: Who,
    pub kind: Parting,
    /// The colour of whoever did it, for what they leave, as the screen has it.
    pub color: [f32; 3],
    pub finisher: Finisher,
    /// Of their rail.
    pub rail: [f32; 3],
    pub feet: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    /// Our robot, standing where we were. None with calm effects.
    pub body: Option<Figure>,
    /// It is in the picture.
    pub seen: bool,
    /// Seconds into it, when it burst.
    pub burst: Option<f32>,
}

/// Seconds after we are back until the picture is as bright as ever.
pub(super) const WAKE: f32 = 0.12;
/// Nearer to the camera than this nobody sees our robot.
const NEAR: f32 = 0.8;

pub(super) fn ramp(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Where somebody's middle is in the picture, -1 to 1 both ways. None: behind us.
fn seen(lens: &Lens, aspect: f32, p: [f32; 3]) -> Option<[f32; 2]> {
    let (sy, cy) = (lens.yaw as f32).sin_cos();
    let (sp, cp) = (lens.pitch as f32).sin_cos();
    let d: [f32; 3] = std::array::from_fn(|i| p[i] - lens.eye[i] as f32);
    let dot = |a: [f32; 3]| a[0] * d[0] + a[1] * d[1] + a[2] * d[2];
    let ahead = dot([-cp * sy, sp, -cp * cy]);
    let half = (lens.fov as f32).to_radians() * 0.5;
    let half = half.tan();
    (ahead > 0.05)
        .then(|| [dot([cy, 0.0, -sy]) / (ahead * half * aspect), dot([sy * sp, cp, cy * sp]) / (ahead * half)])
}

impl Fall {
    /// One frame on. True: our robot is to be seen.
    pub fn step(&mut self, fx: &mut Fx, flight: Flight, lens: Option<Lens>, aspect: f32, calm: bool, dt: f32) -> bool {
        let middle = [self.feet[0], self.feet[1] + 1.1, self.feet[2]];
        let (far, inside) = lens.map_or((0.0, false), |l| {
            let d: [f32; 3] = std::array::from_fn(|i| middle[i] - l.eye[i] as f32);
            let at = seen(&l, aspect, middle);
            let inside = at.is_some_and(|[x, y]| x.abs() < 0.75 && y.abs() < 0.9);
            (d.iter().map(|v| v * v).sum::<f32>().sqrt(), inside)
        });
        if let Some(body) = &mut self.body {
            let now = Now { feet: self.feet, yaw: self.yaw, pitch: self.pitch, floor: [0.0; 2] };
            let eye = lens.map_or(self.feet, |l| l.eye.map(|v| v as f32));
            body.step(&now, eye, calm, dt);
        }
        if self.burst.is_none() && flight.since >= 0.3 && (far > NEAR && inside || flight.since >= 0.5) {
            self.burst = Some(flight.since);
            let (body, shows) = match &self.body {
                Some(body) => (body.fallen(), Shows::All),
                None => (self.stand_in(), Shows::Burst),
            };
            fx.killed_by(self.finisher, body, self.rail, false, shows);
        }
        self.burst.is_none() && far > NEAR
    }

    /// Nobody stands there with calm effects, but it bursts all the same.
    fn stand_in(&self) -> Fallen {
        let mut us = Figure::new(&Dress::plain(self.rail, self.rail), 0.5, true);
        us.stand(self.feet, self.yaw, true, true, 0.0);
        us.fallen()
    }

    /// How far the colours are gone, and how dark the edges are while the camera flies: walls go by so
    /// fast that light and dark ones would flicker.
    pub fn grade(&self, flight: Flight, low: bool) -> [f32; 2] {
        let sec = flight.since;
        let gone = if low { 0.0 } else { ramp(sec / 0.16) * (1.0 - ramp((sec - 0.4) / 0.4)) };
        let burst = self.burst.unwrap_or(1.0).min(0.44);
        let fly = ramp((sec - burst - 0.06) / 0.1) * (1.0 - ramp((sec - flight.there + 0.15) / 0.2));
        [gone, fly]
    }
}

/// The view that goes with a lens.
pub(super) fn through(lens: &Lens, blow: f32) -> View {
    View {
        eye: lens.eye.map(|v| v as f32),
        yaw: lens.yaw as f32,
        pitch: lens.pitch as f32 + 0.02 * blow,
        fov: lens.fov.to_radians() as f32,
    }
}
