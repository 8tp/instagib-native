//! `src/game/bot-brain.ts`: one bot, its body and its mind. The methods are spread over the files of this
//! folder in the order of the web's own sections:
//!
//! - `see.rs`: whom it sees, hears and remembers, and whom it fights;
//! - `aim.rs`: the crosshair and the trigger;
//! - `fight.rs`: how it moves in a fight;
//! - `roam.rs`: where it goes otherwise;
//! - `walk.rs`: how it gets along a path;
//! - `body.rs`: the movement itself.
//!
//! The order of everything here is the web's, down to the order in which chance is asked: one roll more
//! or less and it is another bot. What looks odd is ported and not mended; `lib.rs` names it.

mod aim;
mod body;
mod fight;
mod roam;
mod see;
mod walk;

use ig_sim::constants::AIR_JUMPS;
use ig_sim::maths::{atan2, hypot, hypot3, max, min};
use ig_sim::{Arena, Events, Vec3, water};

use crate::path::Search;
use crate::skill::Level;
use crate::{Chance, EYE, HEIGHT, Objective, Shot, Target, World, rand, sub};
use roam::Goal;
use see::{Known, Track};
use walk::Traverse;

/// Seconds between two looks around, staggered from bot to bot.
const PERCEIVE_DT: f64 = 0.05;
/// Where a bot aims on a body, and the other place it looks for.
const CHEST: f64 = HEIGHT * 0.62;
const HEAD: f64 = HEIGHT * 0.9;
/// Metres, with some slack at both ends: a fight is kept between these.
const RANGE_MIN: f64 = 8.0;
const RANGE_MAX: f64 = 20.0;
/// Seconds from a kill to the taunt, and how long the taunt is.
const GLOAT_AFTER: f64 = 0.55;
pub const GLOAT: f64 = 2.6;
/// Room made at the start, so that hardly any tick later has to ask for more: for what there is about one
/// of each fighter, for the spots of a way, and for those around a place.
const SOME: usize = 16;
const WAY: usize = 128;
const NEAR: usize = 1024;

/// What became of it so far, for measuring.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub shots: u32,
    /// Jumps, boosts and the like that landed where they should, and those that did not; then the same
    /// by [`crate::Kind`].
    pub made: u32,
    pub failed: u32,
    pub made_kind: [u32; 6],
    pub failed_kind: [u32; 6],
    pub repaths: u32,
    /// Seconds it wanted to get on and did not.
    pub stuck: f64,
}

#[derive(Clone, Debug)]
pub struct Brain {
    /// What others know it by, in their [`Target`]s.
    pub id: usize,
    pub level: Level,
    pub team: Option<u8>,

    /// The feet.
    pub pos: Vec3,
    pub vel: Vec3,
    pub on_ground: bool,
    /// The crosshair. 0 looks along +z: half a turn from a player's.
    pub yaw: f64,
    pub pitch: f64,
    /// Whom it is fighting. None: it is on its way somewhere.
    pub engaged: Option<usize>,
    /// What its body did in the last tick, as [`ig_sim::Player`] tells it.
    pub events: Events,
    pub stats: Stats,

    yaw_vel: f64,
    pitch_vel: f64,
    /// How fast the clean angles to the target move, its own walking included, so that the smoothing
    /// does not trail behind by itself. None: no target yet to compare with.
    ff_yaw: Option<f64>,
    ff_pitch: f64,
    ff_yaw_rate: f64,
    ff_pitch_rate: f64,
    ff_id: Option<usize>,

    /// Seconds it stands still unless somebody shows up, and until it taunts.
    rest_left: f64,
    taunt_in: f64,
    clock: f64,
    frame: u64,
    objective: Option<Objective>,
    /// The one the goal was made for.
    headed_for: Option<Objective>,

    // What its body can do.
    air_jumps: u32,
    decide: f64,
    dash_left: f64,
    dash_wait: f64,
    dash_dir: [f64; 2],
    boost_wait: f64,
    last_boost: f64,
    /// The second half of a hop over something high.
    pending_air_jump: bool,
    /// No drifting this tick: it climbs past an overhang.
    brake_air: bool,
    was_on_ground: bool,
    leap_wait: f64,
    swim_blocked: bool,

