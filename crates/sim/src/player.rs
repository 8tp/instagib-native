//! `src/game/player.ts`: one player, one tick at a time.

use crate::arena::Ground;
use crate::boxes::{Aabb, Vec3, floor_under, ray_box_normal, slide, slide_stepped};
use crate::carry::{carry_under, slide_below};
use crate::constants::*;
use crate::doors::{DoorWay, door_at};
use crate::maths::{cos, hypot, or_one, sin};
use crate::water::{LEAP_COOLDOWN, Swim, swim};

const BODY: Vec3 = [PLAYER_RADIUS * 2.0, PLAYER_HEIGHT, PLAYER_RADIUS * 2.0];

/// Keys held, and presses since the last tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    /// A stick: to the right and forward, at most 1 long. It goes any way, and slower where it is not pushed
    /// all the way; never faster than a key, and only while none is held.
    pub way: [f64; 2],
    /// Pressed since the last tick, which any jump needs …
    pub jump: bool,
    /// … or held, which hops on every landing.
    pub jump_held: bool,
    pub dash: bool,
    pub boost: bool,
    /// Where we looked when boost was pressed, yaw and pitch. None: where we look now.
    pub boost_aim: Option<[f64; 2]>,
}

/// What happened in the last step, for sound and feel. Nothing reads it back.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Events {
    pub jumped: bool,
    pub air_jumped: bool,
    pub wall_jumped: bool,
    /// Where the boost met the surface.
    pub boosted: Option<Vec3>,
    /// The way of the dash, level.
    pub dashed: Option<[f64; 2]>,
    /// How fast the ground came.
    pub landed: Option<f64>,
    /// How far the feet were lifted onto a ledge. The camera follows softly. Below 0: down a slide.
    pub stepped: f64,
    /// Jumped clear of the water. `jumped` is set too.
    pub leapt: bool,
    /// Went through this door. `pos`, `vel` and `yaw` are those on the far side already.
    pub door: Option<DoorWay>,
}

#[derive(Clone, Debug)]
pub struct Player {
    /// The feet.
    pub pos: Vec3,
    pub vel: Vec3,
    /// Set by the mouse between steps. 0 looks along -z, and it grows to the left.
    pub yaw: f64,
    pub pitch: f64,
    pub on_ground: bool,
    pub dash_cooldown: f64,
    pub boost_cooldown: f64,
    /// Whether a surface to boost from is near enough.
    pub boost_in_range: bool,
    pub events: Events,
    /// Holding jump hops on every landing: a setting, on by default.
    pub hold_to_hop: bool,
    /// The floor under the feet moves, and this way, x and z. None: it does not.
    pub floor: Option<[f64; 2]>,
    /// Seconds a press still waits for the ground.
    jump_wait: f64,
    dash_wait: f64,
    /// Seconds until the next leap off the water.
    leap_wait: f64,
    air_jumps: u32,
    dash_left: f64,
    dash_dir: [f64; 2],
    boost_air: f64,
    wall: Option<Vec3>,
    wall_left: f64,
}

impl Player {
    pub fn new(pos: Vec3) -> Player {
        Player {
            pos,
            vel: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            dash_cooldown: 0.0,
            boost_cooldown: 0.0,
            boost_in_range: false,
            events: Events::default(),
            hold_to_hop: true,
            floor: None,
            jump_wait: 0.0,
            dash_wait: 0.0,
            leap_wait: 0.0,
            air_jumps: AIR_JUMPS,
            dash_left: 0.0,
            dash_dir: [0.0; 2],
            boost_air: 0.0,
            wall: None,
            wall_left: 0.0,
        }
    }

    /// Somewhere else, standing still, looking the same way. As in the web game whoever dashed or
    /// boosted just before still waits for the next one.
    pub fn respawn(&mut self, pos: Vec3) {
        (self.pos, self.vel, self.on_ground, self.events) = (pos, [0.0; 3], false, Events::default());
    }

    pub fn eye(&self) -> Vec3 {
        [self.pos[0], self.pos[1] + EYE_HEIGHT, self.pos[2]]
    }

    pub fn dashing(&self) -> bool {
        self.dash_left > 0.0
    }

    pub fn speed(&self) -> f64 {
        hypot(self.vel[0], self.vel[2])
    }

    /// One tick on a map of nothing but boxes. `frozen`: before a match one may look around and no more.
    pub fn step(&mut self, input: Input, dt: f64, boxes: &[Aabb], frozen: bool) {
        self.step_on(input, dt, &Ground::plain(boxes), frozen);
    }

