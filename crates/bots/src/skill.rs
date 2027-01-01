//! How good a bot is: one number from -1 to 1, and the tables it blends (`BOT_DIFFICULTY` and
//! `atBotLevel` of `src/game/constants.ts`, `BOT_MOVE` and `KIND_COST` of `bot-brain.ts`). The numbers
//! themselves are in `tables.rs`, which the exporter writes.

use ig_sim::maths::{max, min};

use crate::tables::{KIND_COST, MOVES, SKILL};

/// The names a player knows are stops on the one scale.
pub const ROOKIE: f64 = -1.0;
pub const EASY: f64 = 0.0;
pub const MEDIUM: f64 = 0.5;
pub const HARD: f64 = 1.0;

/// What makes a bot dangerous, and human.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    /// How far it spots and fights somebody, in metres.
    pub sight_range: f64,
    /// Half the angle it notices things in.
    pub fov: f64,
    /// Nearer than this one is noticed from any side.
    pub near_sense: f64,
    /// Seconds from seeing somebody to aiming at them, a quarter more or less.
    pub reaction: f64,
    /// Metres a shot is heard.
    pub hearing: f64,
    /// Seconds somebody lost from sight is remembered and hunted.
    pub memory: f64,
    /// Seconds the crosshair takes, and its greatest speed.
    pub aim_time: f64,
    pub aim_speed: f64,
    /// Seconds its idea of a moving target trails the truth, and the share of that it makes up for.
    pub track_lag: f64,
    pub lead: f64,
    /// How much the crosshair wobbles, and the share of a flick it misses by.
    pub aim_noise: f64,
    pub flick_err: f64,
    /// Metres beside the target it shoots all the same.
    pub fire_tol: f64,
    /// From on target to the trigger, at least and at most.
    pub click_delay: [f64; 2],
    /// Seconds it waits for a clean shot before it tries its luck.
    pub patience: f64,
    pub fire_cooldown: f64,
    /// On the way somewhere, and in a fight.
    pub move_speed: f64,
    pub strafe_speed: f64,
    /// Seconds between two turns of the strafe, at least and at most.
    pub juke: [f64; 2],
    /// How much it knows of the map: good ground, where somebody will come back, where to aim early.
    pub tactics: f64,
}

/// How it moves in a fight, decided a few times a second and never by the tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moves {
    /// Seconds between two decisions.
    pub decide_interval: f64,
    /// The chances, at each decision: a hop, a jump aside when shot at, the jump in the air at the top
    /// of a hop, a dash, a boost.
    pub jump_chance: f64,
    pub dodge_react: f64,
    pub air_jump_chance: f64,
    pub dash_chance: f64,
    pub boost_chance: f64,
    /// Seconds between two boosts.
    pub boost_cooldown: f64,
    /// How hard it steers in the air, a second.
    pub air_rate: f64,
}

/// Everything `level` decides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub skill: Skill,
    pub moves: Moves,
    /// How dear the extra of each kind of link is to it. There are six kinds and five numbers, as in
    /// the web: a door has no extra.
    pub kind_cost: [f64; 5],
}

impl Level {
    /// From [`ROOKIE`] to [`HARD`], and anything between.
    pub fn new(level: f64) -> Level {
        let l = max(-1.0, min(1.0, level));
        let (from, t) = match l {
            _ if l < 0.0 => (0, l + 1.0),
            _ if l <= 0.5 => (1, l * 2.0),
            _ => (2, l * 2.0 - 1.0),
        };
        // The stops are the tables' own numbers, without a rounding.
        let (from, t) = if t == 1.0 { (from + 1, 0.0) } else { (from, t) };
        let to = if t == 0.0 { from } else { from + 1 };
        Level {
            skill: SKILL[from].blend(&SKILL[to], t),
            moves: MOVES[from].blend(&MOVES[to], t),
            kind_cost: KIND_COST[from].blend(&KIND_COST[to], t),
        }
    }
}

trait Blend {
    fn blend(&self, to: &Self, t: f64) -> Self;
}

impl Blend for f64 {
    fn blend(&self, to: &f64, t: f64) -> f64 {
        self + (to - self) * t
    }
}

impl<const N: usize> Blend for [f64; N] {
    fn blend(&self, to: &[f64; N], t: f64) -> [f64; N] {
        std::array::from_fn(|i| self[i].blend(&to[i], t))
    }
}

macro_rules! blend {
    ($of:ident: $($field:ident)*) => {
        impl Blend for $of {
            fn blend(&self, to: &$of, t: f64) -> $of {
                $of { $($field: self.$field.blend(&to.$field, t)),* }
            }
        }
    };
}

blend!(Skill: sight_range fov near_sense reaction hearing memory aim_time aim_speed track_lag lead aim_noise
    flick_err fire_tol click_delay patience fire_cooldown move_speed strafe_speed juke tactics);
blend!(Moves: decide_interval jump_chance dodge_react air_jump_chance dash_chance boost_chance boost_cooldown air_rate);
