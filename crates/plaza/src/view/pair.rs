//! We and the one we trade with, as drawn: both stand and face each other, and when it is done they step
//! together, shake hands and step back. Whoever stands inside the other (nothing keeps people apart
//! here) is drawn a step away. In a case battle they step apart: the cases fall between them. Only a
//! picture: for everybody else, and for the server, both stay where they are.

use ig_sim::{Aabb, Vec3};

use super::trade::{
    BATTLE, BATTLE_LOST, BATTLE_WON, Free, OVER_THE_WINDOW, TRADED, TradeView, best_side, on_picture, pair_shot,
    whole_view,
};
use super::{PI, Shot, clear_line, flat, minus, mix, mixed, raised, round, smooth, towards};
use crate::battle::stand::{self, Ground};
use crate::pose::Pose;
use crate::tables::tables;

/// Metres a second.
const PACE: f64 = 1.9;
/// After this long they are there, however far it was.
const FAST: f64 = 1.6;
/// Higher than this one of them stands on something.
const LEVEL: f64 = 0.12;
const TURN: f64 = 9.0;
/// As close as two stand while they trade.
const APART: f64 = 1.25;
const APART_SEC: f64 = 0.35;
/// So long the end of a trade is on the screen.
pub const STAYS: f64 = 5.0;
/// Half a body.
const HALF: f64 = 0.3;

fn over(b: &Aabb, x: f64, z: f64) -> bool {
    x > b.min[0] && x < b.max[0] && z > b.min[2] && z < b.max[2]
}

/// Can they walk up to each other: nothing between them, and floor all the way?
fn together(a: Vec3, b: Vec3, boxes: &[Aabb]) -> bool {
    let floor = |t: f64| {
        let (x, z) = (mix(a[0], b[0], t), mix(a[2], b[2], t));
        boxes.iter().any(|o| over(o, x, z) && (o.max[1] - a[1]).abs() <= LEVEL)
    };
    (a[1] - b[1]).abs() <= LEVEL
        && [0.5, 1.4].iter().all(|h| clear_line(boxes, raised(a, *h), raised(b, *h)))
        && [0.25, 0.5, 0.75].into_iter().all(floor)
}

/// Where two stand who are too close: apart along the line between them, or as we look when there is
/// none; one of them stays if a wall is behind them, and only then they turn.
pub fn stances(me: Vec3, them: Vec3, yaw: f64, boxes: &[Aabb]) -> [Vec3; 2] {
    let far = flat(me, them);
    if far >= APART {
        return [me, them];
    }
    let mid = mixed(me, them, 0.5);
    let fits = |p: Vec3| {
        let inside = |b: &Aabb| {
            [0, 2].iter().all(|i| p[*i] > b.min[*i] - HALF && p[*i] < b.max[*i] + HALF)
                && p[1] + 1.75 > b.min[1]
                && p[1] + 0.3 < b.max[1]
        };
        !boxes.iter().any(inside)
            && boxes.iter().any(|b| over(b, p[0], p[2]) && (b.max[1] - p[1]).abs() <= LEVEL)
            && clear_line(boxes, [mid[0], p[1] + 1.0, mid[2]], raised(p, 1.0))
    };
    let first = if far > 0.2 { towards(me, them) } else { yaw };
    for turn in [0.0f64, 30.0, -30.0, 60.0, -60.0, 90.0, -90.0, 120.0, -120.0, 150.0, -150.0] {
        let yaw = first + turn.to_radians();
        let (x, z) = (-yaw.sin() * APART, -yaw.cos() * APART);
        for k in [0.5, 0.25, 0.75, 0.0, 1.0] {
            let a = [mid[0] - x * k, me[1], mid[2] - z * k];
            let b = [mid[0] + x * (1.0 - k), them[1], mid[2] + z * (1.0 - k)];
            if fits(a) && fits(b) {
                return [a, b];
            }
        }
    }
    [me, them]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    Trade,
    Done,
    Battle,
    #[default]
    Over,
}