    /// One tick on any map: `arena.ground(match_ms)`.
    pub fn step_on(&mut self, input: Input, dt: f64, ground: &Ground, frozen: bool) {
        let boxes = ground.boxes;
        self.events = Events::default();
        if frozen {
            self.vel = [0.0; 3];
            (self.jump_wait, self.dash_wait) = (0.0, 0.0);
            return;
        }
        // A press the ground wasn't there for is kept for a moment. One that waited for a landing
        // that didn't come is the air jump after all.
        let mut late = false;
        if self.jump_wait > 0.0 {
            self.jump_wait = (self.jump_wait - dt).max(0.0);
            late = self.jump_wait == 0.0;
        }
        self.dash_wait = (self.dash_wait - dt).max(0.0);
        self.leap_wait = (self.leap_wait - dt).max(0.0);

        let (fx, fz) = (-sin(self.yaw), -cos(self.yaw));
        let (sx, sz) = (cos(self.yaw), -sin(self.yaw));
        let (mut wx, mut wz) = (0.0, 0.0);
        for (held, x, z) in
            [(input.forward, fx, fz), (input.back, -fx, -fz), (input.right, sx, sz), (input.left, -sx, -sz)]
        {
            if held {
                wx += x;
                wz += z;
            }
        }
        let mut part = 1.0;
        let keys = input.forward || input.back || input.left || input.right;
        if input.way != [0.0; 2] && !keys {
            let [x, y] = input.way;
            (wx, wz) = (sx * x + fx * y, sz * x + fz * y);
            part = hypot(x, y).min(1.0);
        }
        let wish = hypot(wx, wz);
        if wish > 0.0 {
            wx /= wish;
            wz /= wish;
        }

        let eye = self.eye();
        let [yaw, pitch] = input.boost_aim.filter(|_| input.boost).unwrap_or([self.yaw, self.pitch]);
        let cp = cos(pitch);
        let look = [-sin(yaw) * cp, sin(pitch), -cos(yaw) * cp];
        let mut probe: Option<(f64, Vec3)> = None;
        for b in boxes {
            if let Some(hit) = ray_box_normal(eye, look, b)
                && hit.0 > 1e-3
                && probe.is_none_or(|best| hit.0 < best.0)
            {
                probe = Some(hit);
            }
        }
        let probe = probe.filter(|p| p.0 <= BOOST_RANGE);
        self.boost_in_range = probe.is_some();

        let press = input.jump;
        let dash_now = (input.dash || self.dash_wait > 0.0)
            && self.on_ground
            && self.dash_cooldown <= 0.0
            && self.dash_left <= 0.0;
        // The tick that jumps skips the friction, so landing and jumping at once keeps the speed. A
        // dash asked for in the same tick goes first; a press then jumps out of it.
        let hop = self.on_ground
            && self.dash_left <= 0.0
            && (press || self.jump_wait > 0.0 || (self.hold_to_hop && input.jump_held))
            && !dash_now;
        let belt = if self.on_ground { carry_under(boxes, ground.belts, self.pos) } else { None };
        let depth = ground.pool.map_or(0.0, |p| p.depth(self.pos));
        let swims = depth > 0.0 && self.dash_left <= 0.0;
        let mut jump_handled = false;
        if self.dash_left > 0.0 {
            self.vel = [self.dash_dir[0] * DASH_SPEED, 0.0, self.dash_dir[1] * DASH_SPEED];
        } else if swims {
            jump_handled = self.swim(depth, [wx, wz], input.jump_held, press || hop, dt);
        } else {
            // On a floor that moves, everything up to the jump is meant against that floor.
            if let Some([x, z]) = belt {
                self.vel[0] -= x;
                self.vel[2] -= z;
            }
            if self.on_ground && !hop {
                self.rub(dt);
            }
            let full = if wish > 0.0 { WALK_SPEED * part } else { 0.0 };
            if self.on_ground {
                self.accelerate(wx, wz, full, full, GROUND_ACCEL, dt);
            } else {
                let bonus = if self.boost_air > 0.0 { BOOST_AIRCTRL_BONUS } else { 0.0 };
                self.accelerate(wx, wz, full, full.min(AIR_WISHSPEED_CAP + bonus), AIR_ACCEL, dt);
                self.carve(wx, wz, dt);
            }
            if let Some([x, z]) = belt {
                self.vel[0] += x;
                self.vel[2] += z;
            }
            self.vel[1] -= GRAVITY * dt;
            let speed = self.speed();
            if speed > MAX_HORIZONTAL_SPEED {
                let scale = MAX_HORIZONTAL_SPEED / speed;
                self.vel[0] *= scale;
                self.vel[2] *= scale;
            }
        }

        if jump_handled {
            self.jump_wait = 0.0;
        } else if hop {
            self.jump();
            self.events.jumped = true;
        } else if self.dash_left > 0.0 {
            // A press ends the dash and takes its speed along. Past an edge it is the air jump.
            if press || self.jump_wait > 0.0 {
                if floor_under(self.pos, BODY, 0.05, boxes).is_some() {
                    self.jump();
                    self.events.jumped = true;
                } else if self.air_jumps > 0 {
                    self.jump();
                    self.jumped_in_air();
                } else if press {
                    self.jump_wait = JUMP_BUFFER + dt;
                }
            }
        } else if press && self.on_ground {
            self.jump_wait = JUMP_BUFFER + dt; // The dash starting now goes first.
        } else if let Some(wall) = self.wall.filter(|_| press && self.wall_left > 0.0) {
            self.jump_off(wall);
        } else if press && (self.air_jumps == 0 || self.lands_within(JUMP_BUFFER, dt, boxes)) {
            self.jump_wait = JUMP_BUFFER + dt;
        } else if (press || late) && !self.on_ground && self.air_jumps > 0 {
            self.jump();
            self.jumped_in_air();
        }
        if input.boost
            && self.boost_cooldown <= 0.0
            && let Some((t, normal)) = probe
        {
            self.boost(normal, look);
            self.events.boosted = Some([eye[0] + look[0] * t, eye[1] + look[1] * t, eye[2] + look[2] * t]);
        }
        // Only from the ground: in the air it would be a free hover.
        if input.dash {
            self.dash_wait = JUMP_BUFFER + dt;
        }
        if dash_now && self.on_ground {
            self.dash_wait = 0.0;
            self.dash_dir = if wish > 0.0 { [wx, wz] } else { [fx, fz] };
            self.dash_left = DASH_DURATION;
            self.dash_cooldown = DASH_COOLDOWN;
            self.events.dashed = Some(self.dash_dir);
        }

        for timer in [&mut self.dash_left, &mut self.dash_cooldown, &mut self.boost_cooldown, &mut self.boost_air] {
            if *timer > 0.0 {
                *timer = (*timer - dt).max(0.0);
            }
        }
        if self.wall_left > 0.0 {
            self.wall_left = (self.wall_left - dt).max(0.0);
            if self.wall_left == 0.0 {
                self.wall = None;
            }
        }
        self.go(dt, ground, belt.is_some() && !swims);
        self.go_through(ground.ways);
    }

