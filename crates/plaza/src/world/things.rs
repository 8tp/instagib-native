//! The things in an open trunk as one sees them from near by: a hat on a small robot, the seller's, a gun on
//! its plate, a beam that runs in a loop. Anything else stays a picture. `hub/booth-things.ts`.

use std::f32::consts::{FRAC_PI_2, PI};

use ig_items::{Loadout, Slot};
use ig_render::plaza::{Files, Shown, Small, Town};
use ig_render::{Dress, Figure, Mat4, joined, placed};

use super::Dresser;
use super::boards::{Booth, place_of};
use super::space::{V3, light, sized, turned};
use crate::tables::tables;

/// Of a robot's size.
const SMALL: f32 = 0.6;
/// Radians past showing its back, for what it wears there.
const BACK: f32 = 0.75;
/// Radians a second.
const TURN: f32 = 0.45;
/// Seconds between two rounds of a taunt.
const REST: f32 = 1.6;
/// How large a gun is in somebody's hand.
const GUN: f32 = 0.6;
const WORN: [Slot; 5] = [Slot::Hat, Slot::Face, Slot::Back, Slot::Dye, Slot::Emote];

enum What {
    /// The next one of the town's robots.
    Robot {
        yaw: f32,
        does: u8,
        every: f32,
        rest: f32,
    },
    Gun {
        dress: Box<Dress>,
        middle: V3,
    },
    Beam {
        core: V3,
        glow: V3,
    },
}

struct Thing {
    /// Which of the three places.
    place: usize,
    at: Mat4,
    what: What,
    turn: f32,
}

pub struct Things {
    things: Vec<Thing>,
    /// Robots that are still to be put up.
    new: Vec<Figure>,
    sec: f32,
    fresh: bool,
}

impl Things {
    pub fn new(booth: &Booth, spot: &Mat4, files: &Files, dress: Dresser) -> Things {
        let (show, people) = (&tables().market.show, ig_render::people());
        let (mut things, mut new) = (Vec::new(), Vec::new());
        for (i, t) in booth.show.iter().enumerate() {
            let place = place_of(i, booth.show.len());
            let at = joined(spot, &sized([show.x[place], show.y + 0.05, show.z], [1.0; 3]));
            let Some(slot) = t.slot else { continue };
            let mut looks = Loadout::default();
            looks.set(slot, Some(t.look.clone()));
            let what = match slot {
                slot if WORN.contains(&slot) => {
                    // The seller's own body and colour, and the one thing.
                    for own in [Slot::Body, Slot::Dye] {
                        if own != slot {
                            looks.set(own, booth.looks.get(own).cloned());
                        }
                    }
                    let emote = if slot == Slot::Emote {
                        Some(t.id.as_str())
                    } else {
                        booth.looks.get(Slot::Emote).map(|l| l.id.as_str())
                    };
                    looks.set(Slot::Emote, None);
                    let does = people.taunt(emote.unwrap_or("emote.wave"));
                    let mut robot =
                        Figure::new(&dress(&looks, &booth.name, light(&booth.plain)), 0.3 * i as f32, false);
                    robot.close = true;
                    new.push(robot);
                    // It looks out of the trunk.
                    let yaw = if slot == Slot::Back { BACK } else { PI };
                    What::Robot { yaw, does, every: people.taunt_lasts(does) + REST, rest: 0.0 }
                }
                Slot::Finish => What::Gun {
                    dress: Box::new(dress(&looks, &booth.name, light(&booth.plain))),
                    middle: files.middle(&t.id),
                },
                Slot::Beam => {
                    let Some(rail) = ig_render::all().rail(&t.id) else { continue };
                    What::Beam { core: rail.core, glow: rail.glow }
                }
                _ => continue,
            };
            things.push(Thing { place, at, what, turn: things.len() as f32 * 1.9 });
        }
        Things { things, new, sec: 0.0, fresh: true }
    }

    /// It stands on this place itself, and needs no picture there.
    pub fn real(&self, place: usize) -> bool {
        self.things.iter().any(|t| t.place == place)
    }

    pub fn step(&mut self, dt: f32, calm: bool, files: &Files, town: &mut Town) {
        if std::mem::take(&mut self.fresh) {
            town.statues.clear();
            town.statues.append(&mut self.new);
        }
        self.sec += dt;
        let Town { statues, guns, small, .. } = town;
        let mut robots = statues.iter_mut();
        for t in &mut self.things {
            let top = joined(&t.at, &turned([0.0; 3], (self.sec * TURN + t.turn).sin() * 0.6, 1.0));
            match &mut t.what {
                What::Robot { yaw, does, every, rest } => {
                    let Some(robot) = robots.next() else { continue };
                    *rest -= dt;
                    if *rest <= 0.0 {
                        *rest = *every;
                        robot.taunt(Some(*does), 0.0);
                    }
                    robot.stand([0.0; 3], 0.0, false, calm, dt);
                    robot.carried(&joined(&top, &turned([0.0; 3], *yaw, SMALL)));
                }
                What::Gun { dress, middle } => {
                    small.push(post(files, &t.at));
                    // Its muzzle up, seen from the side.
                    let side = joined(&top, &turned([0.0; 3], FRAC_PI_2, 1.0));
                    let slope = joined(&side, &placed([0.0, 0.67, 0.02], [0.78, 0.0, 0.0], 1.0));
                    let at = joined(&slope, &sized(middle.map(|v| -v * GUN), [GUN; 3]));
                    guns.push(Shown { gun: dress.gun, rail: dress.rail, at });
                }
                What::Beam { core, glow } => {
                    let top = joined(&top, &sized([0.0, 0.32, 0.0], [0.84; 3]));
                    let runs = joined(&top, &placed([0.0; 3], [0.0, 0.0, -self.sec * 3.2], 1.0));
                    let mut part = |name, at, color, light| {
                        small.push(Small { shape: files.small(name).unwrap_or(0), at, color, light });
                    };
                    part("track", top, [1.0; 3], false);
                    part("core", runs, *core, true);
                    part("coil", runs, *glow, true);
                }
            }
        }
    }
}

fn post(files: &Files, at: &Mat4) -> Small {
    Small { shape: files.small("post").unwrap_or(0), at: *at, color: [1.0; 3], light: false }
}
