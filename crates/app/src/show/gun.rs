//! The gun on our own screen: whose it is, how it moves with them, and looking it over.

use ig_render::Trigger;
use ig_sim::water;

use super::{Holder, Look, Show};
use crate::hands::{Moving, Posed, Way};
use crate::play::{Game, Who};

impl Show {
    /// The gun on the screen, one frame on. `shown`: it is there, and its finish.
    pub(super) fn hold_gun(&mut self, game: &Game, shown: (bool, u16), trigger: Trigger, zoom: f32, dt: f32) -> Posed {
        let me = &game.me;
        let holder = match &game.watch {
            _ if game.filming() => Holder::Them(game.real(Who::Me)),
            Some(watch) => watch.who.map_or(Holder::Nobody, |id| Holder::Them(Who::Peer(id))),
            None if game.alive() => Holder::Us,
            None => Holder::Nobody,
        };
        let ours = holder == Holder::Us;
        let gun = self.taste.gun;
        self.motion.held(Way { hands: gun.hands, lively: gun.motion, offset: gun.offset, calm: self.calm });
        self.motion.take(shown.1);
        let passed = std::mem::replace(&mut self.holder, holder) != holder;
        if passed {
            self.motion.passed();
        }
        let was = std::mem::replace(&mut self.shown, shown.0);
        if shown.0 && ours && (passed || !was) {
            self.motion.raised();
        }
        if !shown.0 && self.motion.inspecting() {
            self.motion.cancel();
        }
        self.star.moves(game, &mut self.motion);
        let (sin, cos) = me.yaw.sin_cos();
        self.going = [me.vel[0], me.vel[2]];
        // Somebody else's gun only trails where they look, and swings with their steps in a film.
        let speed = if game.filming() { me.vel[0].hypot(me.vel[2]) as f32 } else { 0.0 };
        let still = Moving { dt, yaw: me.yaw as f32, pitch: me.pitch as f32, speed, zoom, trigger, ..Moving::STILL };
        self.motion.step(if ours {
            let floor = me.floor.unwrap_or([0.0; 2]);
            let pool = game.world.arena.pool(game.match_ms());
            Moving {
                speed: (me.vel[0] - floor[0]).hypot(me.vel[2] - floor[1]) as f32,
                sideways: (me.vel[0] * cos - me.vel[2] * sin) as f32,
                upward: me.vel[1] as f32,
                grounded: me.on_ground,
                boosts: me.boost_in_range && me.boost_cooldown <= 0.0,
                water: pool.map_or(0.0, |p| (p.depth(me.pos) - water::HANDLED) / (water::FLOAT - water::HANDLED))
                    as f32,
                ours: true,
                ..still
            }
        } else {
            still
        })
    }

    /// Looks the gun over. False: not now.
    pub fn inspect(&mut self, game: &Game, look: Look) -> bool {
        let since = self.shots.get(&Who::Me).copied().unwrap_or(9.0);
        if self.holder != Holder::Us || !self.shown || since < 0.2 || self.zoomed(look) > 0.05 || game.vote.is_some() {
            return false;
        }
        let me = &game.me;
        self.motion.inspect(!me.on_ground || me.vel[0].hypot(me.vel[2]) > 0.4)
    }

    /// What our gun is, while we look it over. With the rest that lies over a match, but not over a film.
    pub fn plate(&self, ui: &mut aim_ui::prelude::Ui) {
        if self.motion.inspecting() {
            self.plate.view(ui, self.counted.map(|before| before + self.kills), self.looked);
        }
    }
}
