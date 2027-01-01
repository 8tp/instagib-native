//! The spot where a change is felt at once: a street, robots that run to and fro, and we standing still. What
//! the controller does goes through the same lines as in a match. `src/pad/tryout.ts` of the web game; how it
//! is drawn is in `street.rs`.

use std::f64::consts::PI;
use std::sync::LazyLock;

use ig_pads::assist::{Mark, Near, PULL};
use ig_pads::stick::{Stick, StickLook};
use ig_pads::{Act, Controllers, Hands, Look, Play, Press};
use ig_sim::constants::{EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS, RAIL_COOLDOWN};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Place {
    pub eye: Eye,
    tracks: Vec<Track>,
}

#[derive(Deserialize)]
pub struct Eye {
    pub x: f64,
    pub z: f64,
    yaw: f64,
    pitch: f64,
}

/// Where each runs: the direction from the eye, how far away, how far to each side, metres a second.
#[derive(Deserialize)]
struct Track {
    deg: f64,
    far: f64,
    half: f64,
    pace: f64,
}

pub static PLACE: LazyLock<Place> = LazyLock::new(|| crate::settings::content("tryout"));

/// Seconds until one that was hit is back.
const AWAY: f64 = 1.5;
const PITCH: f64 = 89.0 * PI / 180.0;

#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub x: f64,
    pub z: f64,
    pub yaw: f64,
    at: f64,
    way: f64,
    /// Seconds until it is back.
    pub gone: f64,
}

pub struct Tryout {
    pub yaw: f64,
    pub pitch: f64,
    zoomed: bool,
    /// How far in, 0 to 1.
    pub zoom: f64,
    pub targets: Vec<Target>,
    reload: f64,
    marks: Vec<Mark>,
    thumb: StickLook,
    /// Shots since somebody last asked, and whom each hit.
    pub fired: Vec<Option<usize>>,
}

fn turned(t: &Target, i: usize) -> Target {
    let (track, eye) = (&PLACE.tracks[i], &PLACE.eye);
    let way = track.deg.to_radians();
    let (ax, az) = (-way.sin(), -way.cos());
    Target {
        x: eye.x + ax * track.far + az * track.half * t.at,
        z: eye.z + az * track.far - ax * track.half * t.at,
        ..*t
    }
}

impl Default for Tryout {
    fn default() -> Tryout {
        let one = |i: usize| {
            let at = (i as f64 * 0.37).fract() * 2.0 - 1.0;
            let way = if i % 2 == 1 { -1.0 } else { 1.0 };
            turned(&Target { x: 0.0, z: 0.0, yaw: 0.0, at, way, gone: 0.0 }, i)
        };
        Tryout {
            yaw: PLACE.eye.yaw,
            pitch: PLACE.eye.pitch,
            zoomed: false,
            zoom: 0.0,
            targets: (0..PLACE.tracks.len()).map(one).collect(),
            reload: 0.0,
            marks: Vec::new(),
            thumb: StickLook::default(),
            fired: Vec::new(),
        }
    }
}

impl Play for Tryout {
    fn look(&self) -> Look {
        Look { pitch: self.pitch, scale: 1.0, zoomed: self.zoomed, zoom: self.zoom }
    }

    /// The aim assist is the same one, too. Nothing stands in between here.
    fn near(&self, help: &mut dyn FnMut(&Near)) {
        let eye = [PLACE.eye.x, EYE_HEIGHT, PLACE.eye.z];
        let (yaw, pitch, marks) = (self.yaw, self.pitch, &self.marks);
        help(&Near { eye, yaw, pitch, marks, strength: PULL, sees: &|_| true });
    }

    fn turn(&mut self, right: f64, down: f64) {
        (self.yaw, self.pitch) = (self.yaw - right, (self.pitch - down).clamp(-PITCH, PITCH));
    }

    fn walk(&mut self, _: [f64; 2]) {}

    fn press(&mut self, what: Press, down: bool, _: u64) {
        if what == Press::Zoom {
            self.zoomed = down;
        }
        if what != Press::Fire || !down || self.reload > 0.0 {
            return;
        }
        self.reload = RAIL_COOLDOWN;
        let hit = struck(self.yaw, self.pitch, &self.targets);
        if let Some(i) = hit {
            self.targets[i].gone = AWAY;
        }
        self.fired.push(hit);
    }

