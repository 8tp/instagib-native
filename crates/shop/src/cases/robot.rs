//! Our robot in the street: how it stands, its gun, and the shot that opens the case.

use aim_ui::draw::Painter;
use aim_ui::prelude::*;
use ig_items::{Loadout, Slot};

use super::eye::{ROBOT, Standing, V3, View};
use super::spring::Spring;
use crate::known::known;

/// Without a hat, in metres: as high is the place of a `Doll`.
const TALL: f32 = 1.86;
/// How long its shot is seen.
const SHOT: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Pose {
    /// Away from the case, its gun to the left.
    #[default]
    Waits,
    /// The same the other way round: to the case, or to what stands beside it.
    Turned,
    Aims,
}

impl Pose {
    /// The end of its gun, from its feet.
    fn muzzle(self) -> Vec2 {
        match self {
            Pose::Waits => vec2(-0.716, -1.12),
            Pose::Turned => vec2(0.716, -1.12),
            Pose::Aims => vec2(-0.237, -1.785),
        }
    }
}

pub struct Robot {
    pose: Pose,
    was: Pose,
    /// How far it has turned from the one to the other.
    k: f32,
    knock: Spring,
    /// Its own beam: to where, and since when.
    beam: Option<(V3, f32)>,
}

impl Default for Robot {
    fn default() -> Robot {
        Robot { pose: Pose::Waits, was: Pose::Waits, k: 1.0, knock: Spring::new(0.0, 4.4, 0.3), beam: None }
    }
}

impl Robot {
    pub fn to(&mut self, pose: Pose) {
        if self.pose != pose {
            (self.was, self.pose, self.k) = (self.pose, pose, 0.0);
        }
    }

    pub fn knocked(&mut self, by: f32) {
        self.knock.v += by;
    }

    pub fn shoot(&mut self, to: V3) {
        self.beam = Some((to, 0.0));
        self.knocked(-2.6);
    }

    /// At once, and without a shot.
    pub fn end(&mut self) {
        (self.k, self.beam) = (1.0, None);
    }

    /// `world`: the same time, as slow as the street is.
    pub fn step(&mut self, dt: f32, world: f32) {
        self.knock.step(world);
        self.k = (self.k + dt / 0.14).min(1.0);
        if let Some((_, age)) = &mut self.beam {
            *age += world;
        }
        self.beam = self.beam.filter(|(_, age)| *age < SHOT);
    }

    pub fn muzzle(&self, view: &View) -> Vec2 {
        let (foot, metre) = view.on(ROBOT);
        foot + self.pose.muzzle() * metre
    }

    /// Where a `Doll` of it stands, and how far that is turned.
    pub fn place(&self, view: &View) -> (Rect, f32) {
        let (foot, metre) = view.on(ROBOT);
        let high = TALL * metre;
        let way = |pose| if pose == Pose::Turned { 1.1 } else { 0.0 };
        let turn = way(self.was) + (way(self.pose) - way(self.was)) * self.k;
        (rect(foot.x - high / 2.0, foot.y - high, high, high), turn)
    }

    /// `breath`: how high it is just now. 1 is as always.
    pub fn show(&self, p: &mut Painter, view: &View, breath: f32, [waits, aims]: [Option<Standing>; 2]) {
        let (foot, metre) = view.on(ROBOT);
        let mut one = |pose: Pose, seen: f32| {
            let Some(picture) = (if pose == Pose::Aims { aims } else { waits }) else { return };
            let way = if pose == Pose::Turned { -1.0 } else { 1.0 };
            let m = Affine::translate(foot.x, foot.y)
                * Affine::rotate(self.knock.x * 0.05)
                * Affine::scale(way * (2.0 - breath), breath);
            p.transformed(m, |p| picture.show_at(p, vec2(0.0, 0.0), metre, seen));
        };
        if self.k < 1.0 && self.was != self.pose {
            one(self.was, 1.0);
            one(self.pose, self.k);
        } else {
            one(self.pose, 1.0);
        }
    }

    /// Its shot, in its own beam.
    pub fn shot(&self, p: &mut Painter, view: &View, ink: Color) {
        let Some((to, age)) = self.beam else { return };
        let k = (1.0 - age / SHOT).powi(2);
        let (foot, metre) = view.on(ROBOT);
        let from = foot + Pose::Turned.muzzle() * metre;
        let (to, _) = view.on(to);
        for (w, c) in [(0.14, ink.alpha(0.25)), (0.06, ink.alpha(0.7)), (0.022, Color::WHITE)] {
            p.line(from, to, w * metre * (0.4 + 0.6 * k), c.fade(k));
        }
        let r = 0.2 * metre * (0.5 + k);
        let glow = Fill::Radial {
            center: vec2(0.5, 0.5),
            radius: 0.5,
            stops: Stops::two(Color::WHITE.alpha(k), ink.alpha(0.0)),
        };
        p.shape(rect(from.x - r, from.y - r, 2.0 * r, 2.0 * r), Corners::SQUARE, glow, None);
    }
}

/// What it is heard to do with what was won.
pub fn worn(slot: Slot) -> Option<&'static str> {
    match slot {
        Slot::Hat | Slot::Face | Slot::Back => Some("equipHat"),
        Slot::Finish | Slot::Beam => Some("equipGun"),
        Slot::Dye | Slot::NameColor => Some("equipName"),
        _ => None,
    }
}

/// The colour of what we shoot with.
pub fn beam_ink(worn: &Loadout) -> Color {
    let id = worn.id(Slot::Beam);
    let helix = ig_items::item(id).and_then(|i| i.look.get("data")?.get("helix")?.as_u64());
    helix.map_or(Color::hex(0x37A6FF), |c| Color::hex(c as u32))
}

/// The robot's colour, as its pictures are called.
pub fn skin(worn: &Loadout, name: &str) -> String {
    known().plain_hex(worn, name).trim_start_matches('#').to_owned()
}
