//! `src/game/training/tape.ts`: what the hands did in one run, tick by tick. The server plays it again
//! with the web's own code and works the result out itself, so nobody has to be believed.
//!
//! Everything a run depends on is a whole number on the tape, and we play with exactly those numbers: a
//! view in steps of 2^-18 rad (0.0002°), the place a shot leaves from in 1/4096 m.

use std::collections::VecDeque;
use std::f64::consts::FRAC_PI_4;

use ig_sim::constants::{EYE_HEIGHT, HEADSHOT, PLAYER_HEIGHT, RAIL_RANGE, RAIL_START};
use ig_sim::maths::{cos, hypot, max, min, round, sin};
use ig_sim::{Aabb, Input, Player, Vec3, ray_box};

use crate::robots::{body_box, wall_at};
use crate::session::{Phase, Session, Shot};
use crate::shots::Aim;
use crate::tables::tables;

const TURN: f64 = 262_144.0;
const PLACE: f64 = 4096.0;
/// Ticks from one check to the next.
pub const CHECK: u32 = 32;
/// The server takes none that is longer, in ticks or in bytes, and the last tick is not written yet: with all
/// there is, one takes fewer than so many.
const MOST: (u32, usize) = (19_200, 256 * 1024 - 128);
/// The rules' number and the count of ticks.
pub const HEAD: usize = 5;

pub const FORWARD: u8 = 1;
pub const BACK: u8 = 2;
pub const LEFT: u8 = 4;
pub const RIGHT: u8 = 8;
pub const HOP: u8 = 16;
pub const JUMP: u8 = 32;
pub const DASH: u8 = 64;
pub const MORE: u8 = 128;
pub const BOOST: u8 = 1;
pub const FIRE: u8 = 2;

/// A view in steps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    pub yaw: i64,
    pub pitch: i64,
}

impl Turn {
    fn of(a: Aim) -> Turn {
        let steps = |a: f64| round(a * TURN) as i64;
        Turn { yaw: steps(a.yaw), pitch: steps(a.pitch) }
    }

    pub fn view(self) -> Aim {
        Aim { yaw: self.yaw as f64 / TURN, pitch: self.pitch as f64 / TURN }
    }
}

/// Where we were in the last ticks. A shot leaves from the eye as last drawn, which is a little behind
/// the feet, and lower for a moment after a step up.
#[derive(Clone, Debug, Default)]
pub struct Trail(VecDeque<Vec3>);

