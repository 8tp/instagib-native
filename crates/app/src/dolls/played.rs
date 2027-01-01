//! Somebody on a page shows what they would wear: they shoot, fall apart, come back or run
//! (`Stage.play` in `src/screens/stage/stage.ts`). It is what a match draws, on an empty floor.

use ig_items::{Look, Slot};
use ig_render::moments::Played;
use ig_render::{Figure, Now, Rail};

use crate::fx::{Finisher, Fx, Ground, Much, Shows, Spawn, V3};

/// A beam goes this far, in metres.
const FAR: f32 = 14.0;
/// Whoever fell apart is back after so many seconds, and whoever comes back is there so soon.
const DEAD: f32 = 1.5;
const COMES: f32 = 0.12;
/// So long somebody runs for their trail, at this speed, and that long it takes them to stop.
const RUN: f32 = 1.9;
const PACE: f32 = 14.5;
const STOPS: f32 = 0.25;
/// A page that asks for something later than this has shown it before.
const NEW: f32 = 0.5;

pub struct Act {
    fx: Fx,
    /// What it was, and for how long the page has wanted it.
    last: Option<(String, f32)>,
    /// Nobody is there for so long.
    away: f32,
    runs: f32,
    /// Where they have run to. The camera comes along.
    pub feet: V3,
}

impl Act {
    pub fn new(much: Much) -> Act {
        Act { fx: Fx::new(much), last: None, away: 0.0, runs: 0.0, feet: [0.0; 3] }
    }

    /// One frame of it. `what`: an item, and the seconds since the page wanted it. `eye`: where they
    /// are looked at from while they stand in the middle.
    pub fn step(&mut self, who: &mut Figure, what: (&Look, f32), (yaw, eye): (f32, V3), much: Much, dt: f32) {
        let (look, since) = what;
        let new = self.last.as_ref().is_none_or(|(id, before)| *id != look.id || since < *before);
        if new {
            self.last = Some((look.id.clone(), since));
            // (Nobody is shot who already lies there.)
            if self.away <= 0.0 && since < NEW && !much.calm {
                self.begin(who, look);
            }
        } else if let Some((_, before)) = &mut self.last {
            *before = since;
        }
        self.away -= dt;
        if self.runs > 0.0 {
            let pace = PACE * (self.runs / STOPS).min(1.0);
            self.runs -= dt;
            // Side on.
            let way = yaw + 1.15;
            self.feet[0] -= way.sin() * pace * dt;
            self.feet[2] -= way.cos() * pace * dt;
            let now = Now { feet: self.feet, yaw: way, pitch: 0.0, floor: [0.0; 2] };
            who.step(&now, eye, much.calm, dt);
        } else {
            who.stand(self.feet, yaw, true, much.calm, dt);
        }
        who.since_shot += dt;
        let eye = std::array::from_fn(|i| eye[i] + self.feet[i]);
        self.fx.go_on(Ground::PAGE, eye, much, dt);
    }

    fn begin(&mut self, who: &mut Figure, look: &Look) {
        let feet = self.feet;
        match ig_items::item(&look.id).map(|i| i.slot) {
            Some(Slot::Beam) => {
                let Some(from) = who.muzzle() else { return };
                let way = [from[0] - feet[0], from[2] - feet[2]];
                let k = FAR / way[0].hypot(way[1]).max(1e-3);
                let rail = ig_render::all().rail(&look.id).unwrap_or(Rail { core: [1.0; 3], glow: [1.0; 3], cut: 0 });
                self.fx.beam(from, [from[0] + way[0] * k, from[1], from[2] + way[1] * k], rail);
                who.since_shot = 0.0;
            }
            Some(Slot::Finisher) => {
                let body = who.fallen();
                self.fx.killed_by(Finisher::of(&look.id), body, body.dress.paint.color, false, Shows::All);
                self.away = DEAD;
            }
            Some(Slot::Spawn) => {
                self.fx.came(Spawn::of(&look.id), feet, false);
                self.away = COMES;
            }
            Some(Slot::Trail) => self.runs = RUN,
            _ => {}
        }
    }

    /// All there is of it now.
    pub fn now<'a>(&'a self, who: &'a Figure) -> Played<'a> {
        Played {
            who: (self.away <= 0.0).then_some(who),
            beams: self.fx.beams(),
            wrecks: self.fx.wrecks(),
            paper: self.fx.paper(),
            moments: self.fx.moments(),
        }
    }
}
