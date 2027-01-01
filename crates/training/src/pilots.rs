//! The pilots of `src/game/training/robots.ts`: who is at the keys of a robot. Each has dice of its own
//! and throws them in the web's order.

use ig_sim::Vec3;
use ig_sim::maths::{atan2, hypot, max, min, or_one};

use crate::dice::Dice;
use crate::robots::{Going, Me, Robot};
use crate::tables::Zone;

/// What a pilot wants this tick: a level way, 0 and 0 to let go, and buttons.
#[derive(Clone, Copy, Debug, Default)]
pub struct Order {
    pub way: [f64; 2],
    pub jump: bool,
    pub dash: bool,
    /// Yaw and pitch of the boost.
    pub boost: Option<[f64; 2]>,
}

fn go(way: [f64; 2]) -> Order {
    Order { way, ..Order::default() }
}

#[derive(Clone, Debug, Default)]
pub enum Pilot {
    #[default]
    Still,
    Peek(Peek),
    Strafe(Strafe),
    Flier(Flier),
    Drop(Drop),
    Shuffle(Shuffle),
    /// Around you, at the distance it came from: one hears the steps. After `stop` seconds it stands still
    /// to aim.
    Circle {
        side: f64,
        stop: f64,
    },
}

impl Pilot {
    pub fn order(&mut self, r: &mut Robot, dt: f64, me: &Me) -> Order {
        match self {
            Pilot::Still => Order::default(),
            Pilot::Peek(p) => p.order(r),
            Pilot::Strafe(p) => p.order(r, dt, me),
            Pilot::Flier(p) => p.order(r, dt),
            Pilot::Drop(p) => p.order(r, dt),
            Pilot::Shuffle(p) => p.order(r, dt),
            Pilot::Circle { stop, .. } if r.age > *stop => Order::default(),
            Pilot::Circle { side, .. } => {
                let (fx, fz) = (me.pos[0] - r.body.pos[0], me.pos[2] - r.body.pos[2]);
                let f = or_one(hypot(fx, fz));
                go([(-fz / f) * *side + (fx / f) * 0.25, (fx / f) * *side + (fz / f) * 0.25])
            }
        }
    }

    pub fn circle(mut dice: Dice, stop: f64) -> Pilot {
        Pilot::Circle { side: dice.sign(), stop }
    }
}

fn far(a: Vec3, x: f64, z: f64) -> f64 {
    hypot(x - a[0], z - a[2])
}

fn toward(r: &Robot, x: f64, z: f64) -> Order {
    let (dx, dz) = (x - r.body.pos[0], z - r.body.pos[2]);
    let d = hypot(dx, dz);
    let v = hypot(r.body.vel[0], r.body.vel[2]);
    go(if d < 0.15 + v * 0.07 { [0.0, 0.0] } else { [dx / d, dz / d] })
}

fn within(a: &Zone, x: f64, z: f64) -> bool {
    x > a.x0 && x < a.x1 && z > a.z0 && z < a.z1
}

/// Steps out from `hide` to `show`; once told to leave it goes back.
#[derive(Clone, Debug)]
pub struct Peek {
    pub hide: Vec3,
    pub show: Vec3,
    pub via: Option<Vec3>,
    past: bool,
}

impl Peek {
    pub fn new(hide: Vec3, show: Vec3, via: Option<Vec3>) -> Peek {
        Peek { hide, show, via, past: via.is_none() }
    }

    fn order(&mut self, r: &mut Robot) -> Order {
        let at = r.body.pos;
        if r.state == Going::Out {
            if far(at, self.hide[0], self.hide[2]) < 0.6 {
                r.state = Going::Gone;
            }
            if let Some(via) = self.via.filter(|_| self.past)
                && far(at, via[0], via[2]) > 0.7
            {
                return toward(r, via[0], via[2]);
            }
            self.past = false;
            return toward(r, self.hide[0], self.hide[2]);
        }
        if let Some(via) = self.via.filter(|_| !self.past) {
            if far(at, via[0], via[2]) < 0.7 {
                self.past = true;
            } else {
                return toward(r, via[0], via[2]);
            }
        }
        toward(r, self.show[0], self.show[2])
    }
}

/// Left and right in front of you, a new way every few tenths, sometimes a hop or a dash: how people
/// dodge.
#[derive(Clone, Debug)]
pub struct Strafe {
    area: Zone,
    dice: Dice,
    side: f64,
    left: f64,
    depth: f64,
    hop: bool,
    dash: bool,
}

impl Strafe {
    pub fn new(area: Zone, mut dice: Dice) -> Strafe {
        let (side, left) = (dice.sign(), dice.range(0.2, 0.7));
        Strafe { area, dice, side, left, depth: 0.0, hop: false, dash: false }
    }

