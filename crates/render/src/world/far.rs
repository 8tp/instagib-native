//! `src/game/character/far-edge.ts`: the lowest graphics draw a robot far away with some thirty points,
//! and plates in shade turn exactly the grey of the wall behind them. Without an outline around enemies
//! a robot in a match gets a thin rim out there: as much as it takes to be seen like anybody else, and no
//! more. Its own hue at full strength or darkened comes first; white or black only where the hue is the
//! wall's. How much is worked out here, from the wall behind it ([`super::tone`]) and what it wears.
//!
//! The other graphics show enough of a robot, but of the see-through and glowing dyes in front of
//! something pale: only those wear it there.

use ig_pack::Rgb;
use ig_sim::Vec3;

use crate::figure::Dress;
use crate::world::look::linear;
use crate::world::tone::{Lab, seen};

/// Metres: nothing nearer than this. From 10 on the shader draws all of it.
const FROM: f64 = 6.0;
/// Seconds: how often the wall behind a robot is looked up, and how long a rim stays after a change, so
/// that nobody flickers who runs past a row of pillars.
const LOOK: f64 = 0.15;
const HOLD: f64 = 0.5;

/// Numbers of dyes, as `body_skin.wgsl` tells them apart.
const MAGMA: u8 = 6;
const HOLOGRAM: u8 = 7;
const AURORA: u8 = 8;
const MAINFRAME: u8 = 9;
const SPECTRE: u8 = 10;
const INK: u8 = 11;
const NEBULA: u8 = 12;
/// A ring of light that wanders over black.
const HORIZON: u8 = 13;

/// Black or see-through plates that live by their glow.
fn glows(dye: u8) -> bool {
    (MAGMA..=HORIZON).contains(&dye) && dye != AURORA
}

/// What somebody wears, as far as it is seen from afar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worn {
    pub dye: u8,
    pub color: Rgb,
    pub a: Rgb,
    pub b: Rgb,
    pub c: Rgb,
    pub rim: Rgb,
}

impl Worn {
    pub fn of(dress: &Dress) -> Worn {
        let p = &dress.paint;
        Worn { dye: p.pattern[0].round() as u8, color: p.color, a: p.a, b: p.b, c: p.c, rim: p.rim }
    }

    /// What its plates look like, or what its rim is made of: up to three colours, and how many.
    fn colors(&self, ink: bool) -> ([[f64; 3]; 3], usize) {
        let [color, a, b, c, rim] = [self.color, self.a, self.b, self.c, self.rim].map(|c| c.map(f64::from));
        let mix = |a: [f64; 3], b: [f64; 3]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * 0.5);
        let one = |c| ([c; 3], 1);
        match self.dye {
            MAGMA if !ink => one(mix(a, b).map(|v| v * 0.36 + 0.05)),
            dye if glows(dye) => one(rim.map(|v| v.min(1.0))),
            // Stripes, then from the boots up.
            2 => ([a, b, b], 2),
            1 => ([a, mix(a, b), b], 3),
            AURORA => ([a, mix(a, b), mix(mix(a, b), c)], 3),
            // Every hue there is.
            5 => {
                let low = f64::from(linear([90.0 / 255.0; 3])[0]);
                ([[1.0, low, low], [low, 1.0, low], [low, low, 1.0]], 3)
            }
            0 => one(color),
            _ => one(a),
        }
    }
}

/// 0 none, 1 all of the own hue, 2 all white or black; and how well one sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rim {
    pub much: f64,
    pub dark: bool,
    pub on: f64,
}

/// How a robot far away stands out from a wall, in Lab: a share for its plates in shade, in light and
/// its dark parts, less what the rim covers, plus the rim. Fitted to 47,000 measured robots.
struct Shares {
    bare: [f64; 3],
    /// What a light and a dark rim cover and what they add.
    light: [f64; 2],
    dark: [f64; 2],
}

fn shares(dye: u8) -> Shares {
    let bare = match dye {
        MAINFRAME | INK => [0.38, 0.25, 0.08],
        HORIZON => [0.28, 0.3, 0.08],
        dye if glows(dye) => [0.28, 0.35, 0.08],
        _ => [0.16, 0.29, 0.15],
    };
    // Lava shines through its rim.
    let glow = glows(dye) && dye != MAGMA;
    let [light, dark] = if glow { [[0.45, 0.31], [0.55, 0.42]] } else { [[0.51, 0.35], [0.32, 0.25]] };
    Shares { bare, light, dark }
}

/// The formula can be 6 off, so to stay over 20 a rim in the dye's own hue aims at where most dyes are
/// without any, and white or black only as far as [`enough`].
const LIKE_MOST: f64 = 32.0;
/// How much more of a robot shows with the better graphics.
const FINE: f64 = 4.0;
const SUIT: [f64; 3] = [0.006; 3];
const WHITE: f64 = 0.85;
const BLACK: [f64; 3] = [0.012, 0.014, 0.022];

fn enough(dark: bool) -> f64 {
    if dark { 29.0 } else { 27.0 }
}

fn short(on: f64, stop: f64) -> f64 {
    (LIKE_MOST - on).max(0.0) + (stop - on).max(0.0)
}

fn apart(a: Lab, b: Lab) -> f64 {
    let d: [f64; 3] = std::array::from_fn(|i| a[i] - b[i]);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// The colour of a rim; `on` is how far it has gone to white or black. The shader does the same.
pub fn far_ink(own: [f64; 3], dark: bool, on: f64) -> [f64; 3] {
    let most = own.iter().copied().fold(0.001, f64::max);
    std::array::from_fn(|i| {
        let pure = own[i] / most;
        if dark { pure * 0.09 * (1.0 - on) + BLACK[i] * on } else { pure * (1.0 - WHITE * on) + WHITE * on }
    })
}

/// How somebody is seen: one whose colour says whose side they are on goes a quarter of the way to white
/// or black at most, three eighths in front of a wall of that very colour; metres away, where further out
/// the points blur into the wall; and whether the graphics are the better ones, where more of a robot
/// shows and only a dark rim shows at all.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub team: bool,
    pub away: f64,
    pub fine: bool,
}