    // What it knows. In the order they were learned, which decides between equals.
    perceive: f64,
    known: Vec<(usize, Known)>,
    tracks: Vec<(usize, Track)>,
    shot_at: f64,
    /// When somebody last died, and where they all did.
    death_at: f64,
    dead_at: Vec<(usize, Vec3)>,

    // The crosshair.
    perc_id: Option<usize>,
    perc: Vec3,
    perc_vel: Vec3,
    noise: [f64; 2],
    flick: [f64; 2],
    /// Seconds to the click, once on target.
    click: Option<f64>,
    off_target: f64,
    shoot_wait: f64,
    look: Option<Look>,
    glance: f64,

    // The way.
    goal: Option<Goal>,
    goals: u32,
    path: Vec<u32>,
    path_at: usize,
    steer_at: usize,
    steer: f64,
    hold: f64,
    trav: Option<Traverse>,
    trav_fails: u32,
    /// Links it failed on, and until when it shuns them.
    banned: Vec<((u32, u32), f64)>,
    best: f64,
    no_better: f64,
    recent_goals: Vec<Vec3>,
    goal_fails: u32,

    // The fight.
    strafe: f64,
    juke: f64,
    flip_wait: f64,
    /// -1 away, 1 closer, 0 fine.
    range: f64,
    reposition: f64,
    combat_path: bool,

    // Room to work in.
    search: Search,
    near: Vec<u32>,
    avoid: Vec<Vec3>,
    spawns: Vec<crate::spawns::Ranked>,
}

/// Where to look while nobody is about. The web holds on to the goal's own object here and later asks
/// whether it is still that one; `goal` is the number of that goal, 0 for a place of its own.
#[derive(Clone, Copy, Debug)]
struct Look {
    at: Vec3,
    goal: u32,
}

impl Brain {
    /// `level`: -1 to 1, see [`crate::skill`]. It is nowhere yet: [`Brain::respawn`] comes next.
    pub fn new(id: usize, spawn: Vec3, level: f64, chance: Chance) -> Brain {
        // The order the web asks in: the fields with a chance of their own, then the constructor.
        let strafe = if chance() < 0.5 { -1.0 } else { 1.0 };
        let reposition = rand(chance, 1.5, 3.5);
        let level = Level::new(level);
        let decide = rand(chance, 0.0, level.moves.decide_interval);
        let perceive = rand(chance, 0.0, PERCEIVE_DT);
        let juke = rand(chance, level.skill.juke[0], level.skill.juke[1]);
        Brain {
            id,
            level,
            team: None,
            pos: spawn,
            vel: [0.0; 3],
            on_ground: false,
            yaw: 0.0,
            pitch: 0.0,
            engaged: None,
            events: Events::default(),
            stats: Stats::default(),
            yaw_vel: 0.0,
            pitch_vel: 0.0,
            ff_yaw: None,
            ff_pitch: 0.0,
            ff_yaw_rate: 0.0,
            ff_pitch_rate: 0.0,
            ff_id: None,
            rest_left: 0.0,
            taunt_in: 0.0,
            clock: 0.0,
            frame: 0,
            objective: None,
            headed_for: None,
            air_jumps: AIR_JUMPS,
            decide,
            dash_left: 0.0,
            dash_wait: 0.0,
            dash_dir: [0.0; 2],
            boost_wait: 0.0,
            last_boost: f64::NEG_INFINITY,
            pending_air_jump: false,
            brake_air: false,
            was_on_ground: true,
            leap_wait: 0.0,
            swim_blocked: false,
            perceive,
            known: Vec::with_capacity(SOME),
            tracks: Vec::with_capacity(SOME),
            shot_at: 0.0,
            death_at: f64::NEG_INFINITY,
            dead_at: Vec::with_capacity(SOME),
            perc_id: None,
            perc: [0.0; 3],
            perc_vel: [0.0; 3],
            noise: [0.0; 2],
            flick: [0.0; 2],
            click: None,
            off_target: 0.0,
            shoot_wait: 0.0,
            look: None,
            glance: 0.0,
            goal: None,
            goals: 0,
            path: Vec::with_capacity(WAY),
            path_at: 0,
            steer_at: 0,
            steer: 0.0,
            hold: 0.0,
            trav: None,
            trav_fails: 0,
            banned: Vec::with_capacity(SOME),
            best: f64::INFINITY,
            no_better: 0.0,
            recent_goals: Vec::with_capacity(5),
            goal_fails: 0,
            strafe,
            juke,
            flip_wait: 0.0,
            range: 0.0,
            reposition,
            combat_path: false,
            search: Search::roomy(WAY),
            near: Vec::with_capacity(NEAR),
            avoid: Vec::with_capacity(3 * SOME),
            spawns: Vec::with_capacity(3 * SOME),
        }
    }

