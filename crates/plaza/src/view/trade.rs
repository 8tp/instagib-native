//! The picture while two people trade or battle: from the side, we left and the other one right, both of
//! them in the part of the screen the window leaves free. Never through a wall: with no free view from
//! this side it looks from the other one, and only then a little more from the front or the back.

use ig_sim::{Aabb, Vec3};

use super::shoulder::room;
use super::swing::Swing;
use super::{DEG, PI, Shot, along, clear_line, eased, flat, len, mix, near, raised, tan};

/// The free part of the picture, 0 to 1 from the top left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Free {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    /// Metres that have to fit in, and metres over the floor it is taken from.
    pub tall: f64,
    pub low: f64,
    /// From that much closer than it would be, with a wider lens.
    pub near: f64,
}

/// From the feet to the top of the name.
const TALL: f64 = 2.6;
const LENS: f64 = 1.5;
const ALL: Free = Free { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0, tall: TALL, low: LENS, near: 1.0 };
pub const OVER_THE_WINDOW: Free = Free { bottom: 0.61, ..ALL };
/// Between the word and what is ours now.
pub const TRADED: Free = Free { top: 0.15, bottom: 0.76, ..ALL };
/// A case battle, from low down and close: what they won floats over them. At its end there is a box
/// under it: the lens stays where it is and only opens, so nothing new comes before it.
pub const BATTLE: Free = Free { top: 0.03, bottom: 0.96, tall: 3.4, low: 0.9, ..ALL };
pub const BATTLE_WON: Free = Free { top: 0.02, bottom: 0.73, near: 0.76, ..BATTLE };
/// No box, and the word over them.
pub const BATTLE_LOST: Free = Free { top: 0.13, bottom: 0.97, near: 0.9, ..BATTLE };

const FOV: f64 = 44.0;
const WIDEST: f64 = 78.0;
/// What it is taken from: a line from here to the lens is free.
const CHEST: f64 = 1.3;
/// To the left of one and to the right of the other.
const BESIDE: f64 = 0.7;
/// Of the free part, at most.
const AIR: f64 = 0.92;
/// Radians off the side view, step by step.
const TURNS: [&[f64]; 4] = [&[0.0], &[0.35, -0.35], &[0.7, -0.7], &[1.05, -1.05]];
/// This much of the way back and of the picture: good enough to go no further.
const ROOM: f64 = 0.7;
const OPEN_ENOUGH: f64 = 0.85;
/// Metres between the two, as the picture sees it: neither hides the other.
const SEPARATE: f64 = 0.8;
/// Radians: over a wall that is close.
const RISES: [f64; 2] = [0.0, 0.6];
/// From one free part to the other.
const TILT: f64 = 5.0;
/// What a picture that nothing close covers is worth, and what it costs when one stands half behind
/// the other.
const OPEN: f64 = 5.0;
const OBLIQUE: f64 = 3.0;

/// From where: `turn` off the side view; with half a turn we are on the right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    pub turn: f64,
    pub rise: f64,
}

struct Two {
    mid: Vec3,
    low: f64,
    wide: f64,
    tall: f64,
    yaw: f64,
    lens: f64,
}

impl Two {
    fn new(me: Vec3, them: Vec3, free: &Free) -> Two {
        let (x, z) = (them[0] - me[0], them[2] - me[2]);
        let (low, step) = (me[1].min(them[1]), (me[1] - them[1]).abs());
        Two {
            mid: [(me[0] + them[0]) / 2.0, low + CHEST + step / 2.0, (me[2] + them[2]) / 2.0],
            low,
            wide: x.hypot(z),
            tall: free.tall + step,
            yaw: (-z).atan2(x),
            lens: free.low,
        }
    }

    /// How far away both of them fit into the free part.
    fn wanted(&self, side: Side, aspect: f64, free: &Free) -> f64 {
        let wide = self.wide * side.turn.cos().abs() + BESIDE * 2.0;
        let t = tan(FOV) * AIR;
        let tall = self.tall / 2.0 / (t * (free.bottom - free.top));
        tall.max(wide / 2.0 / (t * aspect * (free.right - free.left))) + self.wide / 2.0 * side.turn.sin().abs()
    }