    fn act(&mut self, _: Act) {}

    fn let_go(&mut self) {
        self.zoomed = false;
    }
}

impl Tryout {
    /// `pads` reads the controller, with a pair of hands of our own. `thumb` is the mouse on the drawn stick.
    pub fn step(&mut self, dt: f64, pads: Option<(&Controllers, &mut Hands)>, thumb: Option<([f64; 2], &Stick)>) {
        self.reload = (self.reload - dt).max(0.0);
        self.marks.clear();
        let there = self.targets.iter().enumerate().filter(|(_, t)| t.gone <= 0.0);
        self.marks.extend(there.map(|(i, t)| Mark { who: i as u64, feet: [t.x, 0.0, t.z] }));
        match (thumb, pads) {
            (Some(([x, y], stick)), _) => {
                let [right, down] = self.thumb.step(x, y, stick, self.zoom, dt);
                self.turn(right, down);
            }
            (None, Some((pads, hands))) => pads.try_out(hands, self),
            (None, None) => {}
        }
        self.zoom += (f64::from(u8::from(self.zoomed)) - self.zoom) * (1.0 - (-16.0 * dt).exp());
        if self.zoom < 0.002 {
            self.zoom = 0.0;
        }
        for (i, t) in self.targets.iter_mut().enumerate() {
            if t.gone > 0.0 {
                t.gone = (t.gone - dt).max(0.0);
                continue;
            }
            let track = &PLACE.tracks[i];
            t.at += t.way * track.pace * dt / track.half;
            if t.at.abs() > 1.0 {
                (t.at, t.way) = (t.way, -t.way);
            }
            *t = turned(t, i);
            // They look where they run, and turn around quickly.
            let want = track.deg.to_radians() + t.way * PI / 2.0;
            let off = want - t.yaw;
            t.yaw += off.sin().atan2(off.cos()) * (1.0 - (-12.0 * dt).exp());
        }
    }
}

/// The nearest one the middle of the picture is on: as wide and as high as in a match.
fn struck(yaw: f64, pitch: f64, targets: &[Target]) -> Option<usize> {
    let (fx, fz) = (-yaw.sin(), -yaw.cos());
    let mut best = None;
    let mut near = f64::INFINITY;
    for (i, t) in targets.iter().enumerate().filter(|(_, t)| t.gone <= 0.0) {
        let (dx, dz) = (t.x - PLACE.eye.x, t.z - PLACE.eye.z);
        let along = dx * fx + dz * fz;
        if along <= 0.0 || along > near || (dx * fz - dz * fx).abs() > PLAYER_RADIUS {
            continue;
        }
        let y = EYE_HEIGHT + along * pitch.tan();
        if (0.0..=PLAYER_HEIGHT).contains(&y) {
            (near, best) = (along, Some(i));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_hits_whom_one_looks_at_and_it_comes_back() {
        let mut t = Tryout::default();
        t.press(Press::Fire, true, 0);
        assert_eq!(t.fired, [None], "it begins with nobody in front");
        // Straight at the first one, a little over the middle of its body.
        let aim = |t: &mut Tryout, i: usize| {
            let (dx, dz) = (t.targets[i].x - PLACE.eye.x, t.targets[i].z - PLACE.eye.z);
            t.yaw = (-dx).atan2(-dz);
            t.pitch = ((1.0 - EYE_HEIGHT) / dx.hypot(dz)).atan();
        };
        aim(&mut t, 0);
        t.press(Press::Fire, true, 0);
        assert_eq!(t.fired.len(), 1, "the gun is not ready yet");
        t.step(1.3, None, None);
        aim(&mut t, 0);
        t.press(Press::Fire, true, 0);
        assert_eq!(t.fired, [None, Some(0)]);
        t.step(1.0, None, None);
        assert!(t.targets[0].gone > 0.0);
        t.step(1.0, None, None);
        assert!(t.targets[0].gone == 0.0);
        // The mouse on the drawn stick turns as the settings say, robots or not.
        let before = t.yaw;
        t.step(0.1, None, Some(([1.0, 0.0], &Stick { edge: 0.0, ..Stick::DEFAULT })));
        assert!(((before - t.yaw).to_degrees() - 26.0).abs() < 1e-9);
    }
}