    /// What the water does instead of running, gravity and the jump. Whether it used the press.
    fn swim(&mut self, depth: f64, wish: [f64; 2], jump_held: bool, jump: bool, dt: f64) -> bool {
        let Player { vel, on_ground, leap_wait, .. } = *self;
        let launched = self.boost_air > 0.0;
        let to = swim(&Swim { vel, depth, on_ground, wish, scale: 1.0, jump_held, jump, leap_wait, launched, dt });
        self.vel = to.vel;
        if to.leapt {
            self.leap_wait = LEAP_COOLDOWN;
            self.air_jumps = AIR_JUMPS;
            (self.events.jumped, self.events.leapt) = (true, true);
        } else if to.jump_handled && self.on_ground {
            self.on_ground = false;
            self.events.jumped = true;
        }
        to.jump_handled
    }

    /// The same step, going on out of the other door.
    fn go_through(&mut self, ways: &[DoorWay]) {
        let Some(door) = door_at(ways, self.pos) else { return };
        self.pos = door.carried(self.pos);
        [self.vel[0], self.vel[2]] = door.turned([self.vel[0], self.vel[2]]);
        self.dash_dir = door.turned(self.dash_dir);
        self.yaw += door.turn;
        self.events.door = Some(*door);
        (self.wall, self.wall_left) = (None, 0.0);
    }

    fn rub(&mut self, dt: f64) {
        let speed = self.speed();
        if speed > 0.0 {
            let drop = speed.max(STOP_SPEED) * FRICTION * dt;
            let scale = (speed - drop).max(0.0) / speed;
            self.vel[0] *= scale;
            self.vel[2] *= scale;
        }
    }

    /// Off the ground or out of the air. Ends a dash.
    fn jump(&mut self) {
        self.vel[1] = JUMP_SPEED;
        self.on_ground = false;
        self.dash_left = 0.0;
        self.jump_wait = 0.0;
    }

    fn jumped_in_air(&mut self) {
        self.air_jumps -= 1;
        self.events.air_jumped = true;
    }

