//! Written by `tools/export/vectors-nav.ts` from the web game's own tables. Not by hand.

use crate::looks::Look;
use crate::skill::{Moves, Skill};

// rookie, easy, medium, hard.
pub const SKILL: [Skill; 4] = [
    Skill { sight_range: 40.0, fov: 0.9, near_sense: 3.0, reaction: 0.8, hearing: 24.0, memory: 3.0, aim_time: 0.2, aim_speed: 8.0, track_lag: 0.4, lead: 0.0, aim_noise: 0.05, flick_err: 0.28, fire_tol: 0.5, click_delay: [0.12, 0.3], patience: 0.5, fire_cooldown: 3.2, move_speed: 5.5, strafe_speed: 4.0, juke: [1.8, 3.5], tactics: 0.1 },
    Skill { sight_range: 40.0, fov: 0.9, near_sense: 3.0, reaction: 0.55, hearing: 24.0, memory: 3.0, aim_time: 0.2, aim_speed: 8.0, track_lag: 0.3, lead: 0.0, aim_noise: 0.034, flick_err: 0.28, fire_tol: 0.5, click_delay: [0.12, 0.3], patience: 0.5, fire_cooldown: 2.2, move_speed: 6.5, strafe_speed: 5.0, juke: [1.2, 2.8], tactics: 0.1 },
    Skill { sight_range: 58.0, fov: 1.1, near_sense: 5.0, reaction: 0.34, hearing: 42.0, memory: 6.0, aim_time: 0.14, aim_speed: 12.0, track_lag: 0.2, lead: 0.15, aim_noise: 0.019, flick_err: 0.16, fire_tol: 0.22, click_delay: [0.06, 0.16], patience: 0.9, fire_cooldown: 1.7, move_speed: 8.0, strafe_speed: 6.5, juke: [0.6, 1.6], tactics: 0.5 },
    Skill { sight_range: 76.0, fov: 1.3, near_sense: 7.0, reaction: 0.25, hearing: 62.0, memory: 9.0, aim_time: 0.1, aim_speed: 16.0, track_lag: 0.15, lead: 0.3, aim_noise: 0.012, flick_err: 0.1, fire_tol: 0.1, click_delay: [0.03, 0.09], patience: 1.3, fire_cooldown: 1.4, move_speed: 9.0, strafe_speed: 7.5, juke: [0.35, 1.1], tactics: 0.9 },
];

pub const MOVES: [Moves; 4] = [
    Moves { decide_interval: 0.6, jump_chance: 0.1, dodge_react: 0.1, air_jump_chance: 0.1, dash_chance: 0.04, boost_chance: 0.02, boost_cooldown: 8.0, air_rate: 2.5 },
    Moves { decide_interval: 0.5, jump_chance: 0.18, dodge_react: 0.22, air_jump_chance: 0.2, dash_chance: 0.1, boost_chance: 0.04, boost_cooldown: 6.0, air_rate: 2.5 },
    Moves { decide_interval: 0.38, jump_chance: 0.3, dodge_react: 0.42, air_jump_chance: 0.4, dash_chance: 0.22, boost_chance: 0.08, boost_cooldown: 4.0, air_rate: 4.0 },
    Moves { decide_interval: 0.3, jump_chance: 0.4, dodge_react: 0.6, air_jump_chance: 0.55, dash_chance: 0.32, boost_chance: 0.12, boost_cooldown: 3.0, air_rate: 6.0 },
];

pub const KIND_COST: [[f64; 5]; 4] = [[1.0, 1.6, 2.5, 3.5, 1.2], [1.0, 1.6, 2.5, 3.5, 1.2], [1.0, 1.2, 1.5, 1.8, 1.0], [1.0, 1.0, 1.1, 1.2, 1.0]];

pub const BOTS: [Look; 8] = [
    Look { name: "Vex", wears: &[("body", "body.classic"), ("dye", "skin.volt")] },
    Look { name: "Vandal", wears: &[("body", "body.classic"), ("dye", "skin.magenta"), ("hat", "hat.bandana"), ("parting", "parting.splat")] },
    Look { name: "Pulse", wears: &[("body", "body.classic"), ("dye", "skin.sky"), ("hat", "hat.headphones"), ("parting", "parting.signal")] },
    Look { name: "Pyro", wears: &[("body", "body.chunk"), ("dye", "skin.amber")] },
    Look { name: "Echo", wears: &[("body", "body.chunk"), ("dye", "skin.blaze"), ("parting", "parting.shattered")] },
    Look { name: "Frost", wears: &[("body", "body.chunk"), ("dye", "skin.cobalt"), ("hat", "hat.beanie"), ("parting", "parting.frostbite")] },
    Look { name: "Strafe", wears: &[("body", "body.dart"), ("dye", "skin.jade")] },
    Look { name: "Razor", wears: &[("body", "body.dart"), ("dye", "skin.violet"), ("face", "face.aviators")] },
];

/// Seconds of the taunt every bot has.
pub const TAUNT: f64 = 2.4;
