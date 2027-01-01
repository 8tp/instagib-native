//! What a match looks like: the camera, everybody's colours, and what shots leave in the air.
//! It listens to the match's news and holds only what fades.

use std::collections::HashMap;

use aim_ui::color::Color;
use ig_items::{Loadout, Slot};
use ig_plaza::seam::Drawn;
use ig_plaza::world::Poses;
use ig_render::moments::clips::Carry as Carried;
use ig_render::moments::{Moments, Over};
use ig_render::{Clips, FarEdge, Figure, Hands, Mat4, Owner, Rail, Scene, Trigger, View};
use ig_sim::constants::RAIL_COOLDOWN;
use ig_sim::{Vec3, nearest_wall};

/// Its place is in `lib.rs`.
use crate::fx::{Fx, Levels, Much};
use crate::hands::Motion;
use crate::people::Worn;
use crate::play::{Game, Lens, Who};
use crate::settings::looks::Side;
use fall::{Fall, WAKE, ramp};
use habit::{Away, Habit};
use plate::Plate;
use taunt::Taunt;

mod crowd;
mod fall;
mod gun;
mod habit;
pub mod name;
mod news;
pub mod opening;
mod parting;
mod plate;
mod star;
mod taste;
mod taunt;
mod worn;

pub use fall::Flight;
pub use parting::Parting;
pub use taste::{Carry, Taste};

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

/// What is heard at the moment it is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// What whoever got us leaves on our screen, by the name its sound has.
    Parting(&'static str),
    /// Our own robot bursts in front of the killcam.
    Burst,
    /// Somebody's own opening on a page: it is being made ready, it begins, and it is over, and what still
    /// rings goes within so many seconds.
    Soon(opening::Own),
    Opens(opening::Own),
    Opened(f32),
}

impl Look {
    fn much(self) -> Much {
        Much { calm: self.calm, fine: self.fine }
    }
}

/// Whose hands the gun on the screen is in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Holder {
    Nobody,
    Us,
    /// Theirs, while we watch them, or in a film.
    Them(Who),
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
    /// What they have on for a kill, and for when they come back.
    habits: HashMap<Who, Habit>,
    away: Away,
    /// Our own end, while the killcam is on.
    fall: Option<Fall>,
    flight: Option<Flight>,
    /// Seconds since we are back.
    awake: f32,
    cues: Vec<Cue>,
    taste: Taste,
    /// Whose clothes are looked at again in this frame.
    turn: usize,
    /// What we wear when no server says so.
    ours: Loadout,
    /// Kills in a row, and those of the film that is on.
    streaks: HashMap<Who, u16>,
    again: HashMap<Who, u16>,
    filming: bool,
    /// What our gun had counted before this match; `None`: it counts nothing.
    counted: Option<u32>,
    plate: Plate,
    /// Seconds we have been looking our gun over.
    looked: f32,
    /// Our kills in this match, which are not the score on the hill.
    kills: u32,
    taunts: Vec<Taunt>,
    /// Ourselves, for the camera of our own taunt, and all the time at the Drive-in. Whenever we are to be
    /// seen we are one of the figures.
    own: Option<Figure>,
    /// How they stand or sit there.
    poses: HashMap<Who, Poses>,
    /// The rest of the figures are in the way of the picture.
    in_view: usize,
    /// We were in the middle of a taunt.
    taunted: bool,
    time: f32,
    calm: bool,
    hands: Option<Hands>,
    /// Who has the gun that is on the screen, and that it was there.
    holder: Holder,
    shown: bool,
    /// How we went a frame before, x and z.
    going: [f64; 2],
    /// How whoever a film is about moved.
    star: star::Star,
    /// The last step of its place: larger, smaller or on another side.
    hold: Option<Mat4>,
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