impl Trail {
    pub fn push(&mut self, p: Vec3) {
        self.0.push_back(p);
        if self.0.len() > 7 {
            self.0.pop_front();
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// The place `off` (1/4096 m) from `p`, if we were there just now. Otherwise `p`.
    pub fn feet(&self, p: Vec3, off: [i64; 3]) -> Vec3 {
        let f = [0, 1, 2].map(|a| p[a] + off[a] as f64 / PLACE);
        for (i, a) in self.0.iter().enumerate() {
            let b = self.0.get(i + 1).copied().unwrap_or(p);
            let (x, z) = (b[0] - a[0], b[2] - a[2]);
            let l = x * x + z * z;
            let t = if l > 0.0 { max(0.0, min(1.0, ((f[0] - a[0]) * x + (f[2] - a[2]) * z) / l)) } else { 0.0 };
            if hypot(a[0] + x * t - f[0], a[2] + z * t - f[2]) < 0.03
                && f[1] < max(a[1], b[1]) + 0.03
                && f[1] > min(a[1], b[1]) - 0.63
            {
                return f;
            }
        }
        p
    }
}

/// Whom a shot goes through, the nearest first, and where it ends, against all boxes of the range.
pub fn rail(run: &Session, boxes: &[Aabb], feet: Vec3, aim: Aim) -> (Vec<Shot>, Vec3) {
    let c = cos(aim.pitch);
    let d = [-sin(aim.yaw) * c, sin(aim.pitch), -cos(aim.yaw) * c];
    let o = [feet[0] + d[0] * RAIL_START, feet[1] + EYE_HEIGHT + d[1] * RAIL_START, feet[2] + d[2] * RAIL_START];
    let wall = wall_at(boxes, o, d, RAIL_RANGE);
    let mut hits = Vec::new();
    for a in run.actors().filter(|a| a.ready && run.phase != Phase::Done) {
        if let Some(t) = ray_box(o, d, &body_box(a.pos)).filter(|t| *t > 0.0 && *t < wall) {
            let head = o[1] + d[1] * t >= a.pos[1] + PLAYER_HEIGHT * HEADSHOT;
            hits.push((t, Shot { who: a.who, head }));
        }
    }
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    let end = [o[0] + d[0] * wall, o[1] + d[1] * wall, o[2] + d[2] * wall];
    (hits.into_iter().map(|h| h.1).collect(), end)
}

/// A number for where everything stands: the same on both sides, or the run has parted.
pub fn check(p: Vec3, run: &Session) -> u32 {
    const PRIME: u32 = 16_777_619;
    let mut sum = (run.score + 1).wrapping_mul(PRIME) ^ run.shots;
    let mut add = |v: f64| {
        let bits = v.to_bits();
        sum = (sum ^ (bits >> 32) as u32).wrapping_mul(PRIME);
        sum = (sum ^ bits as u32).wrapping_mul(PRIME);
    };
    p.into_iter().for_each(&mut add);
    run.actors().for_each(|a| add(a.pos[0] + a.pos[2]));
    sum
}

/// What is written of the tick that is on: when the next begins, for its shot comes last.
#[derive(Clone, Debug)]
struct Tick {
    keys: u8,
    boost: Option<Turn>,
    fire: Option<(Turn, [i64; 3])>,
}

#[derive(Clone, Debug)]
pub struct Tape {
    pub ticks: u32,
    trail: Trail,
    bytes: Vec<u8>,
    last: Turn,
    now: Turn,
    tick: Option<Tick>,
    /// The way a stick went last, of eight: 0 is forward, 2 to the right.
    eighth: Option<u8>,
}

impl Default for Tape {
    fn default() -> Tape {
        let mut bytes = Vec::with_capacity(16_384);
        bytes.resize(HEAD, 0);
        let still = Turn::default();
        Tape { ticks: 0, trail: Trail::default(), bytes, last: still, now: still, tick: None, eighth: None }
    }
}

impl Tape {
    /// A stick goes eight ways in a try, as the keys do: that is what a tape can hold, and nobody gets further
    /// with one or the other. At a border it stays where it was.
    fn eight(&mut self, input: &mut Input) {
        let [x, y] = std::mem::take(&mut input.way);
        let keys = input.forward || input.back || input.left || input.right;
        if keys || x.hypot(y) < if self.eighth.is_none() { 0.5 } else { 0.35 } {
            self.eighth = None;
            return;
        }
        let at = x.atan2(y) / FRAC_PI_4;
        let stays = self.eighth.filter(|e| ((at - f64::from(*e) + 12.0).rem_euclid(8.0) - 4.0).abs() <= 0.65);
        // A half goes up, as JavaScript rounds.
        let e = stays.unwrap_or_else(|| (at + 0.5).floor().rem_euclid(8.0) as u8);
        self.eighth = Some(e);
        (input.forward, input.back) = (matches!(e, 7 | 0 | 1), matches!(e, 3..=5));
        (input.right, input.left) = (matches!(e, 1..=3), matches!(e, 5..=7));
    }

    /// Before the player's step. Puts the view on the tape's grid, for the step itself too.
    pub fn hands(&mut self, run: &Session, input: &mut Input, p: &mut Player) {
        if run.phase == Phase::Done {
            return; // The shot of the tick before ended it.
        }
        self.flush();
        if self.ticks.is_multiple_of(CHECK) {
            self.bytes.extend(check(p.pos, run).to_le_bytes());
        }
        self.now = Turn::of(Aim { yaw: p.yaw, pitch: p.pitch });
        Aim { yaw: p.yaw, pitch: p.pitch } = self.now.view();
        self.eight(input);
        let boost = input.boost.then(|| {
            let [yaw, pitch] = input.boost_aim.unwrap_or([p.yaw, p.pitch]);
            Turn::of(Aim { yaw, pitch })
        });
        if let Some(b) = boost {
            let Aim { yaw, pitch } = b.view();
            input.boost_aim = Some([yaw, pitch]);
        }
        let held = [
            (input.forward, FORWARD),
            (input.back, BACK),
            (input.left, LEFT),
            (input.right, RIGHT),
            (input.jump_held && p.hold_to_hop, HOP),
            (input.jump, JUMP),
            (input.dash, DASH),
        ];
        let keys = held.iter().filter(|k| k.0).fold(0, |all, k| all | k.1);
        self.tick = Some(Tick { keys, boost, fire: None });
        self.trail.push(p.pos);
        self.ticks += 1;
    }

    /// One more tick, and the server would not have it.
    pub fn is_full(&self) -> bool {
        self.ticks >= MOST.0 || self.bytes.len() >= MOST.1
    }

    /// The run put us somewhere else.
    pub fn moved(&mut self) {
        self.trail.clear();
    }

    /// We shoot: from which feet and along what, as the tape has it. `p`: our feet; `from`: those below the
    /// eye as last drawn.
    pub fn shot(&mut self, p: Vec3, from: Vec3, aim: Aim) -> (Vec3, Aim) {
        let off = [0, 1, 2].map(|a| round((from[a] - p[a]) * PLACE) as i64);
        let turn = Turn::of(aim);
        if let Some(tick) = &mut self.tick {
            tick.fire = Some((turn, off));
        }
        (self.trail.feet(p, off), turn.view())
    }

    pub fn end(mut self) -> Vec<u8> {
        self.flush();
        self.bytes[0] = tables().weekly.rules;
        self.bytes[1..HEAD].copy_from_slice(&self.ticks.to_le_bytes());
        self.bytes
    }

    fn flush(&mut self) {
        let Some(Tick { keys, boost, fire }) = self.tick.take() else { return };
        let more = if boost.is_some() { BOOST } else { 0 } | if fire.is_some() { FIRE } else { 0 };
        self.bytes.push(keys | if more > 0 { MORE } else { 0 });
        self.turn(self.last, self.now);
        if more > 0 {
            self.bytes.push(more);
        }
        if let Some(to) = boost {
            self.turn(self.now, to);
        }
        if let Some((aim, off)) = fire {
            self.turn(self.now, aim);
            off.into_iter().for_each(|v| self.number(v));
        }
        self.last = self.now;
    }

    fn turn(&mut self, from: Turn, to: Turn) {
        self.number(to.yaw - from.yaw);
        self.number(to.pitch - from.pitch);
    }

    /// Small numbers are short: seven bits a byte, the sign in the lowest.
    fn number(&mut self, v: i64) {
        let mut n = if v < 0 { -v * 2 - 1 } else { v * 2 };
        while n > 127 {
            self.bytes.push((n % 128) as u8 + 128);
            n /= 128;
        }
        self.bytes.push(n as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `Tape.eight` of the web game.
    #[test]
    fn a_stick_goes_eight_ways_in_a_try() {
        let mut tape = Tape::default();
        let mut go = |x: f64, y: f64| {
            let mut i = Input { way: [x, y], ..Input::default() };
            tape.eight(&mut i);
            assert_eq!(i.way, [0.0; 2], "the tape can hold nothing else");
            [(i.forward, 'f'), (i.back, 'b'), (i.left, 'l'), (i.right, 'r')]
                .iter()
                .filter(|k| k.0)
                .map(|k| k.1)
                .collect()
        };
        let mut is = |x: f64, y: f64, want: &str| {
            let have: String = go(x, y);
            assert_eq!(have, want, "{x} {y}");
        };
        is(0.0, 0.45, "");
        is(0.0, 0.55, "f");
        is(0.0, 0.4, "f");
        is(0.0, 0.3, "");
        for (x, y, want) in [(1.0, 1.0, "fr"), (1.0, 0.0, "r"), (1.0, -1.0, "br"), (0.0, -1.0, "b")] {
            is(x, y, want);
        }
        for (x, y, want) in [(-1.0, -1.0, "bl"), (-1.0, 0.0, "l"), (-1.0, 1.0, "fl"), (-0.01, 1.0, "f")] {
            is(x, y, want);
        }
        // 27 degrees are nearer to the next way, and it stays; 32 are too many.
        is(27.0_f64.to_radians().sin(), 27.0_f64.to_radians().cos(), "f");
        is(32.0_f64.to_radians().sin(), 32.0_f64.to_radians().cos(), "fr");
        let mut both = Input { way: [1.0, 0.0], back: true, ..Input::default() };
        tape.eight(&mut both);
        assert!(both.back && !both.right, "a key goes before it");
    }
}