#[derive(Clone, Debug, Default)]
pub struct Pair {
    pub view: TradeView,
    /// The other one; empty: nobody.
    pub id: String,
    /// The feet, as drawn, of us and of them.
    pub at: [Vec3; 2],
    pub yaw: [f64; 2],
    pub pose: Option<[Pose; 2]>,
    state: State,
    /// Where the other one is, or was last.
    real: Vec3,
    /// The step apart, for each, and how far they have gone it.
    off: Option<[Vec3; 2]>,
    apart: f64,
    /// 0: there, 1: close enough to shake hands, or as far apart as for the cases.
    near: f64,
    can: bool,
    /// What it came to.
    after: State,
    t: f64,
    /// Where they stand in a battle, and that the picture is taken from another side then.
    goal: Option<[Vec3; 2]>,
    looks: bool,
    /// Who has won is said: with something for us, or not.
    ended: Option<bool>,
}

/// The room and the picture's shape.
#[derive(Clone, Copy, Debug)]
pub struct Room<'a> {
    pub boxes: &'a [Aabb],
    pub aspect: f64,
}

impl Pair {
    pub fn active(&self) -> bool {
        !self.id.is_empty()
    }

    /// Nobody moves, and the mouse belongs to the window.
    pub fn busy(&self) -> bool {
        self.active() && self.state != State::Over
    }

    pub fn begin(&mut self, id: &str, yaw: [f64; 2]) {
        *self = Pair {
            id: id.into(),
            view: self.view,
            yaw,
            at: self.at,
            pose: Some([Pose::Trade; 2]),
            state: State::Trade,
            after: State::Trade,
            ..Pair::default()
        };
        self.view.start();
    }

    /// Traded: hands first, then back.
    pub fn shake(&mut self, boxes: &[Aabb]) {
        if self.active() && self.state == State::Trade {
            (self.state, self.after, self.t) = (State::Done, State::Done, 0.0);
            self.can = together(self.at[0], self.at[1], boxes);
        }
    }

    /// Both have agreed: to where the cases can fall between them (None: they stay). `first`: we are the
    /// `a` of it.
    pub fn fight(&mut self, ground: Option<Ground>, first: bool) {
        if self.active() && self.state == State::Trade {
            (self.state, self.after, self.looks) = (State::Battle, State::Battle, true);
            self.goal = ground.map(|g| if first { [g.a, g.b] } else { [g.b, g.a] });
        }
    }

    /// … and who has won is glad.
    pub fn call(&mut self, poses: [Pose; 2], ended: Option<bool>) {
        if self.state == State::Battle {
            (self.pose, self.ended) = (Some(poses), ended);
        }
    }

    pub fn over(&mut self) {
        if !self.busy() {
            return;
        }
        if self.after == State::Battle {
            self.pose = Some([Pose::Trade; 2]);
        }
        self.state = State::Over;
        self.view.swing.on = false;
    }

    pub fn fighting(&self) -> bool {
        self.active() && self.state == State::Battle
    }

