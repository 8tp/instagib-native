//! `src/game/training/robots.ts`: the robots of the drills. Each is a real [`Player`], with the very
//! physics we have, and a pilot at its keys.

use ig_sim::constants::{EYE_HEIGHT, PLAYER_HEIGHT, PLAYER_RADIUS};
use ig_sim::maths::{atan2, hypot, hypot3, or_one};
use ig_sim::{Aabb, Input, Player, Vec3, ray_box};

use crate::pilots::Pilot;
use crate::shots::{Aim, FlickWatch};

/// Whoever is in the drill, as of this tick.
#[derive(Clone, Copy, Debug)]
pub struct Me {
    pub pos: Vec3,
    pub yaw: f64,
    pub pitch: f64,
    pub on_ground: bool,
    /// Seconds until the gun is loaded.
    pub gun: f64,
}

impl Me {
    pub fn of(player: &Player, gun: f64) -> Me {
        Me { pos: player.pos, yaw: player.yaw, pitch: player.pitch, on_ground: player.on_ground, gun }
    }

    pub fn aim(&self) -> Aim {
        Aim { yaw: self.yaw, pitch: self.pitch }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Going {
    /// On its way or in place.
    In,
    /// Leaving.
    Out,
    /// Out of the drill.
    Gone,
}

/// The zone somebody is in, which keeps the next one out of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Zone(usize),
    Low(usize),
    Ledge,
    Behind,
    None,
}

#[derive(Clone, Debug)]
pub struct Robot {
    pub id: u32,
    pub name: &'static str,
    pub body: Player,
    /// Where it looks: 0 along +z, and up.
    pub yaw: f64,
    pub pitch: f64,
    pub age: f64,
    /// Drill time it came into view, and our view from then on.
    pub seen_at: Option<f64>,
    pub watch: Option<FlickWatch>,
    pub in_view: bool,
    /// Seconds until it is checked again whether we see it.
    pub look: f64,
    /// Drill time it will shoot at us.
    pub fires: Option<f64>,
    /// Drill time it goes back to where it came from.
    pub due: f64,
    /// Free practice: drill time of its next shot.
    pub wait: Option<f64>,
    /// It was shot at before.
    pub tried: bool,
    pub state: Going,
    pub heads_only: bool,
    pub key: Key,
    pilot: Pilot,
}

impl Robot {
    pub fn new(id: u32, name: &'static str, at: Vec3, pilot: Pilot, heads_only: bool) -> Robot {
        let mut body = Player::new(at);
        body.hold_to_hop = false;
        Robot {
            id,
            name,
            body,
            yaw: 0.0,
            pitch: 0.0,
            age: 0.0,
            seen_at: None,
            watch: None,
            in_view: false,
            look: 0.0,
            fires: None,
            due: f64::INFINITY,
            wait: None,
            tried: false,
            state: Going::In,
            heads_only,
            key: Key::None,
            pilot,
        }
    }

    pub fn step(&mut self, dt: f64, boxes: &[Aabb], me: &Me) {
        self.age += dt;
        let mut pilot = std::mem::take(&mut self.pilot);
        let o = pilot.order(self, dt, me);
        self.pilot = pilot;
        let [x, z] = o.way;
        let forward = hypot(x, z) > 0.01;
        if forward {
            self.body.yaw = atan2(-x, -z);
        }
        let input = Input {
            forward,
            jump: o.jump,
            dash: o.dash,
            boost: o.boost.is_some(),
            boost_aim: o.boost,
            ..Input::default()
        };
        self.body.step(input, dt, boxes, false);
        let (dx, dz) = (me.pos[0] - self.body.pos[0], me.pos[2] - self.body.pos[2]);
        self.yaw = atan2(dx, dz);
        self.pitch = atan2(me.pos[1] - self.body.pos[1], or_one(hypot(dx, dz)));
    }
}

/// Puts the player somewhere else, as the web's `resetMotion`: looking the same way, and nothing of what
/// the legs did before counts any more. ([`Player::respawn`] keeps the waits.)
pub fn put(player: &mut Player, pos: Vec3) {
    let fresh = Player::new(pos);
    let Player { yaw, pitch, hold_to_hop, .. } = std::mem::replace(player, fresh);
    (player.yaw, player.pitch, player.hold_to_hop) = (yaw, pitch, hold_to_hop);
}

/// What can be shot of somebody on these feet.
pub fn body_box([x, y, z]: Vec3) -> Aabb {
    Aabb {
        min: [x - PLAYER_RADIUS, y, z - PLAYER_RADIUS],
        max: [x + PLAYER_RADIUS, y + PLAYER_HEIGHT, z + PLAYER_RADIUS],
    }
}

/// How far the nearest wall is, `most` if there is none before. (`ig_sim::nearest_wall` divides in
/// another order, and the last bits with it.)
pub fn wall_at(boxes: &[Aabb], from: Vec3, dir: Vec3, most: f64) -> f64 {
    let mut best = most;
    for b in boxes {
        if let Some(t) = ray_box(from, dir, b)
            && t > 0.0
            && t < best
        {
            best = t;
        }
    }
    best
}

/// Whether any of four spots of the robot is in view: to the side, and up.
pub fn sees(boxes: &[Aabb], feet: Vec3, robot: Vec3) -> bool {
    let eye = [feet[0], feet[1] + EYE_HEIGHT, feet[2]];
    let flat = or_one(hypot(robot[0] - eye[0], robot[2] - eye[2]));
    let (rx, rz) = (-(robot[2] - eye[2]) / flat, (robot[0] - eye[0]) / flat);
    [(0.0, 1.1), (0.0, 1.7), (0.32, 1.3), (-0.32, 1.3)].iter().any(|(side, up)| {
        let d = [robot[0] + rx * side - eye[0], robot[1] + up - eye[1], robot[2] + rz * side - eye[2]];
        let len = hypot3(d[0], d[1], d[2]);
        wall_at(boxes, eye, d.map(|v| v / len), len) >= len - 0.05
    })
}
