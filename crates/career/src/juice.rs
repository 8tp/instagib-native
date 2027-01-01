//! How things on the page after a match move: `src/juice` of the web game. Everything is worked out
//! from the time alone, so it looks the same at every rate and can be left and come back to.

use std::f32::consts::{PI, TAU};

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::COIN;

// --- arriving

/// Where something is while it arrives: how far off, how large, how much of it can be seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub off: Vec2,
    pub size: Vec2,
    pub seen: f32,
}

pub const HERE: Pose = Pose { off: vec2(0.0, 0.0), size: vec2(1.0, 1.0), seen: 1.0 };
const AWAY: Pose = Pose { seen: 0.0, ..HERE };

impl Pose {
    pub fn on(self, el: El) -> El {
        if self == HERE {
            el
        } else {
            el.offset(self.off.x, self.off.y).scale_xy(self.size.x, self.size.y).opacity(self.seen)
        }
    }

    pub fn scaled(self, by: f32) -> Pose {
        Pose { size: self.size * by, ..self }
    }
}

/// How much of `long` seconds from `at` on has gone by at `t`.
pub fn part(t: f32, at: f32, long: f32) -> f32 {
    (t - at) / long
}

/// When something that drops in touches the ground, as a part of its time.
pub const LAND_HIT: f32 = 0.42;

/// Drops in large, stops dead, and gives a little: words with weight.
pub fn land_in(k: f32, from: f32) -> Pose {
    if k <= 0.0 {
        return AWAY;
    }
    if k >= 1.0 {
        return HERE;
    }
    if k < LAND_HIT {
        let u = (k / LAND_HIT).powi(3);
        let size = from + (1.0 - from) * u;
        return Pose { off: vec2(0.0, -14.0 * (1.0 - u)), size: vec2(size, size), seen: (k / LAND_HIT * 1.8).min(1.0) };
    }
    let u = (k - LAND_HIT) / (1.0 - LAND_HIT);
    let give = (-5.5 * u).exp() * (u * 11.0).cos();
    Pose { size: vec2(1.0 + 0.055 * give, 1.0 - 0.12 * give), ..HERE }
}

pub fn pop_in(k: f32) -> Pose {
    if k <= 0.0 {
        return AWAY;
    }
    if k >= 1.0 {
        return HERE;
    }
    // Goes a tenth too far and settles.
    let size = (1.0 + 2.7 * (k - 1.0).powi(3) + 1.7 * (k - 1.0).powi(2)).max(0.0);
    Pose { size: vec2(size, size), seen: (k * 4.0).min(1.0), ..HERE }
}

pub fn slide_in(k: f32, from: Vec2) -> Pose {
    if k <= 0.0 {
        return AWAY;
    }
    if k >= 1.0 {
        return HERE;
    }
    Pose { off: from * (1.0 - k).powi(5), seen: (k * 2.4).min(1.0), ..HERE }
}

/// What a shove of `v` a second leaves of itself after `t` seconds: `hz` is how fast it swings, `damp`
/// how soon it is over. Several at once add up.
pub fn ring(hz: f32, damp: f32, v: f32, t: f32) -> f32 {
    if !(0.0..4.0).contains(&t) {
        return 0.0;
    }
    let w = hz * TAU;
    let wd = w * (1.0 - damp * damp).sqrt();
    v / wd * (-damp * w * t).exp() * (wd * t).sin()
}

/// A counter that takes a coin: how much larger it is.
pub fn bump(power: f32, t: f32) -> f32 {
    ring(5.5, 0.42, 3.4 * power, t)
}

/// An icon with something new hops up.
pub fn hop(px: f32, t: f32) -> f32 {
    ring(3.6, 0.3, -34.0 * px, t)
}

/// Something dropped onto it: pixels, or degrees.
pub fn knock(v: f32, t: f32) -> f32 {
    ring(4.4, 0.42, v, t)
}

pub fn ease_out(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    1.0 - (1.0 - k) * (1.0 - k)
}

pub fn in_out(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

pub fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

// --- what happens once

/// What is to happen at its time, and only once.
pub struct Cues<T> {
    all: Vec<(f32, T)>,
    next: usize,
}

/// What comes later than this, in seconds, was not seen: somebody was on another page.
const LATE: f32 = 0.4;

impl<T: Copy> Cues<T> {
    pub fn new(mut all: Vec<(f32, T)>) -> Cues<T> {
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        Cues { all, next: 0 }
    }

    /// One more, which only now is known to come.
    pub fn add(&mut self, at: f32, what: T) {
        let i = self.all.partition_point(|(t, _)| *t <= at).max(self.next);
        self.all.insert(i, (at, what));
    }

    /// The next one whose time has come.
    pub fn due(&mut self, t: f32) -> Option<T> {
        while let Some((at, what)) = self.all.get(self.next).copied().filter(|(at, _)| *at <= t) {
            self.next += 1;
            if t - at < LATE {
                return Some(what);
            }
        }
        None
    }
}

// --- what flies

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    /// A streak along its way.
    Spark,
    /// A square that tumbles.
    Chip,
}