fn rgb(c: Color) -> [f32; 3] {
    [c.r, c.g, c.b]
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
            habits: HashMap::new(),
            away: Away::default(),
            fall: None,
            flight: None,
            awake: WAKE,
            cues: Vec::new(),
            taste: Taste::default(),
            turn: 0,
            ours: Loadout::default(),
            streaks: HashMap::new(),
            again: HashMap::new(),
            filming: false,
            counted: None,
            plate: Plate::default(),
            looked: 0.0,
            kills: 0,
            taunts: Vec::new(),
            own: None,
            poses: HashMap::new(),
            in_view: 0,
            taunted: false,
            time: 0.0,
            calm: look.calm,
            hands: None,
            holder: Holder::Nobody,
            shown: false,
            going: [0.0; 2],
            star: star::Star::default(),
            hold: None,
            view: View { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, fov: look.fov },
        }
    }

    /// Our gun's muzzle as it was last seen: how far right of the eye, above it and ahead of it.
    fn muzzle(&self) -> Vec3 {
        let through = |m: &Mat4, p: [f32; 3]| -> [f32; 3] {
            std::array::from_fn(|r| (0..3).map(|c| m[c][r] * p[c]).sum::<f32>() + m[3][r])
        };
        let hold = |p| self.hold.map_or(p, |h| through(&h, p));
        let [x, y, z] = match self.hands.filter(|_| self.motion.playing().is_none()) {
            Some(hands) => hold(through(&hands.place, ig_render::moments::tables().held().muzzle)),
            // Nobody sees it, or it is held up to be looked at: where it is as a rule (`beamFrom` in
            // gun/hold.ts), half a metre ahead.
            None => {
                let [right, up, _] = self.taste.gun.offset;
                match self.hold {
                    None => [0.16 + right, -0.16 + up, -0.5],
                    Some(_) => {
                        let [x, y, z] = hold([0.38 + right, -0.38 + up, -1.18]);
                        [x / -z * 0.5, y / -z * 0.5, -0.5]
                    }
                }
            }
        };
        [x, y, -z].map(f64::from)
    }

    /// What we have on, for a match without a server.
    pub fn dress(&mut self, ours: &Loadout) {
        self.ours.clone_from(ours);
        self.worn.remove(&Who::Me);
    }

    /// What the settings say of the gun, the beam and the effects. It may be told as often as one likes.
    pub fn obey(&mut self, taste: Taste) {
        self.taste = taste;
        let Taste { width, glow, time, others, kills, gun, .. } = taste;
        let held = ig_render::moments::tables().held();
        self.hold = held.hold(gun.size, gun.side == Side::Left, gun.side == Side::Middle);
        self.fx.levels(Levels { width, glow, time, others, kills });
    }

    /// Where the killcam's flight is, before the news and [`Show::step`] of each frame. Without it we
    /// fall apart at once.
    pub fn flight(&mut self, now: Option<Flight>) {
        self.flight = now;
    }

    /// For [`ig_render::moments::MomentsKit::tell`], before each picture.
    pub fn moments(&self) -> &Moments {
        self.fx.moments()
    }

    /// For the ears, after each [`Show::step`].
    pub fn cues(&mut self) -> std::vec::Drain<'_, Cue> {
        self.cues.drain(..)
    }

    /// Somebody else is called what we were called: nobody is dressed as they were.
    pub fn changed(&mut self) {
        self.worn.clear();
        self.habits.clear();
    }

    /// The colour every enemy is seen in from now on; `None`: each in their own.
    pub fn highlight(&mut self, color: Option<[f32; 3]>) {
        self.bright = color;
    }

    /// The kills our gun had counted when the match began, if it is one that counts.
    pub fn counter(&mut self, before: Option<u32>) {
        self.counted = before;
    }

    /// The gun we hold, if it is one of our own things: what it has counted, and what its plate says.
    pub fn holds(&mut self, gun: Option<&ig_items::Instance>) {
        self.counter(gun.and_then(|g| g.attrs.kills));
        self.plate = Plate::of(gun, self.ours.id(Slot::Finish));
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

    /// Once a frame, after the match.
    pub fn step(&mut self, game: &Game, clips: &Clips, dt: f32, look: Look, zoom: bool) {
        self.step_in((game, None), clips, dt, look, zoom);
    }

    /// `town`: how everybody is drawn at the Drive-in.
    pub fn step_in(&mut self, (game, town): (&Game, Option<&Drawn>), clips: &Clips, dt: f32, look: Look, zoom: bool) {
        self.time += dt;
        self.calm = look.calm;
        if std::mem::replace(&mut self.filming, game.filming()) != self.filming {
            self.again.clear();
        }
        self.take_back();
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

        // Where the Drive-in says how we stand, it also says from where that is seen.
        let lens = game.lens().filter(|_| town.is_none_or(|t| t.me.is_none()));
        let eyes = lens.is_none() && game.ourselves().is_none() && town.is_none_or(|t| t.eyes);
        let shown = game.alive() && eyes && !self.taste.gun.hidden;
        let trigger = Trigger {
            charge,
            since_shot: self.shots.get(&Who::Me).copied().unwrap_or(9.0),
            since_ready: if charge < 1.0 { 99.0 } else { self.since_ready },
            cooldown: RAIL_COOLDOWN as f32,
        };
        let gun = self.worn(Who::Me).dress.gun;
        let posed = self.hold_gun(game, (shown, gun.finish), trigger, zoomed, dt);
        let (yaw, pitch) = (game.me.yaw as f32, game.me.pitch as f32);
        let calm = f32::from(u8::from(!look.calm));
        // The gun alone dips on a landing: the middle of the picture is where a shot goes.
        self.view = View { eye: small(game.eye()), yaw, pitch: pitch - self.kick * calm, fov: self.fov };
        if let Some((death, them)) = killer {
            self.view = watching(game, death.at, them.feet, death.left as f32, KILLCAM_FOV);
        }
        if let Some(lens) = lens {
            self.view = fall::through(&lens, 0.0);
        }
        if self.shake > 1e-4 && !look.calm {
            for v in &mut self.view.eye {
                *v += (self.dice.roll() as f32 * 2.0 - 1.0) * self.shake;
            }
        }
        // Out of our own eyes the picture is as in a match, and so is that of a taunt seen from there.
        if let Some(shot) = town.filter(|t| !t.eyes && lens.is_none()).map(|t| t.shot) {
            let fov = (shot.fov as f32).to_radians();
            self.view = View { eye: small(shot.at), yaw: shot.yaw as f32, pitch: shot.pitch as f32, fov };
        }
        self.looked = if self.motion.inspecting() { self.looked + dt } else { 0.0 };
        let (flare, flare_turn) = (self.motion.flare, self.flare_turn);
        let owner = self.taste.gun.hands.then(|| {
            let dress = self.seen(Who::Me, game.team(), game.skin(Who::Me));
            Owner { dress, quiet: posed.quiet, air: posed.air, swing: posed.swing }
        });
        self.hands = shown.then_some(Hands { place: posed.place, trigger, gun, flare, flare_turn, owner });
        self.fx.moments_mut().carry = Carried {
            playing: self.motion.playing(),
            offset: self.taste.gun.offset,
            motion: self.taste.gun.motion,
            hold: self.hold,
            bold: [self.taste.width, self.taste.glow],
            lit: self.motion.lit(),
        };
        self.fallen(game, lens, dt, look);
        if !game.filming() && !look.calm {
            let (away, habits, fx) = (&mut self.away, &self.habits, &mut self.fx);
            away.back(game, |who, feet| {
                let spawn = habits.get(&who).copied().unwrap_or_default().spawn;
                fx.came(spawn, feet, close(game, feet));
            });
        }
        self.fx.step(&game.world, clips, self.view.eye, look.much(), dt);
        self.over(game, look);

        self.everybody(game, town, dt, look);
    }

    /// Our own end, one frame on.
    fn fallen(&mut self, game: &Game, lens: Option<Lens>, dt: f32, look: Look) {
        self.awake += dt;
        let Some(fall) = &mut self.fall else { return };
        let Some(flight) = self.flight.filter(|_| !game.alive() && !game.filming()) else {
            (self.fall, self.awake) = (None, 0.0);
            return;
        };
        let whole = fall.burst.is_none();
        fall.seen = fall.step(&mut self.fx, flight, lens, game.sight.aspect as f32, look.calm, dt);
        if whole && fall.burst.is_some() {
            self.cues.push(Cue::Burst);
        }
        if let Some(lens) = lens {
            self.view = fall::through(&lens, fall.kind.blow(flight.since));
        }
    }

    /// What lies over the picture.
    fn over(&mut self, game: &Game, look: Look) {
        let mut over = Over { light: 1.0 - 0.9 * ramp(1.0 - self.awake / WAKE), ..Over::default() };
        if let (Some(fall), Some(flight)) = (&self.fall, self.flight) {
            let roll = game.lens().map_or(0.0, |l| l.roll as f32) + 0.03 * fall.kind.blow(flight.since);
            let [gone, fly] = fall.grade(flight, !look.fine);
            over = Over {
                light: ramp(flight.left / 0.1),
                gone,
                fly,
                roll,
                us: fall.seen,
                parting: Some((fall.kind as u8, flight.since)),
                color: fall.color,
                calm: look.calm,
                low: !look.fine,
                ..over
            };
        }
        // What the others would leave on our screen is there before they do.
        if !look.calm && self.taste.parting {
            for (who, habit) in &self.habits {
                over.ready |= u16::from(*who != Who::Me) << habit.parting as u16;
            }
        }
        self.fx.moments_mut().over = over;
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
            people: &self.figures[..self.in_view],
            hands: self.hands,
            beams: self.fx.beams(),
            wrecks: self.fx.wrecks(),
            paper: self.fx.paper(),
            lamp: None,
        }
    }
}