    pub fn eye(&self) -> Vec3 {
        [self.pos[0], self.pos[1] + EYE, self.pos[2]]
    }

    /// Alive again there, knowing nothing, and looking into the map. (A few things outlive it, as in the
    /// web: the links it shuns, the way it strafes, where it has lately been.)
    pub fn respawn(&mut self, at: Vec3, arena: &Arena, chance: Chance) {
        self.pos = at;
        self.vel = [0.0; 3];
        self.on_ground = false;
        self.was_on_ground = true;
        self.events = Events::default();
        self.air_jumps = AIR_JUMPS;
        self.dash_left = 0.0;
        self.dash_wait = 0.0;
        self.boost_wait = 0.0;
        self.pending_air_jump = false;
        (self.rest_left, self.taunt_in) = (0.0, 0.0);
        self.shot_at = 0.0;
        self.decide = rand(chance, 0.0, self.level.moves.decide_interval);
        self.known.clear();
        self.tracks.clear();
        self.dead_at.clear();
        self.death_at = f64::NEG_INFINITY;
        self.engaged = None;
        self.perc_id = None;
        self.click = None;
        self.off_target = 0.0;
        self.shoot_wait = 0.0;
        self.goal = None;
        self.path.clear();
        self.trav = None;
        self.hold = 0.0;
        self.combat_path = false;
        self.look = None;
        let [x0, _, z0, x1, _, z1] = arena.bounds;
        self.yaw = atan2((x0 + x1) / 2.0 - at[0], (z0 + z1) / 2.0 - at[2]) + rand(chance, -0.6, 0.6);
        self.pitch = 0.0;
        self.yaw_vel = 0.0;
        self.pitch_vel = 0.0;
    }

    /// It has just killed a person: it stands still for a taunt. [`Brain::take_taunt`] says when.
    pub fn gloat(&mut self) {
        self.taunt_in = GLOAT_AFTER;
        self.rest_left = GLOAT_AFTER + GLOAT;
    }

    pub fn resting(&self) -> bool {
        self.rest_left > 0.0
    }

    /// True once: play it now.
    pub fn take_taunt(&mut self) -> bool {
        if self.taunt_in <= 0.0 || self.rest_left > GLOAT || !self.on_ground {
            return false;
        }
        self.taunt_in = 0.0;
        true
    }

    /// Instead of a tick while the match has not begun.
    pub fn freeze(&mut self) {
        self.vel = [0.0; 3];
        self.events = Events::default();
    }

