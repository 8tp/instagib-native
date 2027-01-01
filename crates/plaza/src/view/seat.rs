//! Whoever sits at a machine, as drawn: a step to the seat, how they sit while they wait, play and win,
//! and the picture of ourselves there. Only a picture: the server has put them on the seat already.

use std::collections::HashMap;

use ig_sim::{Aabb, Vec3};

use super::shoulder::room;
use super::swing::Swing;
use super::trade::in_the_way;
use super::{Shot, along, clear_line, flat, len, minus, mixed, raised, round, smooth};
use crate::corner::Corner;
use crate::pose::Pose;
use crate::tables::{Seat, tables};
use crate::wire::Shown;

/// From where they stood to the seat.
const DOWN_SEC: f64 = 0.45;
/// From farther away nobody is seen to walk over.
const NEAR: f64 = 5.0;

#[derive(Clone, Debug)]
pub struct Sitter {
    pub seat: usize,
    pub at: Vec3,
    pub yaw: f64,
    /// A round is being played.
    on: bool,
    stands: bool,
    from: (Vec3, f64),
    t: f64,
    glad: Option<(Pose, f64)>,
}

impl Sitter {
    fn new(n: usize, seat: &Seat, from: (Vec3, f64)) -> Sitter {
        let (at, yaw) = from;
        Sitter { seat: n, at, yaw, on: false, stands: seat.stand, from, t: 0.0, glad: None }
    }

    pub fn pose(&self) -> Pose {
        match (self.glad, self.stands, self.on) {
            (Some((pose, _)), ..) => pose,
            (None, true, true) => Pose::BoardPlay,
            (None, true, false) => Pose::Board,
            (None, false, true) => Pose::SeatPlay,
            (None, false, false) => Pose::Seat,
        }
    }

    fn won(&mut self, what: Shown) {
        let pose = match (self.stands, what == Shown::Win) {
            (true, true) => Pose::BoardWin,
            (true, false) => Pose::BoardCheer,
            (false, true) => Pose::SeatWin,
            (false, false) => Pose::SeatCheer,
        };
        // Still glad about the large one.
        if self.glad.is_some_and(|(p, _)| p != pose) && what == Shown::Win {
            return;
        }
        let seconds = tables().poses.seconds.get(pose.name()).copied().unwrap_or(2.0);
        self.glad = Some((pose, seconds));
    }

    fn step(&mut self, seat: &Seat, dt: f64) {
        self.t = (self.t + dt / DOWN_SEC).min(1.0);
        let s = smooth(self.t);
        let (from, yaw) = self.from;
        self.at = mixed(from, seat.at, s);
        self.yaw = yaw + round(seat.yaw - yaw) * s;
        if let Some((_, left)) = &mut self.glad {
            *left -= dt;
            self.glad.take_if(|(_, left)| *left <= 0.0);
        }
    }
}

#[derive(Debug)]
pub struct Sitters {
    by: HashMap<String, Sitter>,
    /// Everybody who sits there already when we come in just sits.
    fresh: bool,
}

impl Default for Sitters {
    fn default() -> Sitters {
        Sitters { by: HashMap::new(), fresh: true }
    }
}

impl Sitters {
    pub fn of(&self, id: &str) -> Option<&Sitter> {
        self.by.get(id)
    }

    pub fn won(&mut self, id: &str, what: Shown) {
        if let Some(s) = self.by.get_mut(id) {
            s.won(what);
        }
    }

    /// Once a frame. `where_is`: where somebody is, before they sit, and how they look.
    pub fn step(&mut self, corner: &Corner, where_is: impl Fn(&str) -> Option<(Vec3, f64)>, dt: f64) {
        if corner.seats.is_empty() && self.by.is_empty() {
            self.fresh &= !corner.open;
            return;
        }
        self.by.retain(|id, s| corner.seats.get(&s.seat).is_some_and(|t| t.who == *id));
        for (n, taken) in &corner.seats {
            let Some(seat) = tables().places.seats.get(*n) else { continue };
            if !self.by.contains_key(&taken.who) {
                let at = if self.fresh { None } else { where_is(&taken.who) };
                let from = at.filter(|(at, _)| flat(*at, seat.at) < NEAR).unwrap_or((seat.at, seat.yaw));
                self.by.insert(taken.who.clone(), Sitter::new(*n, seat, from));
            }
            if let Some(s) = self.by.get_mut(&taken.who) {
                s.on = taken.on;
                s.step(seat, dt);
            }
        }
        self.fresh = false;
    }
}

// --- the picture of ourselves there

/// Over the floor.
const LENS: f64 = 1.95;
const FAR: f64 = 2.7;
/// Radians off straight behind us.
const ASIDE: [f64; 6] = [0.55, -0.55, 0.8, -0.8, 0.3, -0.3];
const FOV: f64 = 52.0;
const LOOK_AHEAD: f64 = 0.45;
const LOOK_UP: f64 = 1.12;

fn seat_shot(seat: &Seat, boxes: &[Aabb]) -> Shot {
    let mid =
        [seat.at[0] - seat.yaw.sin() * LOOK_AHEAD, seat.at[1] + LOOK_UP, seat.at[2] - seat.yaw.cos() * LOOK_AHEAD];
    let head = raised(seat.at, 1.5);
    let (mut best, mut most) = (Shot::default(), f64::NEG_INFINITY);
    for off in ASIDE {
        let yaw = seat.yaw + off;
        let d = [yaw.sin() * FAR, LENS - LOOK_UP, yaw.cos() * FAR];
        let far = len(d);
        let got = room(mid, d.map(|v| v / far), far, boxes) / far;
        let at = along(mid, d, got);
        let sees = f64::from(u8::from(clear_line(boxes, at, head)));
        let good = (got / 0.9).min(1.0) * 2.0 + sees - off.abs() * 0.2;
        if good > most + 1e-6 {
            most = good;
            let [x, y, z] = minus(mid, at);
            best = Shot { at, yaw: (-x).atan2(-z), pitch: y.atan2(x.hypot(z)), fov: FOV };
        }
    }
    best
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SeatView {
    pub swing: Swing,
    seat: Option<Vec3>,
    shot: Shot,
    /// We are on the seat at once, the picture isn't.
    was: Option<Shot>,
}

impl SeatView {
    /// `from`: the picture as it was in the frame before.
    pub fn start(&mut self, seat: &Seat, from: &Shot, boxes: &[Aabb]) {
        self.swing.on = true;
        (self.seat, self.shot, self.was) = (Some(seat.at), seat_shot(seat, boxes), Some(*from));
    }

    /// Once a frame. `from`: the picture as it would be if we stood there.
    pub fn place(&mut self, from: &Shot, boxes: &[Aabb], dt: f64, still: bool) -> Shot {
        let Some(seat) = self.seat else { return *from };
        if self.swing.out == 1.0 {
            self.was = None;
        }
        let from = self.was.unwrap_or(*from);
        let now = self.swing.swing(&from, &self.shot, raised(seat, 1.3), boxes, dt, still);
        if !self.swing.active() {
            *self = SeatView::default();
        }
        now
    }

    pub fn covers(&self, feet: Vec3) -> bool {
        self.swing.out > 0.6 && self.seat.is_some_and(|s| in_the_way(feet, &self.shot, s, s, false))
    }
}