/// So near to us that what rises there would be all we see.
fn close(game: &Game, feet: [f32; 3]) -> bool {
    let [x, _, z] = game.me.pos;
    (f64::from(feet[0]) - x).hypot(f64::from(feet[2]) - z) < 1.5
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
    use crate::play::News;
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

    const LOOK: Look = Look { fov: 1.2, zoom_fov: 0.6, calm: false, fine: true, lined: false };

    fn ready(bots: usize) -> (Game, Show, Clips) {
        let against = Against { mode: ig_net::message::Mode::Ffa, bots, skill: 2 };
        let game = Game::offline("deepend", against, 3).unwrap();
        (game, Show::new(&["#3b82f6".into()], LOOK), Clips::new(&crate::picture::assets().unwrap().body))
    }

    #[test]
    fn what_a_film_shows_is_not_counted_again() {
        let (mut game, mut show, clips) = ready(5);
        let run = |game: &mut Game, show: &mut Show| {
            game.step_time(0.02, 0, &mut Input::default);
            let (mut last, mut fell) = (None, 0);
            for news in std::mem::take(&mut game.news) {
                if let News::Kill { killer, .. } = &news {
                    (last, fell) = (Some(*killer), fell + 1);
                }
                show.news(game, &news);
            }
            show.step(game, &clips, 0.02, LOOK, false);
            (last, fell)
        };
        let winner = (0..9000).find_map(|_| {
            let last = run(&mut game, &mut show).0;
            last.filter(|who| show.streaks.get(who).is_some_and(|n| *n >= 2))
        });
        let winner = winner.expect("two in a row");
        let (live, kills) = (show.streaks.clone(), show.kills);
        game.over(winner);
        assert!(game.filming());
        let mut shown = 0;
        while game.filming() {
            shown += run(&mut game, &mut show).1;
            let most = show.again.values().max().copied().unwrap_or(0);
            assert!(usize::from(most) <= shown, "{most} in a row of {shown}");
        }
        assert!(shown > 0);
        assert_eq!((&show.streaks, show.kills), (&live, kills));
        run(&mut game, &mut show);
        assert!(show.again.is_empty());
        show.news(&game, &News::Fresh);
        assert!(show.streaks.is_empty() && show.kills == 0);
    }

    #[test]
    fn those_who_are_gone_are_forgotten() {
        let (game, mut show, clips) = ready(1);
        for i in 50..200 {
            show.habits.insert(Who::Bot(i), Habit::default());
            show.step(&game, &clips, 0.02, LOOK, false);
        }
        assert!(show.habits.len() <= 2 + GONE, "{}", show.habits.len());
    }

    /// The middle of the picture is where a shot goes, whatever the gun does.
    #[test]
    fn a_landing_moves_the_gun_and_not_the_picture() {
        let (game, mut show, clips) = ready(1);
        let mut places = Vec::new();
        show.news(&game, &News::Landed(30.0));
        for _ in 0..40 {
            show.step(&game, &clips, 0.01, LOOK, false);
            assert_eq!([show.view.yaw, show.view.pitch], [game.me.yaw as f32, game.me.pitch as f32]);
            places.push(show.hands.as_ref().unwrap().place[3][1]);
        }
        let (low, high) = places.iter().fold((9.0f32, -9.0f32), |(l, h), p| (l.min(*p), h.max(*p)));
        assert!(high - low > 0.01, "{low} {high}");
    }

    #[test]
    fn our_body_looks_where_we_looked() {
        let (mut game, mut show, clips) = ready(1);
        show.step(&game, &clips, 0.02, LOOK, false);
        (game.me.yaw, game.me.pitch) = (1.25, 0.5);
        let (at, by) = (game.me.pos, Who::Bot(0));
        game.die(by, at, ([at[0] + 20.0, at[1], at[2]], 3.0), None);
        assert!((game.me.yaw, game.me.pitch) != (1.25, 0.5));
        show.flight(Some(Flight { since: 0.0, there: 1.0, left: 2.0 }));
        let names = ["Juniper".to_owned(), "us".to_owned()];
        let sides = [game.side(by), game.side(Who::Me)];
        show.news(&game, &News::Kill { killer: by, victim: Who::Me, names, sides, skins: [0; 2], headshot: false, at });
        let fall = show.fall.as_ref().unwrap();
        assert_eq!((fall.yaw, fall.pitch), (1.25, 0.5));
    }
}
