//! What a match looks like: the camera, everybody's colours, and what shots leave in the air.
//! It listens to the match's news and holds only what fades.

use std::collections::HashMap;

use ig_render::{Clips, Figure, Hands, Scene, View};
use ig_sim::constants::RAIL_COOLDOWN;
use ig_sim::{Vec3, nearest_wall, view_dir};

use crate::fx::{Fx, Much, Shot};
use crate::hands::{Motion, Moving};
use crate::medals::Medal;
use crate::play::{Game, News, Who};

/// The stock rail, in linear light.
pub const RAIL: [[f32; 3]; 2] = [[0.672, 0.905, 1.0], [0.038, 0.381, 1.0]];
const TEAMS: [[f32; 3]; 2] = [[1.0, 0.102, 0.102], [0.102, 0.328, 1.0]];
/// Radians up and down while we watch who got us.
const KILLCAM_FOV: f32 = 1.012;
/// Where a shot leaves our gun, in the gun's space.
const MUZZLE: [f32; 3] = [0.0, 0.03, -0.9];

#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Radians, up and down.
    pub fov: f32,
    pub zoom_fov: f32,
    pub calm: bool,
    /// Not on a slow machine.
    pub fine: bool,
}

impl Look {
    fn much(self) -> Much {
        Much { calm: self.calm, fine: self.fine }
    }
}

pub struct Show {
    skins: Vec<[f32; 3]>,
    fov: f32,
    kick: f32,
    shake: f32,
    dice: crate::bots::Dice,
    motion: Motion,
    since_ready: f32,
    flare_turn: f32,
    fx: Fx,
    figures: Vec<Figure>,
    /// Whose they are.
    whose: Vec<Who>,
    shots: HashMap<Who, f32>,
    time: f32,
    hands: Option<Hands>,
    view: View,
}

