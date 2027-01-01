//! What a match looks like: the camera, everybody's colours, and what shots leave in the air.
//! It listens to the match's news and holds only what fades.

use std::collections::HashMap;

use ig_items::{Loadout, Slot};
use ig_plaza::seam::{Body, Drawn};
use ig_plaza::world::Poses;
use ig_render::{Clips, Dress, Fallen, FarEdge, Figure, Hands, Mat4, Now, Owner, Rail, Scene, Trigger, View, carried};
use ig_sim::constants::RAIL_COOLDOWN;
use ig_sim::{Vec3, nearest_wall, view_dir};

/// Its place is in `lib.rs`.
use crate::fx::{Fx, Much, Shot};
use crate::hands::{Motion, Moving};
use crate::medals::Medal;
use crate::people::{Worn, bot, worn};
use crate::play::{Game, News, Who};

/// What everybody shoots who has no other.
pub fn plain_rail() -> Rail {
    let id = &ig_items::all().slot(Slot::Beam).bare;
    ig_render::all().rail(id).unwrap_or(Rail { core: [1.0; 3], glow: [1.0; 3], cut: 0 })
}

const TEAMS: [[f32; 3]; 2] = [[1.0, 0.102, 0.102], [0.102, 0.328, 1.0]];
/// So many who are gone are remembered for what still flies.
const GONE: usize = 16;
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
    /// Enemies have a line around them, and nobody needs a rim far away.
    pub lined: bool,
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
    /// What tells each from the wall behind them when they are far away.
    rims: HashMap<Who, FarEdge>,
    /// The colour that the player wants to see every enemy in.
    bright: Option<[f32; 3]>,
    shots: HashMap<Who, f32>,
    worn: HashMap<Who, Worn>,
    /// Whose clothes are looked at again in this frame.
    turn: usize,
    /// What we wear when no server says so.
    ours: Loadout,
    /// Kills in a row.
    streaks: HashMap<Who, u16>,
    /// What our gun had counted before this match; `None`: it counts nothing.
    counted: Option<u32>,
    /// Our kills in this match, which are not the score on the hill.
    kills: u32,
    taunts: Vec<Taunt>,
    /// Ourselves, for the camera of our own taunt, and all the time at the Drive-in. Whenever we are to be
    /// seen we are one of the figures.
    own: Option<Figure>,
    /// How they stand or sit there.
    poses: HashMap<Who, Poses>,
    /// The rest of the figures are in the way of the picture.
    shown: usize,
    /// We were in the middle of a taunt.
    taunted: bool,
    time: f32,
    hands: Option<Hands>,
    /// The gun without hands on it, while nothing moves it.
    rest: Mat4,
    /// Seconds since we did anything, and where we looked then.
    quiet: f32,
    looked: [f64; 2],
    /// How far the gun hangs back in the air.
    air: f32,
    view: View,
}

pub fn linear(hex: &str) -> [f32; 3] {
    let hex = hex.trim_start_matches('#');
    std::array::from_fn(|i| {
        let byte = hex.get(i * 2..2 + i * 2).and_then(|s| u8::from_str_radix(s, 16).ok()).unwrap_or(255);
        let v = f32::from(byte) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    })
}

fn resting() -> Mat4 {
    let still = Moving { dt: 0.0, yaw: 0.0, pitch: 0.0, speed: 0.0, sideways: 0.0, grounded: true, zoom: 0.0 };
    Motion::default().step(still).0
}

fn small(v: Vec3) -> [f32; 3] {
    v.map(|v| v as f32)
}

