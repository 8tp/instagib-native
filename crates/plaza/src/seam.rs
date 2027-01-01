//! What the game and the Drive-in tell each other, in plain data. [`crate::Plaza`] says when.

use ig_items::Loadout;
use ig_sim::Vec3;

use crate::folk::day::Motion;
use crate::pose::Pose;
use crate::view::Shot;
use crate::wire::{Shown, Who};

/// Somebody else, where the game has them in this picture.
#[derive(Clone, Copy, Debug)]
pub struct Other<'a> {
    /// Their connection, as `hub-meta` names it.
    pub id: &'a str,
    pub feet: Vec3,
    pub yaw: f64,
    pub pitch: f64,
}

/// One picture, before it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Frame<'a> {
    /// Seconds since the last one, and since the program began; and the server's clock in milliseconds.
    pub dt: f64,
    pub now: f64,
    pub clock: f64,
    /// Our feet where our eyes are drawn over them, and how far those are behind on a step: the body
    /// stands so much higher.
    pub feet: Vec3,
    pub lag: f64,
    pub vel: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    /// The player's own angle of view, up and down, in degrees.
    pub fov: f64,
    /// The window in the pages' pixels.
    pub size: [f64; 2],
    pub others: &'a [Other<'a>],
    /// The mouse turns us: nothing else has it, and nobody writes.
    pub playing: bool,
    /// A taunt of ours plays, and which way it has turned us.
    pub taunt: Option<f64>,
    /// The setting "Games hall".
    pub games: bool,
    pub calm: bool,
    pub fine: bool,
}

/// How somebody is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub feet: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    /// Instead of walking and aiming, and how far into it somebody is who begins it: not everybody at
    /// the same.
    pub pose: Option<(Pose, f64)>,
    /// The name over them.
    pub plate: bool,
    /// False: in the way of the picture, or the picture is taken from inside them.
    pub shown: bool,
}

/// Somebody who has left while their battle still goes on: still drawn, until it is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub id: Who,
    pub name: String,
    pub looks: Option<Loadout>,
    pub body: Body,
}

/// One of our own robots. What it looks like and where it comes from: `tables().places.residents`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Resident {
    pub feet: Vec3,
    pub yaw: f64,
    /// Turned to whoever is near: to the side and up.
    pub head: [f64; 2],
    /// What it does, as `tables().motions` has it, and for how long already.
    pub motion: Motion,
    pub since: f64,
    pub shown: bool,
}

/// Something the game has to do for the Drive-in, once.
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Put us there, standing still, without gliding over.
    Stand { feet: Vec3, yaw: f64 },
    /// End a taunt, and put the gun down that is looked at.
    Still,
    /// The hall with the machines is open, or its shutters are down: walls one cannot walk through,
    /// `tables().places.casino.shutters`.
    Hall { open: bool },
    /// Heard from where it is: `Ears::lot`.
    Cue { name: &'static str, at: Vec3, detail: f32 },
    /// Somebody else has won at a machine: `Ears::won`.
    Won { what: Shown, game: &'static str, at: Vec3 },
}

/// The picture, and what is in it. The game keeps one and hands it in again each time.
#[derive(Debug, Default)]
pub struct Drawn {
    /// Where it is taken from.
    pub shot: Shot,
    /// … from our own eyes, with the gun before them. Otherwise `me` is in it.
    pub eyes: bool,
    pub me: Option<Body>,
    /// As `Frame::others`, in that order.
    pub others: Vec<Body>,
    pub left: Vec<Left>,
    pub residents: Vec<Resident>,
    /// Which way we look for everybody else.
    pub yaw: f64,
    /// How many of the game's ticks there are between two of our positions.
    pub every: u32,
    pub wants: Vec<Want>,
}