/// The least rim that shows somebody in front of a wall. `was`: as it is now, for turning it over has to
/// be worth it.
pub fn rim_for(worn: &Worn, wall: Lab, how: Seen, was: Option<Rim>) -> Rim {
    let s = shares(worn.dye);
    let mean = |ink: bool, of: &dyn Fn([f64; 3]) -> f64| {
        let (colors, n) = worn.colors(ink);
        colors[..n].iter().map(|c| of(*c)).sum::<f64>() / n as f64
    };
    // Lava is as bright in the shade.
    let shade = if worn.dye == MAGMA { 1.0 } else { 0.15 };
    let bare = mean(false, &|c| {
        s.bare[0] * apart(seen(c.map(|v| v * shade), 1.0), wall) + s.bare[1] * apart(seen(c, 1.0), wall)
    }) + s.bare[2] * apart(seen(SUIT, 1.0), wall);
    let first = how.fine;
    let mut best = Rim { much: 0.0, dark: was.map_or(first, |w| w.dark), on: bare };
    let blur = ((how.away - 16.0).max(0.0) * 0.2).min(5.0) - if how.fine { FINE } else { 0.0 };
    let mut least = short(bare - blur, enough(false));
    if least <= 0.0 {
        return best;
    }
    for dark in [false, true] {
        if how.fine && !dark {
            continue;
        }
        // In front of a wall between light and dark a light rim shows better; and a dark one takes the
        // glow away from the dyes that glow at their edge.
        let loss = match worn.dye {
            _ if !dark || how.fine => 0.0,
            HOLOGRAM | SPECTRE | INK | NEBULA | HORIZON => 3.0,
            dye if !glows(dye) && wall[0] < 56.0 => 2.0,
            _ => 0.0,
        };
        let turned = was.is_some_and(|w| w.much > 0.0 && w.dark != dark);
        let [covers, adds] = if dark { s.dark } else { s.light };
        // What the own hue alone comes to.
        let mut hue = 0.0;
        for step in 1..=if how.team { 11 } else { 16 } {
            let much = f64::from(step) / 8.0;
            let x = much.min(1.0);
            let on = (much - 1.0).max(0.0);
            let rim = mean(true, &|c| apart(seen(far_ink(c, dark, on), 1.0), wall));
            let on = bare * (1.0 - covers * x) + adds * x * rim;
            if much <= 1.0 {
                hue = on;
            }
            let stop = enough(dark);
            let cost = x
                + 2.0 * (much - x)
                + short((on - blur).min((hue - blur).max(stop)), stop)
                + loss
                + if turned { 2.0 } else { 0.0 };
            if cost < least {
                least = cost;
                best = Rim { much, dark, on };
            }
            if how.team && step == 10 && on > 23.0 {
                break;
            }
        }
    }
    best
}

/// One for each robot in a match. The podium, the locker and our own hands have none.
#[derive(Clone, Debug, Default)]
pub struct FarEdge {
    /// For the shader: how strong it is, 1 for a dark one, and how far it has gone to white or black.
    pub now: [f32; 3],
    rim: Rim,
    looked: Option<f64>,
    last: f64,
    wait: Option<f64>,
}

impl FarEdge {
    /// Before the robot is drawn, at most once a picture. `fine`: the better graphics. `behind` says how
    /// light it is behind it ([`super::tone::WallTone::behind`]), and is asked every 150 ms at most.
    /// `seconds` may go back, in a replay.
    pub fn frame(
        &mut self,
        (worn, team): (&Worn, bool),
        fine: bool,
        eye: Vec3,
        feet: Vec3,
        seconds: f64,
        behind: impl FnOnce() -> Lab,
    ) -> [f32; 3] {
        if fine && (!glows(worn.dye) || worn.dye == NEBULA) {
            (self.now[0], self.looked) = (0.0, None);
            return self.now;
        }
        let mut fresh = false;
        let away = (0..3).map(|i| (feet[i] - eye[i]).powi(2)).sum::<f64>().sqrt();
        let since = self.looked.map_or(f64::INFINITY, |t| (seconds - t).abs());
        if since >= self.wait.unwrap_or(LOOK) && away > FROM - 2.0 {
            fresh = since > 1.0;
            self.looked = Some(seconds);
            let was = (!fresh).then_some(self.rim);
            let rim = rim_for(worn, behind(), Seen { team, away, fine }, was);
            let same = rim.dark == self.rim.dark && (rim.much - self.rim.much).abs() < 0.3;
            self.wait = Some(if same { LOOK } else { HOLD });
            self.rim = rim;
        }
        let k = if fresh { 1.0 } else { 1.0 - (-12.0 * (seconds - self.last).max(0.0)).exp() };
        self.last = seconds;
        let to = [self.rim.much.min(1.0), f64::from(u8::from(self.rim.dark)), (self.rim.much - 1.0).max(0.0)];
        for (now, to) in self.now.iter_mut().zip(to) {
            *now += ((to - f64::from(*now)) * k) as f32;
        }
        self.now
    }

    /// The outline around enemies is on, or nobody sees this robot: what was is forgotten.
    pub fn none(&mut self) -> [f32; 3] {
        (self.now[0], self.looked) = (0.0, None);
        self.now
    }
}