impl Show {
    pub fn new(skins: &[String], look: Look) -> Show {
        ig_render::read_with(crate::world::read);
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
            rims: HashMap::new(),
            bright: None,
            shots: HashMap::new(),
            worn: HashMap::new(),
            turn: 0,
            ours: Loadout::default(),
            streaks: HashMap::new(),
            counted: None,
            kills: 0,
            taunts: Vec::new(),
            own: None,
            poses: HashMap::new(),
            shown: 0,
            taunted: false,
            time: 0.0,
            hands: None,
            rest: resting(),
            quiet: 0.0,
            looked: [0.0; 2],
            air: 0.0,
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

    /// What we have on, for a match without a server.
    pub fn dress(&mut self, ours: &Loadout) {
        self.ours.clone_from(ours);
        self.worn.remove(&Who::Me);
    }

    /// Somebody else is called what we were called: nobody is dressed as they were.
    pub fn changed(&mut self) {
        self.worn.clear();
    }

    /// The colour every enemy is seen in from now on; `None`: each in their own.
    pub fn highlight(&mut self, color: Option<[f32; 3]>) {
        self.bright = color;
    }

    /// The kills our gun had counted when the match began, if it is one that counts.
    pub fn counter(&mut self, before: Option<u32>) {
        self.counted = before;
    }

    /// Somebody begins to taunt, with the look that the server sent along; without one it is the
    /// taunt they have on.
    pub fn taunt(&mut self, game: &Game, who: Who, look: Option<&ig_items::Look>) {
        let at = self.whose.iter().position(|w| *w == who);
        let there = at.zip(game.people().iter().find(|p| p.who == who));
        if who != Who::Me && there.is_none() {
            return;
        }
        let bare = &ig_items::all().slot(Slot::Emote).bare;
        let look = look.or_else(|| self.looks(game, who)?.get(Slot::Emote));
        let which = ig_render::people().taunt(look.map_or(bare, |l| &l.id));
        let left = ig_render::people().taunt_lasts(which);
        let effect = look.and_then(|l| ig_render::effect(l.effect.as_deref()?));
        let begin = |figure: &mut Figure| {
            figure.taunt(Some(which), 0.0);
            figure.taunt_with(effect, left);
        };
        match there {
            Some((i, them)) => {
                begin(&mut self.figures[i]);
                self.taunts.retain(|t| t.who != who);
                self.taunts.push(Taunt { who, left, began: them.feet });
            }
            None => {
                self.taunted = true;
                if let Some(at) = at {
                    return begin(&mut self.figures[at]);
                }
                let dress = self.seen(who, game.team(), game.skin(who));
                let mut us = self.own.take().unwrap_or_else(|| Figure::new(&dress, self.dice.roll() as f32, false));
                begin(&mut us);
                self.own = Some(us);
            }
        }
    }

    fn looks<'a>(&'a self, game: &'a Game, who: Who) -> Option<&'a Loadout> {
        match game.real(who) {
            Who::Bot(_) => bot(game.name_of(who)),
            Who::Me => game.looks(who).or(Some(&self.ours)),
            Who::Peer(_) => game.looks(who),
        }
    }

    /// What everybody wears: of those who are new, and of one more in every frame, for the server
    /// may say at any time that somebody changed.
    fn dressed(&mut self, game: &Game) {
        let all = || std::iter::once(Who::Me).chain(game.people().iter().map(|p| p.who));
        self.turn = (self.turn + 1) % (game.people().len() + 1);
        self.forget_gone(game);
        for (i, who) in all().enumerate() {
            if i == self.turn || !self.worn.contains_key(&who) {
                let name = game.name_of(who);
                let nothing = || worn(&Loadout::default(), name);
                let looks = self.looks(game, who).map_or_else(nothing, |l| worn(l, name));
                self.worn.insert(who, looks);
            }
        }
    }

    /// Robots of the range and players come and go for as long as one likes.
    fn forget_gone(&mut self, game: &Game) {
        let most = game.people().len() + 1 + GONE;
        if self.worn.len().max(self.shots.len()).max(self.rims.len()) > most {
            let here = |who: &Who| *who == Who::Me || game.people().iter().any(|p| p.who == *who);
            self.worn.retain(|who, _| here(who));
            self.shots.retain(|who, _| here(who));
            self.rims.retain(|who, _| here(who));
        }
    }

    /// The taunt of somebody who has left or is out of sight goes by all the same.
    fn let_taunts_pass(&mut self, game: &Game, dt: f32) {
        self.taunts.retain_mut(|t| {
            let here = game.people().iter().any(|p| p.who == t.who);
            t.left -= if here { 0.0 } else { dt };
            here || t.left > 0.0
        });
    }

    fn worn(&self, who: Who) -> Worn {
        let mut worn = self.worn.get(&who).copied().unwrap_or_else(|| worn(&Loadout::default(), ""));
        worn.dress.gun.streak = self.streaks.get(&who).copied().unwrap_or(0);
        if who == Who::Me {
            worn.dress.gun.kills = self.counted.map(|before| before + self.kills);
        }
        worn
    }

    /// How we see somebody.
    fn seen(&self, who: Who, team: Option<u8>, skin: usize) -> Dress {
        // The bright colour is for the others.
        let bright = self.bright.filter(|_| who != Who::Me);
        self.worn(who).seen(team.map(|t| TEAMS[usize::from(t).min(1)]), bright, self.color(skin))
    }

    fn color(&self, skin: usize) -> [f32; 3] {
        self.skins[skin % self.skins.len()]
    }

    /// How much slower the mouse turns while zoomed. `own`: the player's factor for it.
    pub fn look_scale(&self, look: Look, own: f64) -> f64 {
        f64::from(self.fov / look.fov) * (1.0 + (own - 1.0) * f64::from(self.zoomed(look)))
    }

    /// Up and down, in radians.
    pub fn fov(&self) -> f32 {
        self.fov
    }

    /// 0 to 1, on its way in or out.
    pub fn zoomed(&self, look: Look) -> f32 {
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
                let rail = self.worn(*by).rail;
                self.fx.shot(&game.world, Shot { eye, muzzle, to, wall: normal.is_some(), ours, rail });
                if ours {
                    self.motion.fired();
                    self.flare_turn = self.dice.roll() as f32 * std::f32::consts::TAU;
                    (self.kick, self.shake) = (0.03, self.shake.max(0.025));
                    self.since_ready = -1.0;
                }
            }
            News::Kill { killer, victim, skins, at, headshot, .. } => {
                let us = *victim == Who::Me;
                self.streaks.remove(victim);
                if killer != victim {
                    *self.streaks.entry(*killer).or_default() += 1;
                    self.kills += u32::from(*killer == Who::Me);
                }
                // As they were last seen.
                let seen = self.whose.iter().position(|w| w == victim).map(|i| self.figures[i].fallen());
                let body = seen.unwrap_or_else(|| {
                    let (me, dress) = (&game.me, self.seen(*victim, None, skins[1]));
                    let mut them = Figure::new(&dress, 0.5, true);
                    them.stand(small(*at), if us { me.yaw as f32 } else { 0.0 }, true, true, 0.0);
                    Fallen { vel: if us { small(me.vel) } else { [0.0; 3] }, ..them.fallen() }
                });
                self.fx.killed(body, self.worn(*killer).rail.glow, *headshot, us);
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
                self.fx.killed(body, self.worn(Who::Me).rail.glow, *headshot, false);
                self.shake = self.shake.max(0.05);
            }
            News::Struck { dead } => self.shake = if *dead { 0.12 } else { self.shake },
            News::Jumped(_) => self.motion.jumped(),
            News::Boosted(at) => {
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
            News::Medal(medal, chain) => self.fx.graded(grade(*medal, *chain)),
            News::Taunt { by, look } => self.taunt(game, *by, look.as_ref()),
            News::Map => {
                self.fx.clear();
                self.taunts.clear();
                self.kills = 0;
            }
            News::Respawned
            | News::Came(_)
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
        self.step_in((game, None), clips, dt, look, zoom);
    }

    /// `town`: how everybody is drawn at the Drive-in.
    pub fn step_in(&mut self, (game, town): (&Game, Option<&Drawn>), clips: &Clips, dt: f32, look: Look, zoom: bool) {
        self.time += dt;
        self.dressed(game);
        if game.hill().is_none() {
            self.kills = game.frags.into();
        }
        for since in self.shots.values_mut() {
            *since += dt;
        }
        self.kick *= (-11.9 * dt).exp();
        self.shake *= (-9.05 * dt).exp();
        let charge = (1.0 - game.reload / RAIL_COOLDOWN).clamp(0.0, 1.0) as f32;
        self.since_ready = if charge < 1.0 { -1.0 } else { self.since_ready.max(0.0) + dt };

        let killer = game.death.and_then(|d| game.people().iter().find(|p| p.who == d.by).map(|p| (d, p)));
        // What the killcam sees with is its own: the mouse turns by ours, from the first moment we are back.
        match game.alive() {
            true => {
                let target = if zoom { look.zoom_fov } else { look.fov };
                self.fov += (target - self.fov) * (1.0 - (-18.0 * dt).exp());
            }
            false => self.fov = look.fov,
        }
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
            self.view = watching(game, death.at, them.feet, death.left as f32, KILLCAM_FOV);
        }
        if self.shake > 1e-4 && !look.calm {
            for v in &mut self.view.eye {
                *v += (self.dice.roll() as f32 * 2.0 - 1.0) * self.shake;
            }
        }
        // Out of our own eyes the picture is as in a match, and so is that of a taunt seen from there.
        if let Some(shot) = town.filter(|t| !t.eyes && (t.me.is_some() || game.lens().is_none())).map(|t| t.shot) {
            let fov = (shot.fov as f32).to_radians();
            self.view = View { eye: small(shot.at), yaw: shot.yaw as f32, pitch: shot.pitch as f32, fov };
        }
        let owner = look.fine.then(|| self.owner(game, dt));
        let eyes = game.alive() && game.ourselves().is_none() && town.is_none_or(|t| t.eyes);
        self.hands = eyes.then_some(Hands {
            place: if owner.is_some() { carried(&gun, &self.rest) } else { gun },
            trigger: Trigger {
                charge,
                since_shot: self.shots.get(&Who::Me).copied().unwrap_or(9.0),
                since_ready: if charge < 1.0 { 99.0 } else { self.since_ready },
                cooldown: RAIL_COOLDOWN as f32,
            },
            gun: self.worn(Who::Me).dress.gun,
            flare: self.motion.flare,
            flare_turn: self.flare_turn,
            owner,
        });
        self.fx.step(&game.world, clips, self.view.eye, look.much(), dt);

        self.everybody(game, town, dt, look);
    }