    fn to_lens(&self, side: Side, far: f64) -> Vec3 {
        let yaw = self.yaw + side.turn;
        let up = side.rise.sin() + (self.low + self.lens - self.mid[1]) / far;
        let d = [yaw.sin() * side.rise.cos(), up, yaw.cos() * side.rise.cos()];
        let long = len(d);
        d.map(|v| v / long)
    }

    /// How much of the picture beside and between them nothing close covers, 0 to 1.
    fn open_view(&self, lens: Vec3, aspect: f64, fov: f64, close: &[Aabb]) -> f64 {
        const ACROSS: [f64; 7] = [-0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9];
        /// Of the way: a wall right beside them is no trouble.
        const CLOSE: f64 = 0.75;
        let (x, z) = (self.mid[0] - lens[0], self.mid[2] - lens[2]);
        let half = tan(fov) * aspect;
        let sees = |a: f64, h: f64| {
            let to = [self.mid[0] - z * half * a, self.low + h, self.mid[2] + x * half * a];
            clear_line(close, lens, super::mixed(lens, to, CLOSE))
        };
        let n = ACROSS.iter().flat_map(|a| [(*a, 0.7), (*a, 1.7)]).filter(|(a, h)| sees(*a, *h)).count();
        n as f64 / (ACROSS.len() * 2) as f64
    }
}

fn fov_at(far: f64, got: f64) -> f64 {
    ((tan(FOV) * far / got).min(4.0).atan() / DEG * 2.0).min(WIDEST)
}

/// Where it is taken from: both in sight, and nothing close before the lens. Straight from the side if
/// one of the two is free, else a step further round; with none of them free the best of all.
pub fn best_side(me: Vec3, them: Vec3, boxes: &[Aabb], aspect: f64, free: &Free) -> Side {
    let p = Two::new(me, them, free);
    let close = near(boxes, p.mid, 14.0);
    let (mut best, mut most) = (Side::default(), f64::NEG_INFINITY);
    for ring in TURNS {
        let (mut clear, mut least) = (None, f64::NEG_INFINITY);
        for half in [0.0, PI] {
            for off in ring.iter().copied() {
                for rise in RISES {
                    if off != 0.0 && p.wide * off.cos() < SEPARATE {
                        continue;
                    }
                    let side = Side { turn: half + off, rise };
                    let far = p.wanted(side, aspect, free);
                    let d = p.to_lens(side, far);
                    let got = room(p.mid, d, far, &close);
                    let lens = along(p.mid, d, got);
                    let all = [me, them].into_iter().flat_map(|who| [0.6, 1.2, 1.7].map(|h| raised(who, h)));
                    let seen = all.filter(|to| clear_line(&close, lens, *to)).count();
                    let fov = fov_at(far, got);
                    let open = p.open_view(lens, aspect, fov, &close);
                    let half_wide = p.wide / 2.0;
                    let edge = (got - half_wide * off.sin().abs()) * tan(fov) * aspect * (free.right - free.left);
                    let both = half_wide * off.cos() + 0.2 < edge;
                    let fit = ((got / far - 0.35) / 0.6).clamp(0.0, 1.0);
                    let good = 3.0 * super::smooth(fit)
                        + seen as f64 / 2.0
                        + OPEN * open
                        + if half == 0.0 { 0.6 } else { 0.0 }
                        - OBLIQUE * off * off
                        - rise * 0.8
                        - if both { 0.0 } else { 4.0 };
                    if good > most + 1e-6 {
                        (most, best) = (good, side);
                    }
                    if both && seen == 6 && got / far >= ROOM && open >= OPEN_ENOUGH && good > least + 1e-6 {
                        (least, clear) = (good, Some(side));
                    }
                }
            }
        }
        if let Some(clear) = clear {
            return clear;
        }
    }
    best
}

