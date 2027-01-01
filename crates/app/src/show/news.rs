//! What the news of a match put into its picture: shots, kills, whoever comes back.

use aim_ui::color::Color;
use ig_render::{Fallen, Figure};
use ig_sim::{Vec3, view_dir};

use super::fall::Fall;
use super::{Cue, Parting, Show, close, rgb, small};
use crate::fx::{Shot, Shows, Spawn};
use crate::medals::Medal;
use crate::people::SKINS;
use crate::play::{Game, Leap, News, Who};

impl Show {
    pub fn news(&mut self, game: &Game, news: &News) {
        match news {
            News::Shot { by, from, to, normal } => {
                self.shots.insert(*by, 0.0);
                let ours = *by == Who::Me;
                let dir: Vec3 = std::array::from_fn(|i| to[i] - from[i]);
                let yaw = (-dir[0]).atan2(-dir[2]);
                let pitch = dir[1].atan2(dir[0].hypot(dir[2]));
                let (ahead, right) = (view_dir(yaw, pitch), [yaw.cos(), 0.0, -yaw.sin()]);
                let up = [yaw.sin() * pitch.sin(), pitch.cos(), yaw.cos() * pitch.sin()];
                // Seen from the muzzle; what counts starts at the eye.
                let [r, u, f] = if ours { self.muzzle() } else { [0.13, -0.42, 0.75] };
                let start = std::array::from_fn(|i| from[i] + right[i] * r + up[i] * u + ahead[i] * f);
                let (eye, muzzle, to) = (small(*from), small(start), small(*to));
                let rail = self.worn(*by).rail;
                self.fx.shot(&game.world, Shot { eye, muzzle, to, wall: normal.is_some(), ours, rail });
                if ours {
                    self.motion.fired();
                    self.flare_turn = self.dice.roll() as f32 * std::f32::consts::TAU;
                    let push = self.taste.push;
                    (self.kick, self.shake) = (0.03 * push, self.shake.max(0.025 * push));
                    self.since_ready = -1.0;
                }
            }
            News::Kill { killer, victim, skins, at, headshot, .. } => {
                let us = *victim == Who::Me;
                // What happens in a film has been counted when it happened.
                let filming = game.filming();
                let streaks = if filming { &mut self.again } else { &mut self.streaks };
                streaks.remove(victim);
                if killer != victim {
                    *streaks.entry(*killer).or_default() += 1;
                    self.kills += u32::from(*killer == Who::Me && !filming);
                }
                // As they were last seen.
                let seen = self.whose.iter().position(|w| w == victim).map(|i| self.figures[i].fallen());
                let body = seen.unwrap_or_else(|| {
                    let (stood, dress) = (stood(game), self.seen(*victim, None, skins[1]));
                    let mut them = Figure::new(&dress, 0.5, true);
                    them.stand(small(*at), if us { stood.0 } else { 0.0 }, true, true, 0.0);
                    Fallen { vel: if us { stood.2 } else { [0.0; 3] }, ..them.fallen() }
                });
                let (rail, finisher) = (self.worn(*killer).rail.glow, self.finisher(game, *killer));
                if !filming {
                    self.away.fell(*victim);
                }
                if us && !filming && self.flight.is_some() {
                    self.fall(game, *killer, skins[0], rail, small(*at));
                } else {
                    let shows = if us { Shows::Parts } else { Shows::All };
                    self.fx.killed_by(finisher, body, rail, *headshot, shows);
                }
                if *killer == Who::Me {
                    self.shake = self.shake.max(0.05);
                } else if *victim == Who::Me {
                    self.shake = 0.12;
                }
            }
            News::Out { victim, skin, at, headshot } => {
                let seen = self.whose.iter().position(|w| w == victim).map(|i| self.figures[i].fallen());
                let body = seen.unwrap_or_else(|| {
                    let mut them = Figure::new(&self.seen(*victim, None, *skin), 0.5, true);
                    them.stand(small(*at), 0.0, true, true, 0.0);
                    them.fallen()
                });
                let (rail, habit) = (self.worn(Who::Me).rail.glow, self.habit(Who::Me));
                self.fx.killed_by(habit.finisher, body, rail, *headshot, Shows::All);
                self.shake = self.shake.max(0.05);
            }
            News::Struck { dead } => self.shake = if *dead { 0.12 } else { self.shake },
            News::Jumped(leap) => {
                if *leap == Leap::Wall {
                    // It pushed us off to this side.
                    let ((sin, cos), [x, z]) = (game.me.yaw.sin_cos(), self.going);
                    self.motion.off_wall(((game.me.vel[0] - x) * cos - (game.me.vel[2] - z) * sin).signum() as f32);
                }
                self.motion.jumped();
            }
            News::Boosted(at) => {
                self.motion.boosted();
                self.motion.jumped();
                let body = [game.me.pos[0], game.me.pos[1] + 0.9, game.me.pos[2]];
                self.fx.kicked_off(&game.world, small(*at), small(body), self.worn(Who::Me).rail.glow);
            }
            News::Landed(speed) => {
                self.motion.landed(*speed as f32);
                self.fx.landed(&game.world, small(game.me.pos), *speed as f32);
            }
            News::Dashed { forward, right } => {
                self.motion.dashed(*forward as f32, *right as f32);
                if game.me.on_ground {
                    let (sin, cos) = game.me.yaw.sin_cos();
                    let way = [right * cos - forward * sin, 0.0, -forward * cos - right * sin];
                    self.fx.dashed(&game.world, small(game.me.pos), small(way));
                }
            }
            News::Medal(medal, chain) => {
                self.fx.graded(grade(*medal, *chain));
                if *chain >= 2 {
                    self.motion.several();
                }
            }
            News::Taunt { by, look } => self.taunt(game, *by, look.as_ref()),
            News::Map => {
                self.fx.clear();
                self.taunts.clear();
                self.away.clear();
                self.fall = None;
                self.again.clear();
            }
            News::Fresh => {
                self.streaks.clear();
                self.kills = 0;
            }
            News::Respawned => self.came(self.habit(Who::Me).spawn, small(game.me.pos), true),
            News::Came(at) => {
                let at = small(*at);
                self.came(Spawn::Beam, at, close(game, at));
            }
            // The rest is heard or read.
            _ => {}
        }
    }