    /// Ourselves, as far as we see of us: our arms. A slow machine does without.
    fn owner(&mut self, game: &Game, dt: f32) -> Owner {
        let me = &game.me;
        let looked = [me.yaw, me.pitch];
        let still = me.on_ground && me.vel[0].hypot(me.vel[2]) < 0.4 && looked == self.looked && game.reload <= 0.0;
        (self.quiet, self.looked) = (if still { self.quiet + dt } else { 0.0 }, looked);
        // The web game's spring for it is as good as this one.
        let hangs = if me.on_ground { 0.0 } else { (me.vel[1].abs() as f32 * 0.0011 / 0.012).min(1.0) };
        self.air += (hangs - self.air) * (1.0 - (-9.0 * dt).exp());
        let dress = self.seen(Who::Me, game.team(), game.skin(Who::Me));
        Owner { dress, quiet: self.quiet, air: self.air, swing: 0.0 }
    }

    /// Everybody else, where they are now. Whoever is still there goes on as they were.
    fn everybody(&mut self, game: &Game, town: Option<&Drawn>, dt: f32, look: Look) {
        if let Some(at) = self.whose.iter().position(|w| *w == Who::Me) {
            self.whose.remove(at);
            self.own = Some(self.figures.remove(at));
        }
        let star = game.death.map(|d| d.by);
        for (i, p) in game.people().iter().enumerate() {
            let dress = self.seen(p.who, p.team, p.skin);
            match self.whose[i..].iter().position(|w| *w == p.who) {
                Some(at) => {
                    self.whose.swap(i, i + at);
                    self.figures.swap(i, i + at);
                }
                None => {
                    self.whose.insert(i, p.who);
                    self.figures.insert(i, Figure::new(&dress, self.dice.roll() as f32, !look.fine));
                }
            }
            let body = town.and_then(|t| t.others.get(i));
            let (feet, yaw, pitch) = body.map_or((p.feet, p.yaw, p.pitch), |b| (b.feet, b.yaw, b.pitch));
            let now = Now { feet: small(feet), yaw: yaw as f32, pitch: pitch as f32, floor: [0.0; 2] };
            let figure = &mut self.figures[i];
            figure.safe = p.safe;
            // Neither our own team, nor whoever the camera has gone to since they got us.
            figure.outlined = town.is_none() && (p.team.is_none() || p.team != game.team()) && star != Some(p.who);
            figure.since_shot = self.shots.get(&p.who).copied().unwrap_or(9.0);
            figure.wear(&dress);
            let rim = self.rims.entry(p.who).or_default();
            figure.far = if look.lined {
                rim.none()
            } else {
                let them = (&ig_render::Worn::of(&dress), dress.forced);
                let (eye, seconds) = (self.view.eye.map(f64::from), f64::from(self.time));
                rim.frame(them, look.fine, eye, p.feet, seconds, || game.world.behind(game.seen_ms(), eye, p.feet))
            };
            if let Some(t) = self.taunts.iter().position(|t| t.who == p.who) {
                if self.taunts[t].goes_on(p.feet, dt) {
                    self.taunts[t].left -= dt;
                } else {
                    self.taunts.swap_remove(t);
                    figure.taunt(None, 0.0);
                }
            } else if let Some(body) = body {
                self.poses.entry(p.who).or_default().step(figure, body.pose);
            }
            figure.step(&now, self.view.eye, look.calm, dt);
        }
        self.let_taunts_pass(game, dt);
        self.whose.truncate(game.people().len());
        self.figures.truncate(game.people().len());
        self.shown = self.figures.len();
        if let Some(town) = town {
            return self.among_them(game, town, dt, look);
        }
        // Without a taunt of ours nobody sees us.
        let (Some(mut us), Some((p, seen))) = (self.own.take(), game.ourselves()) else { return };
        us.wear(&self.seen(p.who, p.team, p.skin));
        us.step(
            &Now { feet: small(p.feet), yaw: p.yaw as f32, pitch: 0.0, floor: [0.0; 2] },
            self.view.eye,
            look.calm,
            dt,
        );
        if seen {
            self.whose.push(Who::Me);
            self.figures.push(us);
            self.shown += 1;
        } else {
            self.own = Some(us);
        }
    }