/// Half of somebody with their elbows, and the floor before their feet.
const WIDTH: f64 = 0.36;
const BEFORE: f64 = 0.9;

/// How much of a battle nothing of the map covers, 0 to 1, from the side it is best from. 1: all of the
/// two and of both cases, the floor before them, and not taken from much closer than it should be.
/// `quick`: only straight from both sides.
pub fn whole_view(me: Vec3, them: Vec3, boxes: &[Aabb], aspect: f64, free: &Free, quick: bool) -> (Side, f64) {
    let p = Two::new(me, them, free);
    let close = near(boxes, p.mid, p.wanted(Side::default(), aspect, free) + 2.0);
    let mut best = (Side::default(), -1.0);
    let mut most = -1.0;
    for ring in &TURNS[..if quick { 1 } else { 3 }] {
        for half in [0.0, PI] {
            for off in ring.iter().copied() {
                for rise in if quick { &RISES[..1] } else { &RISES[..] }.iter().copied() {
                    let side = Side { turn: half + off, rise };
                    let far = p.wanted(side, aspect, free);
                    let d = p.to_lens(side, far);
                    let got = room(p.mid, d, far, &close);
                    let lens = along(p.mid, d, got);
                    let seen = share_seen(&p, me, them, lens, &close);
                    let whole = seen * (got / far / ROOM).min(1.0);
                    let good = whole + if half == 0.0 { 0.02 } else { 0.0 } - off * off * 0.1 - rise * 0.1
                        + 0.15 * p.open_view(lens, aspect, fov_at(far, got), &close);
                    if good > most + 1e-6 {
                        (most, best) = (good, (side, whole));
                    }
                }
            }
        }
        if best.1 > 0.999 {
            break;
        }
    }
    best
}

fn share_seen(p: &Two, me: Vec3, them: Vec3, lens: Vec3, close: &[Aabb]) -> f64 {
    let (x, z) = (p.mid[0] - lens[0], p.mid[2] - lens[2]);
    let long = x.hypot(z).max(0.01);
    // Ahead; to the right it is (-az, ax).
    let (ax, az) = (x / long, z / long);
    let (mut seen, mut all) = (0, 0);
    let mut look = |at: Vec3, right: f64, h: f64, ahead: f64| {
        all += 1;
        let to = [at[0] - az * right + ax * ahead, at[1] + h, at[2] + ax * right + az * ahead];
        seen += usize::from(clear_line(close, lens, to));
    };
    for who in [me, them] {
        for h in [0.1, 0.9, 1.7] {
            [-WIDTH, 0.0, WIDTH].iter().for_each(|right| look(who, *right, h, 0.0));
        }
        look(who, 0.0, 2.9, 0.0);
        look(who, 0.0, 0.05, -BEFORE);
    }
    for t in [0.3, 0.5, 0.7] {
        let at = [mix(me[0], them[0], t), p.low, mix(me[2], them[2], t)];
        [0.1, 0.8, 1.7].iter().for_each(|h| look(at, 0.0, *h, 0.0));
        look(at, 0.0, 0.05, -BEFORE);
    }
    f64::from(seen as u32) / f64::from(all)
}

pub fn pair_shot(me: Vec3, them: Vec3, side: Side, boxes: &[Aabb], aspect: f64, free: &Free) -> Shot {
    let p = Two::new(me, them, free);
    let far = p.wanted(side, aspect, free);
    let back = far * free.near;
    let d = p.to_lens(side, back);
    let got = room(p.mid, d, back, &near(boxes, p.mid, 14.0)).max(0.01);
    let at = along(p.mid, d, got);
    // From closer it sees wider; what still doesn't fit is the legs.
    let fov = fov_at(far, got);
    let t = tan(fov);
    let level = flat(at, p.mid).max(0.01);
    let up = |y: f64, ndc: f64| (y - at[1]).atan2(level) - (ndc * t).atan();
    let middle = up(p.low + p.tall / 2.0, 1.0 - free.top - free.bottom);
    let head = up(p.low + p.tall, 1.0 - 2.0 * free.top - 0.04);
    let yaw = p.yaw + side.turn + ((free.left + free.right - 1.0) * t * aspect).atan();
    Shot { at, yaw, pitch: middle.max(head).clamp(-1.3, 1.3), fov }
}