    /// Away from the wall, on top of the speed along it.
    fn jump_off(&mut self, wall: Vec3) {
        let out = self.vel[0] * wall[0] + self.vel[2] * wall[2];
        let push = WALL_PUSH.max(out * WALL_KEEP);
        for a in [0, 2] {
            self.vel[a] = (self.vel[a] - wall[a] * out) * WALL_KEEP + wall[a] * push;
        }
        self.vel[1] = WALL_JUMP_UP;
        self.wall = None;
        self.wall_left = 0.0;
        self.jump_wait = 0.0;
        self.air_jumps = AIR_JUMPS;
        self.events.wall_jumped = true;
    }

    /// Whether the feet touch down within `seconds`, moving as now.
    fn lands_within(&self, seconds: f64, dt: f64, boxes: &[Aabb]) -> bool {
        if self.vel[1] > GRAVITY * seconds {
            return false;
        }
        let (mut pos, mut fall, mut t) = (self.pos, self.vel[1], 0.0);
        while t < seconds {
            let moved = slide(pos, BODY, [self.vel[0] * dt, fall * dt, self.vel[2] * dt], boxes);
            if moved.on_ground {
                return true;
            }
            pos = moved.pos;
            fall -= GRAVITY * dt;
            t += dt;
        }
        false
    }

    /// Away from the surface aimed at, and a little forward.
    fn boost(&mut self, n: Vec3, look: Vec3) {
        let into = self.vel[0] * n[0] + self.vel[1] * n[1] + self.vel[2] * n[2];
        if into < 0.0 {
            for a in 0..3 {
                self.vel[a] -= n[a] * into;
            }
        }
        let level = or_one(hypot(look[0], look[2]));
        let d = [n[0] + BOOST_FORWARD_BIAS * (look[0] / level), n[1], n[2] + BOOST_FORWARD_BIAS * (look[2] / level)];
        let len = or_one((d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt());
        for a in 0..3 {
            self.vel[a] += d[a] / len * BOOST_IMPULSE;
        }
        self.on_ground = false;
        self.air_jumps = AIR_JUMPS;
        self.boost_cooldown = BOOST_COOLDOWN;
        self.boost_air = BOOST_AIRCTRL_TIME;
    }

    fn go(&mut self, dt: f64, ground: &Ground, sliding: bool) {
        let boxes = ground.boxes;
        let falling = self.vel[1];
        let (mut moved, stepped) = slide_stepped(self.pos, BODY, self.vel.map(|v| v * dt), boxes, STEP_UP);
        self.pos = moved.pos;
        self.events.stepped = stepped;
        // Down a slide, from box to box, without leaving it.
        if sliding
            && self.on_ground
            && !moved.on_ground
            && let Some(next) = slide_below(boxes, ground.belts, self.pos)
        {
            self.events.stepped = next + 1e-4 - self.pos[1];
            self.pos[1] = next + 1e-4;
            (moved.on_ground, moved.blocked[1]) = (true, true);
        }
        for a in 0..3 {
            if moved.blocked[a] {
                self.vel[a] = 0.0;
            }
        }
        let was = std::mem::replace(&mut self.on_ground, moved.on_ground);
        if self.on_ground && !was {
            self.air_jumps = AIR_JUMPS;
            self.events.landed = Some((-falling).max(0.0));
        }
        self.floor = if self.on_ground { carry_under(boxes, ground.belts, self.pos) } else { None };
        if !self.on_ground && moved.wall.is_some() {
            self.wall = moved.wall;
            self.wall_left = WALL_JUMP_GRACE;
        }
    }

    /// Quake's PM_Accelerate, with Source's split of how much and how fast.
    fn accelerate(&mut self, wx: f64, wz: f64, full: f64, cap: f64, accel: f64, dt: f64) {
        if cap <= 0.0 {
            return;
        }
        let add = cap - (self.vel[0] * wx + self.vel[2] * wz);
        if add <= 0.0 {
            return;
        }
        let by = (accel * full * dt).min(add);
        self.vel[0] += wx * by;
        self.vel[2] += wz * by;
    }

    /// CPM's air control: turns the speed and keeps its size.
    fn carve(&mut self, wx: f64, wz: f64, dt: f64) {
        let speed = self.speed();
        if hypot(wx, wz) < 1e-3 || speed < 1e-3 {
            return;
        }
        let (vx, vz) = (self.vel[0] / speed, self.vel[2] / speed);
        let dot = vx * wx + vz * wz;
        if dot > 0.0 {
            let k = 32.0 * AIR_CONTROL * dot * dot * dt;
            let (mut vx, mut vz) = (vx * speed + wx * k, vz * speed + wz * k);
            let len = hypot(vx, vz);
            if len > 1e-6 {
                vx /= len;
                vz /= len;
            }
            self.vel[0] = vx * speed;
            self.vel[2] = vz * speed;
        }
    }
}