pub fn linear(hex: &str) -> [f32; 3] {
    std::array::from_fn(|i| {
        let byte = hex.get(1 + i * 2..3 + i * 2).and_then(|s| u8::from_str_radix(s, 16).ok()).unwrap_or(255);
        let v = f32::from(byte) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

fn small(v: Vec3) -> [f32; 3] {
    v.map(|v| v as f32)
}

impl Show {
    pub fn new(skins: &[String], look: Look) -> Show {
        Show {
            skins: skins.iter().map(|s| linear(s)).collect(),
            fov: look.fov,
            kick: 0.0,
            shake: 0.0,
            dice: crate::bots::Dice::new(7),
            motion: Motion::default(),
            since_ready: 9.0,
            flare_turn: 0.0,
            fx: Fx::new(look.much()),
            figures: Vec::new(),
            whose: Vec::new(),
            shots: HashMap::new(),
            time: 0.0,
            hands: None,
            view: View { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, fov: look.fov },
        }
    }

    /// Our gun's muzzle as it was last seen: how far right of the eye, above it and ahead of it.
    fn muzzle(&self) -> Vec3 {
        let Some(hands) = self.hands else { return [0.16, -0.16, 0.2] };
        let m = &hands.place;
        let [x, y, z] = std::array::from_fn(|r| (0..3).map(|c| m[c][r] * MUZZLE[c]).sum::<f32>() + m[3][r]);
        [x, y, -z].map(f64::from)
    }

    fn color(&self, skin: usize) -> [f32; 3] {
        self.skins[skin % self.skins.len()]
    }

    /// How much slower the mouse turns while zoomed. `own`: the player's factor for it.
    pub fn look_scale(&self, look: Look, own: f64) -> f64 {
        f64::from(self.fov / look.fov) * (1.0 + (own - 1.0) * f64::from(self.zoomed(look)))
    }

    /// 0 to 1, on its way in or out.
    fn zoomed(&self, look: Look) -> f32 {
        ((look.fov - self.fov) / (look.fov - look.zoom_fov).max(1e-3)).clamp(0.0, 1.0)
    }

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
                self.fx.shot(&game.world, Shot { eye, muzzle, to, wall: normal.is_some(), ours, rail: RAIL });
                if ours {
                    self.motion.fired();
                    self.flare_turn = self.dice.roll() as f32 * std::f32::consts::TAU;
                    (self.kick, self.shake) = (0.03, self.shake.max(0.025));
                    self.since_ready = -1.0;
                }
            }
            News::Kill { killer, victim, skins, at, headshot, .. } => {
                let us = *victim == Who::Me;
                // As they were last seen.
                let seen = self.whose.iter().position(|w| w == victim).map(|i| self.figures[i]);
                let body = seen.unwrap_or_else(|| {
                    let me = &game.me;
                    Figure {
                        feet: small(*at),
                        vel: if us { small(me.vel) } else { [0.0; 3] },
                        yaw: if us { me.yaw as f32 } else { 0.0 },
                        pitch: 0.0,
                        air: 0.0,
                        run: 0.0,
                        color: self.color(skins[1]),
                        safe: false,
                        since_shot: 9.0,
                    }
                });
                self.fx.killed(body, RAIL[1], *headshot, us);
                if *killer == Who::Me {
                    self.shake = self.shake.max(0.05);
                } else if *victim == Who::Me {
                    self.shake = 0.12;
                }
            }
            News::Jumped(_) => self.motion.jumped(),
            News::Boosted(at) => {
                self.motion.jumped();
                let body = [game.me.pos[0], game.me.pos[1] + 0.9, game.me.pos[2]];
                self.fx.kicked_off(&game.world, small(*at), small(body), RAIL[1]);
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
            News::Medal(medal, chain) => self.fx.graded(grade(*medal, *chain)),
            News::Map => self.fx.clear(),
            News::Respawned
            | News::Hit { .. }
            | News::Stepped(_)
            | News::Chat { .. }
            | News::Said(_)
            | News::Paid(_)
            | News::Point
            | News::Over { .. }
            | News::Refused(_) => {}
        }
    }

    /// Once a frame, after the match.
    pub fn step(&mut self, game: &Game, clips: &Clips, dt: f32, look: Look, zoom: bool) {
        self.time += dt;
        for since in self.shots.values_mut() {
            *since += dt;
        }
        self.kick *= (-11.9 * dt).exp();
        self.shake *= (-9.05 * dt).exp();
        let charge = (1.0 - game.reload / RAIL_COOLDOWN).clamp(0.0, 1.0) as f32;
        self.since_ready = if charge < 1.0 { -1.0 } else { self.since_ready.max(0.0) + dt };

        let killer = game.death.and_then(|d| game.people().iter().find(|p| p.who == d.by).map(|p| (d, p)));
        let target = match killer {
            Some(_) => KILLCAM_FOV,
            None if zoom && game.alive() => look.zoom_fov,
            None => look.fov,
        };
        self.fov += (target - self.fov) * (1.0 - (-18.0 * dt).exp());
        let zoomed = self.zoomed(look);

        let me = &game.me;
        let (yaw, pitch) = (me.yaw as f32, me.pitch as f32);
        let (sin, cos) = yaw.sin_cos();
        let (gun, dip) = self.motion.step(Moving {
            dt,
            yaw,
            pitch,
            speed: me.vel[0].hypot(me.vel[2]) as f32,
            sideways: me.vel[0] as f32 * cos - me.vel[2] as f32 * sin,
            grounded: me.on_ground,
            zoom: zoomed,
        });
        let calm = f32::from(u8::from(!look.calm));
        self.view = View { eye: small(game.eye()), yaw, pitch: pitch - (self.kick - dip) * calm, fov: self.fov };
        if let Some((death, them)) = killer {
            self.view = watching(game, death.at, them.feet, death.left as f32, self.fov);
        }
        if self.shake > 1e-4 && !look.calm {
            for v in &mut self.view.eye {
                *v += (self.dice.roll() as f32 * 2.0 - 1.0) * self.shake;
            }
        }
        self.hands = game.alive().then_some(Hands {
            place: gun,
            charge,
            since_shot: self.shots.get(&Who::Me).copied().unwrap_or(9.0),
            since_ready: self.since_ready,
            flare: self.motion.flare,
            flare_turn: self.flare_turn,
        });
        self.fx.step(&game.world, clips, self.view.eye, look.much(), dt);

        self.figures.clear();
        self.whose.clear();
        for p in game.people() {
            let color = match p.team {
                Some(team) => TEAMS[usize::from(team).min(1)],
                None => self.color(p.skin),
            };
            self.whose.push(p.who);
            self.figures.push(Figure {
                feet: small(p.feet),
                vel: small(p.vel),
                yaw: p.yaw as f32,
                pitch: p.pitch as f32,
                air: p.air as f32,
                run: p.run as f32,
                color,
                safe: p.safe,
                since_shot: self.shots.get(&p.who).copied().unwrap_or(9.0),
            });
        }
    }

    /// From somewhere else, for pictures.
    pub fn look_from(&mut self, view: View) {
        (self.view, self.hands) = (view, None);
    }

    pub fn scene(&self) -> Scene<'_> {
        Scene {
            view: self.view,
            time: self.time,
            people: &self.figures,
            hands: self.hands,
            beams: self.fx.beams(),
            wrecks: self.fx.wrecks(),
            paper: self.fx.paper(),
            lamp: None,
        }
    }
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

/// Around whoever shot us, on our side of them and off the walls.
fn watching(game: &Game, us: Vec3, them: Vec3, left: f32, fov: f32) -> View {
    let k = f64::from(1.0 - left / 2.4).clamp(0.0, 1.0);
    let turn = (us[0] - them[0]).atan2(us[2] - them[2]) + (k - 0.5) * 0.9;
    let focus = [them[0], them[1] + 1.05, them[2]];
    let out = [turn.sin(), -0.09, turn.cos()];
    let far = 3.9 - 0.55 * k;
    let far = nearest_wall(focus, out, &game.world.walls).map_or(far, |w| far.min(w.0 - 0.3)).max(0.6);
    let eye: Vec3 = std::array::from_fn(|i| focus[i] + out[i] * far);
    View { eye: small(eye), yaw: turn as f32, pitch: 0.09, fov }
}