    /// Somebody comes back, here. Calm effects do without.
    fn came(&mut self, how: Spawn, feet: [f32; 3], near: bool) {
        if !self.calm {
            self.fx.came(how, feet, near);
        }
    }

    /// A door turned our view by this much: the gun does not trail behind that.
    pub fn turned(&mut self, by: f64) {
        self.motion.turned(by as f32);
    }

    /// Somebody is back in a film of the match.
    pub fn back(&mut self, game: &Game, who: Who) {
        let feet = match game.people().iter().find(|p| p.who == who) {
            Some(p) => small(p.feet),
            None if who == Who::Me => small(game.me.pos),
            None => return,
        };
        self.came(self.habit(who).spawn, feet, who == Who::Me);
    }

    /// We were shot: the killcam sets out, and our robot stands there until it is in the picture.
    fn fall(&mut self, game: &Game, by: Who, skin: usize, rail: [f32; 3], feet: [f32; 3]) {
        self.take_back();
        let (finisher, parting) = (self.finisher(game, by), self.habit(by).parting);
        let (yaw, pitch, _) = stood(game);
        let plain = self.calm || !self.taste.parting;
        let dress = self.seen(Who::Me, game.team(), game.skin(Who::Me));
        let team = game.side(by).team.map(crate::board::team_color);
        let kind = if plain { Parting::Red } else { parting };
        self.cues.push(Cue::Parting(kind.id()));
        self.fall = Some(Fall {
            by,
            kind,
            color: rgb(team.unwrap_or_else(|| Color::hex(SKINS[skin % SKINS.len()].1))),
            finisher,
            rail,
            feet,
            yaw,
            pitch,
            body: (!self.calm).then(|| Figure::new(&dress, self.dice.roll() as f32, false)),
            seen: false,
            burst: None,
        });
    }
}

/// Which way we looked and went when we were shot: by now we are where we come back.
fn stood(game: &Game) -> (f32, f32, [f32; 3]) {
    let (me, death) = (&game.me, game.death.as_ref());
    let (yaw, pitch, vel) = death.map_or((me.yaw, me.pitch, me.vel), |d| (d.yaw, d.pitch, d.vel));
    (yaw as f32, pitch as f32, small(vel))
}

/// How much more than a plain kill it was.
fn grade(medal: Medal, chain: usize) -> u8 {
    let more = match medal {
        Medal::FirstBlood | Medal::KillingSpree => 2,
        Medal::Rampage | Medal::Dominating | Medal::Unstoppable | Medal::Godlike => 3,
        _ => 0,
    };
    more.max(chain.saturating_sub(1).min(3) as u8)
}