    /// The part of the screen nothing lies over.
    fn free(&self) -> &'static Free {
        match (self.after, self.ended) {
            (State::Battle, None) => &BATTLE,
            (State::Battle, Some(true)) => &BATTLE_WON,
            (State::Battle, Some(false)) => &BATTLE_LOST,
            (State::Done, _) => &TRADED,
            _ => &OVER_THE_WINDOW,
        }
    }

    /// Where the cases fall: ours, theirs.
    pub fn cases(&self) -> [Vec3; 2] {
        stand::cases(self.at[0], self.at[1])
    }

    /// It is done, and shown long enough: whoever moves goes on.
    pub fn may_go(&self) -> bool {
        self.state == State::Done && self.t > 1.0
    }

    /// Where the two will stand to shake hands …
    fn hands(&self, boxes: &[Aabb]) -> [Vec3; 2] {
        let [me, them] = self.at;
        let far = flat(me, them);
        if far < 0.01 || !together(me, them, boxes) {
            return self.at;
        }
        let k = (far - tables().poses.shake_apart).max(0.0) / 2.0 / far;
        let to = |a: Vec3, b: Vec3| [mix(a[0], b[0], k), a[1], mix(a[2], b[2], k)];
        [to(me, them), to(them, me)]
    }

    /// … and where their hands are on the screen then, 0 to 1, for what flies over between them.
    pub fn spots(&self, room: Room) -> Option<[[f64; 2]; 2]> {
        let side = self.view.side?;
        let [a, b] = self.hands(room.boxes);
        let shot = pair_shot(a, b, side, room.boxes, room.aspect, &TRADED);
        let on = |p: Vec3| on_picture(raised(p, 1.15), &shot, room.aspect);
        Some([on(a)?, on(b)?])
    }

    /// Once a frame, with where both really are. `them`: None when the other one has gone.
    pub fn step(&mut self, at: Vec3, them: Option<Vec3>, dt: f64, boxes: &[Aabb]) {
        if !self.active() {
            return;
        }
        self.real = them.unwrap_or(self.real);
        let real = [at, self.real];
        let off = *self.off.get_or_insert_with(|| {
            let stood = stances(at, real[1], self.yaw[0], boxes);
            [minus(stood[0], at), minus(stood[1], real[1])]
        });
        let more = if self.state == State::Over { -dt } else { dt };
        self.apart = (self.apart + more / APART_SEC).clamp(0.0, 1.0);
        let w = smooth(self.apart);
        let [me, you] = [0, 1].map(|i| super::along(real[i], off[i], w));
        let far = flat(me, you);
        let walk = match (self.after, self.goal) {
            (State::Battle, Some([a, b])) => flat(a, me).max(flat(b, you)),
            (State::Battle, None) => 0.0,
            _ => (far - tables().poses.shake_apart).max(0.0) / 2.0,
        };
        let pace = |most: f64| if walk < 0.01 { 1.0 } else { dt / most.min(walk / PACE) };
        match self.state {
            State::Done => {
                self.t += dt;
                if self.can && self.near < 1.0 {
                    self.near = (self.near + pace(FAST)).min(1.0);
                } else if self.can {
                    self.pose = Some([Pose::Handshake; 2]);
                }
                if self.t > STAYS {
                    self.over();
                }
            }
            State::Battle if self.goal.is_some() => self.near = (self.near + pace(FAST)).min(1.0),
            State::Over => self.near = (self.near - pace(0.8)).max(0.0),
            _ => {}
        }
        let s = smooth(self.near);
        self.at = match (self.after, self.goal) {
            (State::Battle, Some([a, b])) => [mixed(me, a, s), mixed(you, b, s)],
            (State::Battle, None) => [me, you],
            _ => {
                let k = if far < 0.01 { 0.0 } else { walk / far * s };
                let to = |a: Vec3, b: Vec3| [mix(a[0], b[0], k), a[1], mix(a[2], b[2], k)];
                [to(me, you), to(you, me)]
            }
        };
        if far > 0.05 || self.goal.is_some() {
            let e = 1.0 - (-TURN * dt).exp();
            let look = towards(self.at[0], self.at[1]);
            self.yaw[0] += round(look - self.yaw[0]) * e;
            self.yaw[1] += round(look + PI - self.yaw[1]) * e;
        }
        if self.state == State::Over && !self.view.swing.active() && self.near == 0.0 {
            *self = Pair::default();
        }
    }

    /// The picture of it, after `step`. `from`: as it would be without a trade.
    pub fn place(&mut self, from: &Shot, room: Room, dt: f64, still: bool) -> Shot {
        let free = self.free();
        let Room { boxes, aspect } = room;
        if let (true, None, Some(off)) = (self.view.swing.on, self.view.side, self.off) {
            // (Looked for with where they are going to stand.)
            let rest = 1.0 - smooth(self.apart);
            let [a, b] = [0, 1].map(|i| super::along(self.at[i], off[i], rest));
            self.view.side = Some(best_side(a, b, boxes, aspect, free));
        }
        if self.looks && self.view.side.is_some() {
            // (The battle's picture is lower and wider: chosen again, for where they go.)
            self.looks = false;
            let [a, b] = self.goal.unwrap_or(self.at);
            self.view.turn_to(whole_view(a, b, boxes, aspect, &BATTLE, false).0);
        }
        self.view.place(from, self.at[0], self.at[1], boxes, aspect, dt, free, still)
    }
}