/// Where a point of the room is on the picture, 0 to 1 from the top left. None: behind it.
pub fn on_picture(p: Vec3, shot: &Shot, aspect: f64) -> Option<[f64; 2]> {
    let [dx, dy, dz] = super::minus(p, shot.at);
    let (sin, cos) = shot.yaw.sin_cos();
    let x = dx * cos - dz * sin;
    let ahead = -dx * sin - dz * cos;
    let y = dy * shot.pitch.cos() - ahead * shot.pitch.sin();
    let z = ahead * shot.pitch.cos() + dy * shot.pitch.sin();
    let t = tan(shot.fov);
    (z >= 0.05).then_some([0.5 + x / (z * t * aspect) / 2.0, 0.5 - y / (z * t) / 2.0])
}

/// Is somebody at `feet` between the lens and the two? They are left out of the picture.
pub fn in_the_way(feet: Vec3, shot: &Shot, me: Vec3, them: Vec3, was: bool) -> bool {
    let (x, z) = (-shot.yaw.sin(), -shot.yaw.cos());
    let deep = |p: Vec3| (p[0] - shot.at[0]) * x + (p[2] - shot.at[2]) * z;
    let d = deep(feet);
    d > -0.6 && d < deep(me).min(deep(them)) - if was { 0.35 } else { 0.5 }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TradeView {
    pub swing: Swing,
    pub side: Option<Side>,
    /// Where it is going, or stands.
    pub shot: Option<Shot>,
    /// As it is now.
    free: Option<Free>,
    /// The picture before another side was chosen, and the way from there.
    was: Option<Shot>,
    over: Swing,
}

impl TradeView {
    /// We stand on the right in the picture: there was no room on the other side.
    pub fn turned(&self) -> bool {
        self.side.is_some_and(|s| s.turn.cos() < 0.0)
    }

    pub fn start(&mut self) {
        self.swing.on = true;
        (self.side, self.free, self.was) = (None, None, None);
    }

    /// From another side from now on.
    pub fn turn_to(&mut self, side: Side) {
        if let (Some(old), Some(shot)) = (self.side, self.shot)
            && old != side
        {
            self.was = Some(shot);
            self.over = Swing::begun();
        }
        self.side = Some(side);
    }

    /// Once a frame. `from`: the picture as it would be without a trade. The feet are as drawn.
    #[expect(clippy::too_many_arguments, reason = "two people, a room and a picture")]
    pub fn place(
        &mut self,
        from: &Shot,
        me: Vec3,
        them: Vec3,
        boxes: &[Aabb],
        aspect: f64,
        dt: f64,
        free: &Free,
        still: bool,
    ) -> Shot {
        if self.swing.on && self.side.is_none() {
            self.side = Some(best_side(me, them, boxes, aspect, free));
        }
        let Some(side) = self.side else { return *from };
        let f = self.free.unwrap_or(*free);
        let go = |a: f64, b: f64| if still { b } else { eased(a, b, TILT, dt) };
        let free = Free {
            left: go(f.left, free.left),
            top: go(f.top, free.top),
            right: go(f.right, free.right),
            bottom: go(f.bottom, free.bottom),
            tall: go(f.tall, free.tall),
            low: go(f.low, free.low),
            near: go(f.near, free.near),
        };
        self.free = Some(free);
        let mut shot = pair_shot(me, them, side, boxes, aspect, &free);
        let mid = Two::new(me, them, &ALL).mid;
        if let Some(was) = self.was {
            shot = self.over.swing(&was, &shot, mid, boxes, dt, still);
            if self.over.out == 1.0 {
                self.was = None;
            }
        }
        self.shot = Some(shot);
        let now = self.swing.swing(from, &shot, mid, boxes, dt, still);
        if !self.swing.active() {
            *self = TradeView::default();
        }
        now
    }
}