    /// The Drive-in: we are always there, if only for our shadow, and whoever is in the way of the picture is
    /// not.
    fn among_them(&mut self, game: &Game, town: &Drawn, dt: f32, look: Look) {
        self.poses.retain(|who, _| *who == Who::Me || self.whose.contains(who));
        for i in (0..self.figures.len()).rev() {
            if town.others.get(i).is_some_and(|b| !b.shown) {
                self.shown -= 1;
                self.whose.swap(i, self.shown);
                self.figures.swap(i, self.shown);
            }
        }
        let taunt = game.ourselves();
        let body = town.me.unwrap_or_else(|| {
            let feet = taunt.map_or(game.me.pos, |(p, _)| p.feet);
            let (yaw, shown) = (town.yaw, taunt.is_some_and(|t| t.1));
            Body { feet, yaw, pitch: game.me.pitch, pose: None, plate: false, shown }
        });
        let dress = self.seen(Who::Me, None, game.skin(Who::Me));
        let mut us = self.own.take().unwrap_or_else(|| Figure::new(&dress, self.dice.roll() as f32, !look.fine));
        us.wear(&dress);
        us.outlined = false;
        us.since_shot = self.shots.get(&Who::Me).copied().unwrap_or(9.0);
        if !game.taunting() && std::mem::take(&mut self.taunted) {
            us.taunt(None, 0.0);
        }
        if !self.taunted {
            self.poses.entry(Who::Me).or_default().step(&mut us, body.pose);
        }
        let now = Now { feet: small(body.feet), yaw: body.yaw as f32, pitch: body.pitch as f32, floor: [0.0; 2] };
        us.step(&now, self.view.eye, look.calm, dt);
        if body.shown {
            self.whose.insert(self.shown, Who::Me);
            self.figures.insert(self.shown, us);
            self.shown += 1;
        } else {
            self.own = Some(us);
        }
    }