/// Particles out of one point: decoration, which nothing depends on.
#[derive(Clone, Copy)]
pub struct Burst {
    pub shape: Shape,
    pub n: u32,
    /// How far around the point they begin.
    pub spread: f32,
    pub speed: [f32; 2],
    /// Where to, in radians from the right, and how far to both sides of that.
    pub to: [f32; 2],
    pub life: [f32; 2],
    pub size: [f32; 2],
    pub falls: f32,
    pub drag: f32,
}

const AROUND: [f32; 2] = [0.0, PI];
pub const SPARKS: Burst = Burst {
    shape: Shape::Spark,
    n: 4,
    spread: 0.0,
    speed: [90.0, 240.0],
    to: AROUND,
    life: [0.16, 0.3],
    size: [1.6, 2.6],
    falls: 0.0,
    drag: 3.0,
};
pub const CHIPS: Burst = Burst {
    shape: Shape::Chip,
    n: 14,
    spread: 20.0,
    speed: [140.0, 420.0],
    to: AROUND,
    life: [0.3, 0.6],
    size: [4.0, 8.0],
    falls: 900.0,
    drag: 2.0,
};

struct Bit {
    of: Burst,
    begun: f64,
    from: Vec2,
    v: Vec2,
    life: f32,
    size: f32,
    turn: f32,
    spin: f32,
    color: Color,
}

struct Coins {
    begun: f64,
    from: Vec2,
    to: Vec2,
    n: u32,
}

/// Everything in the air, over the page.
#[derive(Default)]
pub struct Air {
    bits: Vec<Bit>,
    coins: Vec<Coins>,
    dice: u32,
}

/// Something like chance, 0 to 1.
fn roll(dice: &mut u32) -> f32 {
    *dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*dice >> 8) as f32 / (1 << 24) as f32
}

/// The same for the same coin.
fn chance(n: u32) -> f32 {
    ((n as f32 * 12.9898).sin() * 43_758.547).rem_euclid(1.0)
}

/// 3 to 12 coins: 10 are 3, 50 are 6, 180 are 8, 1000 are 11.
pub fn coin_count(amount: u64) -> u32 {
    (3.0 + 2.2 * (amount.max(1) as f64 / 10.0).ln() * 0.78).round().clamp(3.0, 12.0) as u32
}

/// From the first coin out to the last one in, in seconds.
const ALL_COINS: f32 = 0.88;

/// How long one flies, and how long after the one before it.
fn pace(n: u32, far: f32) -> [f32; 2] {
    let fly = (0.4 + far / 5200.0).min(0.56);
    [fly, 0.055_f32.min((ALL_COINS - fly) / (n.max(2) - 1) as f32)]
}

/// When each of `n` coins lands that fly so far.
pub fn landings(n: u32, far: f32) -> impl Iterator<Item = f32> {
    let [fly, gap] = pace(n, far);
    (0..n).map(move |i| fly + gap * i as f32)
}

impl Air {
    pub fn burst(&mut self, b: Burst, at: Vec2, colors: &[Color], cx: &Cx) {
        if cx.calm || colors.is_empty() {
            return;
        }
        // A weak machine has a third of them.
        let n = if cx.fine { b.n } else { b.n.div_ceil(3) };
        let dice = &mut self.dice;
        let mut between = |[a, b]: [f32; 2]| lerp(a, b, roll(dice));
        for _ in 0..n {
            let around = [-b.spread, b.spread];
            let way = b.to[0] + between([-b.to[1], b.to[1]]);
            let fast = between(b.speed);
            self.bits.push(Bit {
                of: b,
                begun: cx.now,
                from: at + vec2(between(around), between(around)),
                v: vec2(way.cos(), way.sin()) * fast,
                life: between(b.life),
                size: between(b.size),
                turn: between([0.0, TAU]),
                spin: between([-9.0, 9.0]),
                color: colors[(between([0.0, colors.len() as f32]) as usize).min(colors.len() - 1)],
            });
        }
    }

    /// Coins leave in a fan, go over, and fall in one by one.
    pub fn coins(&mut self, n: u32, from: Vec2, to: Vec2, cx: &Cx) {
        if !cx.calm {
            self.coins.push(Coins { begun: cx.now, from, to, n });
        }
    }

    pub fn clear(&mut self) {
        self.bits.clear();
        self.coins.clear();
    }

    /// Over everything that was built before it.
    pub fn show(&mut self, ui: &mut Ui, now: f64) {
        self.bits.retain(|b| now - b.begun < f64::from(b.life));
        self.coins.retain(|c| now - c.begun < f64::from(ALL_COINS));
        if self.bits.is_empty() && self.coins.is_empty() {
            return;
        }
        ui.keep_animating();
        ui.canvas(block().cover(), |p, _| {
            for b in &self.bits {
                b.draw(p, (now - b.begun) as f32);
            }
            for c in &self.coins {
                c.draw(p, (now - c.begun) as f32);
            }
        });
    }
}