    fn order(&mut self, r: &Robot, dt: f64, me: &Me) -> Order {
        const REACH: f64 = 0.9;
        let d = &mut self.dice;
        let at = r.body.pos;
        self.left -= dt;
        let (fx, fz) = (me.pos[0] - at[0], me.pos[2] - at[2]);
        let f = or_one(hypot(fx, fz));
        if self.left <= 0.0 {
            self.side = if d.chance(0.82) { -self.side } else { self.side };
            self.left = d.range(0.22, 0.85);
            self.depth = if d.chance(0.35) { d.range(-0.7, 0.7) } else { 0.0 };
            self.hop = d.chance(0.22);
            self.dash = !self.hop && d.chance(0.14);
        }
        let mut x = (-fz / f) * self.side + (fx / f) * self.depth;
        let mut z = (fx / f) * self.side + (fz / f) * self.depth;
        if !within(&self.area, at[0] + x * REACH, at[2] + z * REACH) {
            let other = [at[0] - (-fz / f) * self.side * REACH, at[2] - (fx / f) * self.side * REACH];
            if within(&self.area, other[0], other[1]) {
                self.side = -self.side;
                self.left = d.range(0.25, 0.8);
                x = (-fz / f) * self.side;
                z = (fx / f) * self.side;
            } else {
                x = (self.area.x0 + self.area.x1) / 2.0 - at[0];
                z = (self.area.z0 + self.area.z1) / 2.0 - at[2];
            }
        }
        let (jump, dash) = (self.hop && r.body.on_ground, self.dash && r.body.on_ground);
        self.hop &= !jump;
        self.dash &= !dash;
        Order { way: [x, z], jump, dash, boost: None }
    }
}

/// Hardly ever on the ground: a short run-up, then hops, air jumps, boosts.
#[derive(Clone, Debug)]
pub struct Flier {
    area: Zone,
    dice: Dice,
    to: [f64; 2],
    /// Seconds until the air jump, and those it may still spend on the ground.
    second: f64,
    run: f64,
}

const RUN_UP: f64 = 0.45;

impl Flier {
    pub fn new(area: Zone, mut dice: Dice) -> Flier {
        let to = spot(&area, &mut dice);
        Flier { area, dice, to, second: -1.0, run: RUN_UP }
    }

    fn elsewhere(&mut self, at: Vec3) {
        for _ in 0..6 {
            self.to = spot(&self.area, &mut self.dice);
            if far(at, self.to[0], self.to[1]) > 5.0 {
                return;
            }
        }
    }

    fn way(&self, at: Vec3) -> [f64; 2] {
        let (dx, dz) = (self.to[0] - at[0], self.to[1] - at[2]);
        let l = or_one(hypot(dx, dz));
        [dx / l, dz / l]
    }

    fn order(&mut self, r: &Robot, dt: f64) -> Order {
        let at = r.body.pos;
        let left = far(at, self.to[0], self.to[1]);
        if r.body.on_ground {
            if left < 3.0 {
                self.elsewhere(at);
            }
            self.run -= dt;
            let way = self.way(at);
            let speed = r.body.vel[0] * way[0] + r.body.vel[2] * way[1];
            if speed < 7.5 && self.run > 0.0 {
                return go(way);
            }
            self.run = RUN_UP;
            if self.dice.chance(0.25) {
                self.second = -1.0;
                return Order { boost: Some([atan2(-way[0], -way[1]), -1.35]), ..go(way) };
            }
            self.second = if self.dice.chance(0.5) { self.dice.range(0.12, 0.5) } else { -1.0 };
            return Order { jump: true, ..go(way) };
        }
        if left < 1.5 {
            self.elsewhere(at);
        }
        if self.second > 0.0 {
            self.second -= dt;
            if self.second <= 0.0 {
                if self.dice.chance(0.5) {
                    self.elsewhere(at);
                }
                return Order { jump: true, ..go(self.way(at)) };
            }
        }
        go(self.way(at))
    }
}

fn spot(area: &Zone, dice: &mut Dice) -> [f64; 2] {
    [dice.range(area.x0, area.x1), dice.range(area.z0, area.z1)]
}

/// Runs off a ledge, then lives on as a flier below or up there again.
#[derive(Clone, Debug)]
pub struct Drop {
    edge: Vec3,
    fly: Flier,
    off: bool,
}

impl Drop {
    pub fn new(edge: Vec3, area: Zone, dice: Dice) -> Drop {
        Drop { edge, fly: Flier::new(area, dice), off: false }
    }

    fn order(&mut self, r: &Robot, dt: f64) -> Order {
        let at = r.body.pos;
        self.off |= at[1] < self.edge[1] - 1.0 || far(at, self.edge[0], self.edge[2]) < 0.4;
        if self.off {
            return self.fly.order(r, dt);
        }
        let (dx, dz) = (self.edge[0] - at[0], self.edge[2] - at[2]);
        let l = or_one(hypot(dx, dz));
        let jump = r.body.on_ground && l < 2.4 && self.fly.dice.chance(0.05);
        Order { jump, ..go([dx / l, dz / l]) }
    }
}

/// Behind a low wall, on the move in short steps, with a stop between them.
#[derive(Clone, Debug)]
pub struct Shuffle {
    from: Vec3,
    to: Vec3,
    dice: Dice,
    k: f64,
    wait: f64,
}

impl Shuffle {
    pub fn new(from: Vec3, to: Vec3, mut dice: Dice) -> Shuffle {
        let k = dice.roll();
        Shuffle { from, to, dice, k, wait: 0.0 }
    }

    fn order(&mut self, r: &Robot, dt: f64) -> Order {
        let x = self.from[0] + (self.to[0] - self.from[0]) * self.k;
        let z = self.from[2] + (self.to[2] - self.from[2]) * self.k;
        if far(r.body.pos, x, z) >= 0.6 {
            return toward(r, x, z);
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = self.dice.range(0.25, 0.7);
            let step = self.dice.range(0.25, 0.6) * self.dice.sign();
            self.k = if self.k + step < 0.0 || self.k + step > 1.0 { self.k - step } else { self.k + step };
            self.k = max(0.0, min(1.0, self.k));
        }
        Order::default()
    }
}