    /// Somebody shot, from there to there. It may hear it, and one that passes close makes it look.
    pub fn hear(&mut self, from: Vec3, to: Vec3, by: usize, team: Option<u8>, chance: Chance) {
        if by == self.id || (self.team.is_some() && self.team == team) {
            return;
        }
        let d = hypot3(from[0] - self.pos[0], from[1] - self.pos[1], from[2] - self.pos[2]);
        // How far from its chest the shot went by.
        let c = [self.pos[0], self.pos[1] + HEIGHT * 0.5, self.pos[2]];
        let [sx, sy, sz] = sub(to, from);
        let l2 = ig_sim::maths::or_one(sx * sx + sy * sy + sz * sz);
        let t = max(0.0, min(1.0, ((c[0] - from[0]) * sx + (c[1] - from[1]) * sy + (c[2] - from[2]) * sz) / l2));
        let miss = hypot3(from[0] + sx * t - c[0], from[1] + sy * t - c[1], from[2] + sz * t - c[2]);
        let near_miss = miss < 2.5 && d > 1.0;
        let tactics = self.level.skill.tactics;
        if !near_miss && d > self.level.skill.hearing {
            return;
        }
        if near_miss {
            self.shot_at = 1.2;
        }
        // Where it came from is only roughly known. Who knows the map better guesses better.
        let fuzz = (1.0 - tactics) * min(6.0, d * 0.08);
        let x = from[0] + rand(chance, -fuzz, fuzz);
        let z = from[2] + rand(chance, -fuzz, fuzz);
        self.remember(by, [x, from[1] - EYE, z]);
        if self.engaged.is_none() && (near_miss || chance() < 0.3 + tactics * 0.6) {
            self.look = Some(Look { at: from, goal: 0 });
            self.glance = rand(chance, 0.8, 1.6);
            self.drop_idle_goal();
        }
    }

    /// One tick. `targets`: everybody alive, where they stood when it began; it passes over itself and its
    /// own team. What it did is in `events`, where it is in `pos`, and a shot it takes comes back.
    pub fn tick(
        &mut self,
        dt: f64,
        world: &World,
        targets: &[Target],
        objective: Option<Objective>,
        chance: Chance,
    ) -> Option<Shot> {
        self.events = Events::default();
        if dt <= 0.0 {
            return None;
        }
        self.objective = objective;
        self.clock += dt;
        self.frame += 1;
        for wait in
            [&mut self.shoot_wait, &mut self.dash_left, &mut self.dash_wait, &mut self.boost_wait, &mut self.shot_at]
        {
            if *wait > 0.0 {
                *wait = max(0.0, *wait - dt);
            }
        }
        // These two end a little below 0.
        for wait in [&mut self.flip_wait, &mut self.decide] {
            if *wait > 0.0 {
                *wait -= dt;
            }
        }
        let clock = self.clock;
        self.banned.retain(|(_, until)| *until >= clock);

        self.look_around(dt, world, targets, chance);
        let target = self.pick_target(targets).map(|i| &targets[i]);
        if self.objective != self.headed_for && self.on_ground {
            self.headed_for = self.objective;
            self.goal = None;
            self.combat_path = false;
            self.hold = 0.0;
        }

        let mut wish = [0.0; 2];
        let mut air_rate = self.level.moves.air_rate;
        if let Some(target) = target {
            (self.rest_left, self.taunt_in) = (0.0, 0.0);
            if self.engaged != Some(target.id) {
                self.engage(chance);
            }
            self.engaged = Some(target.id);
            self.follow_target(dt, target, chance);
            wish = self.fight(dt, world, target, chance);
            if self.combat_path && self.trav.is_some() {
                air_rate = walk::AIR_RATE;
            }
        } else {
            if self.engaged.is_some() {
                self.disengage();
            }
            self.engaged = None;
            self.perc_id = None;
            if self.rest_left > 0.0 {
                self.rest_left -= dt;
            } else {
                wish = self.roam(dt, world, chance);
                if self.trav.is_some() {
                    air_rate = walk::AIR_RATE;
                }
            }
        }

        self.aim(dt, world, target, chance);
        self.integrate(dt, world, wish, air_rate);
        self.trigger(dt, world, target?, chance)
    }

    /// In the water, and not walking in it.
    fn swimming(&self, world: &World) -> bool {
        world.pool.is_some() && self.dash_left <= 0.0 && {
            let depth = self.depth(world);
            depth > if self.on_ground { water::FLOAT } else { water::HANDLED }
        }
    }

    fn depth(&self, world: &World) -> f64 {
        world.pool.map_or(0.0, |p| p.depth(self.pos))
    }

    /// Metres on the level.
    fn off(&self, p: Vec3) -> f64 {
        hypot(p[0] - self.pos[0], p[2] - self.pos[2])
    }

    fn drop_way(&mut self) {
        self.goal = None;
        self.path.clear();
        self.combat_path = false;
    }
}