    /// Everybody who is in the picture, and we ourselves.
    pub fn everyone(&self) -> impl Iterator<Item = (Who, &Figure)> {
        let seen = self.whose.iter().copied().zip(&self.figures).take(self.shown);
        seen.chain(self.own.as_ref().map(|us| (Who::Me, us)))
    }

    /// From somewhere else, for pictures.
    pub fn look_from(&mut self, view: View) {
        (self.view, self.hands) = (view, None);
    }

    /// A rail went into water at `at`, this way.
    pub fn splash(&mut self, at: [f32; 3], way: [f32; 2]) {
        self.fx.splash(at, way);
    }

    pub fn scene(&self) -> Scene<'_> {
        Scene {
            view: self.view,
            time: self.time,
            people: &self.figures[..self.shown],
            hands: self.hands,
            beams: self.fx.beams(),
            wrecks: self.fx.wrecks(),
            paper: self.fx.paper(),
            lamp: None,
        }
    }
}

/// Somebody's taunt.
struct Taunt {
    who: Who,
    /// Seconds.
    left: f32,
    /// Where they stood.
    began: Vec3,
}

impl Taunt {
    /// It ends with its last move, or when they go away.
    fn goes_on(&self, feet: Vec3, dt: f32) -> bool {
        let [x, y, z]: Vec3 = std::array::from_fn(|i| feet[i] - self.began[i]);
        self.left > dt && x.hypot(z) <= 0.6 && y <= 0.5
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots::Against;
    use ig_sim::Input;

    #[test]
    fn a_taunt_ends_with_its_last_move_and_only_a_gun_that_counts_shows_kills() {
        let against = Against { mode: ig_net::message::Mode::Ffa, bots: 2, skill: 1 };
        let mut game = Game::offline("causeway", against, 3).unwrap();
        game.step_time(0.1, 0, &mut Input::default);
        let clips = Clips::new(&crate::picture::assets().unwrap().body);
        let look = Look { fov: 1.2, zoom_fov: 0.6, calm: false, fine: true, lined: false };
        let mut show = Show::new(&["#3b82f6".into()], look);
        show.step(&game, &clips, 0.016, look, false);
        let who = game.people()[0].who;
        let wave = ig_items::Look { id: "emote.wave".into(), effect: Some("fx.embers".into()), ..Default::default() };
        show.taunt(&game, who, Some(&wave));
        let lasts = ig_render::people().taunt_lasts(ig_render::people().taunt("emote.wave"));
        show.step(&game, &clips, lasts - 0.1, look, false);
        assert!(show.figures[0].taunting() && !show.figures[1].taunting());
        show.step(&game, &clips, 0.2, look, false);
        assert!(show.taunts.is_empty());

        assert_eq!(show.hands.unwrap().gun.kills, None);
        show.counter(Some(40));
        game.frags = 2;
        show.step(&game, &clips, 0.016, look, false);
        assert_eq!(show.hands.unwrap().gun.kills, Some(42));
    }
}