impl Bit {
    fn draw(&self, p: &mut Painter, t: f32) {
        let (d, g, k) = (self.of.drag.max(0.01), self.of.falls, t / self.life);
        let slow = (-d * t).exp();
        let gone = (1.0 - slow) / d;
        let v = vec2(self.v.x * slow, (self.v.y - g / d) * slow + g / d);
        let at = self.from + vec2(self.v.x * gone, g / d * t + (self.v.y - g / d) * gone);
        if self.of.shape == Shape::Spark {
            let fast = v.length().max(1.0);
            let long = (fast * 0.045).min(34.0) * (1.0 - k);
            p.line(at, at - v * (long / fast), self.size, self.color.fade(1.0 - k * k));
            return;
        }
        let turn = self.turn + self.spin * t;
        // Seen from its edge twice in a turn.
        let flat = (turn * 1.7 + self.spin).cos();
        let (x, y) = (
            vec2(turn.cos(), turn.sin()) * (self.size / 2.0),
            vec2(-turn.sin(), turn.cos()) * (self.size / 2.0 * flat),
        );
        let seen = if k > 0.75 { 1.0 - (k - 0.75) * 4.0 } else { 1.0 };
        p.line(at - x, at + x, (y.length() * 2.0).max(0.5), self.color.fade(seen));
    }
}

impl Coins {
    fn draw(&self, p: &mut Painter, t: f32) {
        let [fly, gap] = pace(self.n, (self.to - self.from).length());
        for i in 0..self.n {
            let k = (t - i as f32 * gap) / fly;
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let size = 29.0 * (0.35 + k * 5.0).min(1.0) * if k > 0.86 { 1.0 - (k - 0.86) * 2.0 } else { 1.0 };
            // It turns on the way.
            let wide = (size * (k * 9.0 + chance(i) * TAU).cos().abs()).max(size * 0.24);
            let at = way(self.from, self.to, i, k);
            p.icon(COIN, rect(at.x - wide / 2.0, at.y - size / 2.0, wide, size), Color::WHITE);
        }
    }
}

fn way(a: Vec2, b: Vec2, i: u32, t: f32) -> Vec2 {
    let k = t * (0.62 + 0.38 * t * t);
    let side = if i % 2 == 1 { 1.0 } else { -1.0 } * (0.35 + 0.65 * chance(i));
    let up = 60.0 + chance(i + 40) * 80.0 + ((b - a).length() * 0.12).min(120.0);
    let c = vec2(a.x + side * (50.0 + chance(i + 80) * 70.0), (a.y - up).max(a.y.min(30.0)));
    let d = vec2(b.x + (a.x - b.x) * 0.16 + side * 24.0, b.y + if b.y < a.y { 70.0 } else { -110.0 });
    let u = 1.0 - k;
    a * (u * u * u) + c * (3.0 * u * u * k) + d * (3.0 * u * k * k) + b * (k * k * k)
}

/// One thing that leaves its place and lands in another: how far on its way, and how large.
pub fn fly(from: Vec2, to: Vec2, arc: f32, size: f32, k: f32) -> (Vec2, f32) {
    let u = k * (0.55 + 0.45 * k);
    let x = lerp(from.x, to.x, in_out(u * 0.5 + k * 0.5));
    let y = lerp(from.y, to.y, u) - arc * 4.0 * k * (1.0 - k);
    (vec2(x, y), lerp(1.0, size, k * k) * (1.0 + 0.16 * ((k * 2.4).min(1.0) * PI).sin()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_of_it_ends_where_it_belongs() {
        for pose in [land_in(1.0, 2.1), pop_in(1.0), slide_in(1.0, vec2(0.0, -14.0))] {
            assert_eq!(pose, HERE);
        }
        assert!(ring(5.5, 0.42, 3.4, 0.05) > 0.03 && ring(5.5, 0.42, 3.4, 1.5).abs() < 1e-3);
        let (a, b) = (vec2(500.0, 500.0), vec2(1300.0, 50.0));
        assert_eq!((way(a, b, 3, 0.0), way(a, b, 3, 1.0)), (a, b));
        assert_eq!(fly(a, b, 200.0, 0.3, 1.0), (b, 0.3 * (1.0 + 0.16 * PI.sin())));
        assert_eq!([10, 50, 180, 1_000_000].map(coin_count), [3, 6, 8, 12]);
        assert!(landings(12, 900.0).last().unwrap() <= ALL_COINS + 1e-4);
    }

    #[test]
    fn a_cue_comes_once_and_never_late() {
        let mut cues = Cues::new(vec![(1.0, 'b'), (0.5, 'a'), (9.0, 'c')]);
        assert_eq!((cues.due(0.4), cues.due(0.6), cues.due(0.6)), (None, Some('a'), None));
        // Somebody came back after the second one.
        assert_eq!((cues.due(5.0), cues.due(9.1)), (None, Some('c')));
    }
}
