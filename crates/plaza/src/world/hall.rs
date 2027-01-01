//! What changes in the games hall, for everybody around: the machines' pictures and lights, the jackpots'
//! numbers, balls on the large board, coins for a win, the fountain on the roof for a jackpot, the shutters.
//! It follows [`Corner`] and never says more than that: nobody sees what somebody lost, and the ball on the
//! board is only a ball. `hub/corner-fx.ts`.

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use ig_render::placed;
use ig_render::plaza::{Files, Flat, How, Sheet, Small, Town};

use super::space::{Chance, Cut, Eye, Pen, V3, Wall, add, light_of, mixed, sized, small, times};
use crate::corner::Corner;
use crate::tables::{Sign, tables};
use crate::wire::{Shown, Win};
use crate::words::number;

const FOUNTAIN: f32 = 6.5;
/// Seconds between two coins of it, how fast they go up, and how large they are.
const EACH: f32 = 1.0 / 26.0;
const UP: f32 = 9.5;
const LARGE: f32 = 2.7;
const GRAVITY: f32 = -9.8;
/// A digit's cell on a jackpot sign, in heights of the sign.
const TALL: f32 = 1.3;
const SHUT: f32 = 1.4;
const SLAT: f32 = 0.25;
const ROWS: u32 = 12;
/// From pin to pin.
const PEG: f32 = 0.13;
/// Seconds: a number over somebody.
const SAID: f32 = 4.0;

/// The sheet with the digits and the machines' pictures.
const SIZE: [f32; 2] = [1280.0, 512.0];
const GLYPHS: &str = "0123456789,+";
const CELL: [f32; 2] = [104.0, 128.0];
const EDGE: f32 = 4.0;
const GAMES: [&str; 5] = ["popcorn", "double", "overcharge", "poker", "mines"];

/// Of a win: how long its light goes on, and how many coins fly.
fn glad(what: Shown) -> (f32, u32) {
    match what {
        Shown::Win => (1.0, 5),
        Shown::Good => (2.0, 14),
        Shown::Big => (4.0, 44),
        Shown::Jackpot => (8.0, 60),
    }
}

fn color_of(game: &str) -> u32 {
    match game {
        "popcorn" => 0xffc23a,
        "double" => 0xff6a4e,
        "overcharge" => 0x58c8ff,
        "poker" => 0x7d9bff,
        "mines" => 0x9be04a,
        "blackjack" => 0x4ee6a4,
        "drop" => 0xff86d2,
        _ => 0xffffff,
    }
}

fn part(x: f32, y: f32, w: f32, h: f32) -> Cut {
    [x / SIZE[0], y / SIZE[1], (x + w) / SIZE[0], (y + h) / SIZE[1]]
}

/// `i`: 0 or 1, the two it changes between while somebody plays. None: this game has none.
fn picture(game: &str, i: u32) -> Option<Cut> {
    let n = GAMES.iter().position(|g| *g == game)?;
    Some(part(n as f32 * 256.0 + 2.0, CELL[1] + i as f32 * 192.0 + 2.0, 252.0, 185.0))
}

/// A number, in the middle of a wall.
fn write(out: &mut Vec<Flat>, wall: &Wall, text: &str, tall: f32, color: [f32; 4]) {
    let pen = Pen { sheet: Sheet::Corner, how: How::Veil, order: 3 };
    let wide = |c: char| {
        tall * if c == ',' {
            0.22
        } else if c == '+' {
            0.48
        } else {
            0.42
        }
    };
    let mut x = -text.chars().map(wide).sum::<f32>() / 2.0;
    for c in text.chars() {
        if let Some(n) = GLYPHS.find(c) {
            // Less than all of its cell: the one beside it must not show at the edge.
            let on = CELL[0] - 2.0 * EDGE;
            let four = wall.quad([x + wide(c) / 2.0, 0.0], [tall * on / CELL[1], tall], 0.012);
            pen.quad(out, four, part(n as f32 * CELL[0] + EDGE, 0.0, on, CELL[1]), color);
        }
        x += wide(c);
    }
}

fn bright(color: u32, k: f32) -> [f32; 4] {
    let [r, g, b] = times(light_of(color), k);
    [r, g, b, 1.0]
}

struct Coin {
    at: V3,
    vel: V3,
    left: f32,
    size: f32,
    floor: f32,
    turn: f32,
}

struct Pot {
    wall: Wall,
    high: f32,
    /// None: the largest of all, on the roof.
    game: Option<&'static str>,
    shown: f64,
    /// What is written there, and of which number.
    text: String,
    of: i64,
}

/// A ball: before which row it is, how far right, and how far on the way to the next pin.
struct Fall {
    row: u32,
    at: f32,
    t: f32,
    side: f32,
    seat: usize,
}

/// Over somebody's head, what they won.
struct Said {
    text: String,
    game: &'static str,
    at: V3,
    left: f32,
}

struct Shapes {
    lamp: u8,
    coin: u8,
    ball: u8,
    slat: u8,
}

pub struct Hall {
    shapes: Shapes,
    most: usize,
    /// They never change.
    pegs: Vec<Small>,
    pots: Vec<Pot>,
    /// By seat: until when its light is on.
    glad: BTreeMap<usize, f32>,
    live: Vec<Coin>,
    falls: Vec<Fall>,
    said: Vec<Said>,
    /// Seconds the fountain still runs, and until its next coin.
    pour: f32,
    next: f32,
    time: f32,
    /// 0: open, 1: down. None: not looked yet.
    shut: Option<f32>,
    chance: Chance,
}

fn solid(shape: u8, at: V3, size: V3, color: V3) -> Small {
    Small { shape, at: sized(at, size), color, light: false }
}

/// Between two pins, to the side and down.
fn gap(board: &Sign) -> [f32; 2] {
    [board.w as f32 / (ROWS as f32 + 2.4), (board.h as f32 - 0.75) / ROWS as f32]
}

fn pegs(shape: u8) -> Vec<Small> {
    let board = &tables().places.casino.board;
    let (wall, [x, y], top) = (Wall::of(board), gap(board), board.h as f32 / 2.0 - 0.4);
    let row = |r: u32| (0..r + 3).map(move |k| (r, k));
    let pins = (0..ROWS).flat_map(row).map(|(r, k)| {
        let at = wall.point((k as f32 - (r as f32 + 2.0) / 2.0) * x, top - r as f32 * y, 0.08);
        solid(shape, at, [1.0; 3], light_of(0xffe9c8))
    });
    // Where they end, brighter to the sides.
    let ends = (0..13).map(|k| {
        let off = k as f32 - 6.0;
        let color = mixed(light_of(0x5b3f86), light_of(0xff5a3c), off.abs() / 6.0);
        solid(shape, wall.point(off * x, top - ROWS as f32 * y + 0.02, 0.06), [x * 9.6, 1.8, 1.0], color)
    });
    pins.chain(ends).collect()
}

impl Hall {
    pub fn new(files: &Files, fine: bool) -> Hall {
        let shape = |name| files.small(name).unwrap_or(0);
        let casino = &tables().places.casino;
        let pot = |sign: &Sign, game| Pot {
            wall: Wall::of(sign),
            high: sign.h as f32,
            game,
            shown: 0.0,
            text: String::new(),
            of: 0,
        };
        let pots = casino.pots.iter().map(|p| pot(&p.sign, Some(p.game.as_str())));
        Hall {
            shapes: Shapes { lamp: shape("lamp"), coin: shape("coin"), ball: shape("ball"), slat: shape("slat") },
            most: if fine { 220 } else { 90 },
            pegs: pegs(shape("peg")),
            pots: pots.chain([pot(&casino.most, None)]).collect(),
            glad: BTreeMap::new(),
            live: Vec::new(),
            falls: Vec::new(),
            said: Vec::new(),
            pour: 0.0,
            next: 0.0,
            time: 0.0,
            shut: None,
            chance: Chance::default(),
        }
    }

    /// Somebody won. We know our own number already. `calm`: less motion, then the light and the number
    /// say it.
    pub fn won(&mut self, win: &Win, ours: bool, calm: bool) {
        let Some(seat) = tables().places.seats.get(win.seat).filter(|_| self.shut == Some(0.0)) else { return };
        let (sec, coins) = glad(win.what);
        self.glad.insert(win.seat, sec);
        let at = small(seat.at);
        if let Some(coins) = win.coins.filter(|c| *c > 0 && !ours) {
            if self.said.len() > 1 {
                self.said.remove(0);
            }
            let up = if seat.stand { 2.6 } else { 2.35 };
            let text = format!("+{}", number(coins));
            self.said.push(Said { text, game: &seat.game, at: [at[0], at[1] + up, at[2]], left: SAID });
        }
        if calm {
            return;
        }
        // To the machine, and from there back over whoever sits before it.
        let (x, z) = (-seat.yaw.sin() as f32, -seat.yaw.cos() as f32);
        let high = if win.what == Shown::Win { 1.0 } else { 2.6 };
        for _ in 0..coins {
            let c = &mut self.chance;
            let side = c.between(-0.3, 0.3);
            let from = [at[0] + x * 0.7 - z * side, at[1] + 1.0, at[2] + z * 0.7 + x * side];
            let mut out = |v: f32| -v * c.between(0.6, 2.0) + c.between(-0.8, 0.8);
            let (vx, vz) = (out(x), out(z));
            let vel = [vx, 2.0 + c.next() * high, vz];
            let life = c.between(1.1, 1.8);
            self.throw(from, vel, life, 1.0, at[1]);
        }
        if win.what == Shown::Jackpot {
            self.pour = FOUNTAIN;
        }
    }

    fn throw(&mut self, at: V3, vel: V3, left: f32, size: f32, floor: f32) {
        if self.live.len() < self.most {
            self.live.push(Coin { at, vel, left, size, floor, turn: self.chance.between(0.0, 6.0) });
        }
    }

    /// `open`: one can play there.
    pub fn step(&mut self, corner: &Corner, open: bool, eye: &Eye, (dt, calm): (f32, bool), town: &mut Town) {
        self.time += dt;
        self.roll(dt, open, calm, &mut town.small);
        if self.shut != Some(1.0) {
            self.lights(dt, corner, calm, town);
            self.count(dt, corner, &mut town.flats);
            self.speak(dt, eye, &mut town.flats);
            self.drop(dt, corner, calm, &mut town.small);
            town.small.extend_from_slice(&self.pegs);
        }
        self.fly(dt, calm, &mut town.small);
    }

    fn lights(&mut self, dt: f32, corner: &Corner, calm: bool, town: &mut Town) {
        self.glad.retain(|_, left| {
            *left -= dt;
            *left > 0.0
        });
        let beat = (self.time * 6.0) as u32 % 2 == 1;
        let pen = Pen { sheet: Sheet::Corner, how: How::Cut, order: 0 };
        for (n, seat) in tables().places.seats.iter().enumerate() {
            let (glad, on) = (self.glad.contains_key(&n), corner.seats.get(&n).is_some_and(|s| s.on));
            if let Some(at) = seat.lamp {
                let flash = match (glad, on, calm) {
                    (true, _, true) => 1.9,
                    (true, ..) => {
                        if beat {
                            2.6
                        } else {
                            0.8
                        }
                    }
                    (_, true, true) => 1.5,
                    (_, true, _) => 1.45 + 0.35 * (self.time * 7.0 + n as f32).sin(),
                    _ => 0.3,
                };
                // On a table a large one looks like a cup.
                let size = if seat.game == "blackjack" { 0.5 } else { 1.0 };
                let color = times(light_of(if glad { 0xffe9a8 } else { color_of(&seat.game) }), flash);
                town.small.push(solid(self.shapes.lamp, small(at), [size; 3], color));
            }
            let Some(screen) = &seat.screen else { continue };
            let quick = if matches!(seat.game.as_str(), "poker" | "mines") { 1.6 } else { 7.0 };
            let second = on && !calm && (self.time * quick + n as f32 * 0.3) as u32 % 2 == 1;
            let Some(cut) = picture(&seat.game, u32::from(second)) else { continue };
            let level = match (glad, on) {
                (true, _) if calm || beat => 1.5,
                (true, _) => 0.9,
                (_, true) => 1.15,
                _ => 0.55,
            };
            let four = Wall::of(screen).quad([0.0; 2], [screen.w as f32, screen.h as f32], 0.012);
            pen.quad(&mut town.flats, four, cut, [level, level, level, 1.0]);
        }
    }

    /// The jackpots go up by and by.
    fn count(&mut self, dt: f32, corner: &Corner, out: &mut Vec<Flat>) {
        let most = corner.pots.values().copied().fold(0.0, f64::max);
        for pot in &mut self.pots {
            let to = pot.game.map_or(most, |g| corner.pots.get(g).copied().unwrap_or(0.0));
            if pot.shown == 0.0 || to == 0.0 {
                pot.shown = to;
            }
            let (d, dt) = (to - pot.shown, f64::from(dt));
            let rate = if d < 0.0 { 4.0 } else { 1.6 };
            let step = d * (1.0 - (-rate * dt).exp()) + if d == 0.0 { 0.0 } else { d.signum() * dt * 2.0 };
            pot.shown = if step.abs() >= d.abs() { to } else { pot.shown + step };
            let whole = pot.shown.floor() as i64;
            if whole != pot.of {
                pot.of = whole;
                pot.text = if pot.shown > 0.0 { number(whole) } else { String::new() };
            }
            // Somebody's own number stands right before it.
            let hidden = pot.game.is_some_and(|g| self.said.iter().any(|s| s.game == g));
            write(out, &pot.wall, &pot.text, pot.high * TALL, bright(0xffc94a, if hidden { 0.3 } else { 1.7 }));
        }
    }

    fn speak(&mut self, dt: f32, eye: &Eye, out: &mut Vec<Flat>) {
        self.said.retain_mut(|s| {
            s.left -= dt;
            s.left > 0.0
        });
        for s in &self.said {
            let up = 1.0 - (-(SAID - s.left) * 5.0).exp();
            let size = (s.left * 4.0).min(1.0) * up;
            let to = [eye.at[0] - s.at[0], eye.at[2] - s.at[2]];
            let wall = Wall::new([s.at[0], s.at[1] + up * 0.35, s.at[2]], (-to[0]).atan2(-to[1]));
            write(out, &wall, &s.text, 0.8 * size, bright(0xfff3dc, 1.5));
        }
    }

    fn fly(&mut self, dt: f32, calm: bool, out: &mut Vec<Small>) {
        if calm {
            self.pour = 0.0;
        }
        if self.pour > 0.0 {
            let from = small(tables().places.casino.fountain);
            self.pour -= dt;
            self.next -= dt;
            while self.next <= 0.0 {
                self.next += EACH;
                let (a, off) = (self.chance.next() * TAU, self.chance.between(0.4, 2.6));
                let up = UP * self.chance.between(0.8, 1.05);
                self.throw(from, [a.cos() * off, up, a.sin() * off], 2.4, LARGE, 0.0);
            }
        }
        let color = times(light_of(0xffc02e), 1.25);
        let (time, shape) = (self.time, self.shapes.coin);
        self.live.retain_mut(|c| {
            c.left -= dt;
            if c.left <= 0.0 {
                return false;
            }
            c.vel[1] += GRAVITY * dt;
            c.at = add(c.at, c.vel, dt);
            let floor = c.floor + 0.02;
            if c.at[1] < floor && c.vel[1] < 0.0 {
                c.at[1] = floor;
                c.vel = [c.vel[0] * 0.6, c.vel[1] * -0.35, c.vel[2] * 0.6];
            }
            let lies = c.at[1] < c.floor + 0.05;
            let turn = if lies { [0.0, c.turn, 0.0] } else { [c.turn + time * 9.0, c.turn, time * 5.0] };
            let at = placed(c.at, turn, c.size * (c.left * 4.0).min(1.0));
            out.push(Small { shape, at, color, light: false });
            true
        });
    }

    /// The large board: a ball for everybody who plays there.
    fn drop(&mut self, dt: f32, corner: &Corner, calm: bool, out: &mut Vec<Small>) {
        for (n, s) in tables().places.seats.iter().enumerate() {
            let plays = s.game == "drop" && !calm && corner.seats.get(&n).is_some_and(|s| s.on);
            if plays && self.falls.iter().all(|f| f.seat != n) {
                let (t, side) = (-self.chance.next() * 0.4, self.chance.side());
                self.falls.push(Fall { row: 0, at: 0.0, t, side, seat: n });
            }
        }
        let chance = &mut self.chance;
        self.falls.retain_mut(|f| {
            f.t += dt / PEG;
            while f.t >= 1.0 {
                (f.t, f.at, f.row) = (f.t - 1.0, f.at + f.side / 2.0, f.row + 1);
                f.side = chance.side();
            }
            f.row < ROWS
        });
        let board = &tables().places.casino.board;
        let (wall, [x, y], top) = (Wall::of(board), gap(board), board.h as f32 / 2.0 - 0.4);
        for f in self.falls.iter().take(3) {
            let t = f.t.max(0.0);
            let down = top + 0.14 - (f.row as f32 + t * t) * y + 0.07 * (t * TAU / 2.0).sin();
            let color = times(light_of([0xffc23a, 0x58c8ff, 0xff86d2][f.seat % 3]), 1.3);
            out.push(solid(self.shapes.ball, wall.point((f.at + f.side / 2.0 * t) * x, down, 0.1), [1.0; 3], color));
        }
    }

    /// The shutters: down from the top, slat by slat.
    fn roll(&mut self, dt: f32, open: bool, calm: bool, out: &mut Vec<Small>) {
        let to = if open { 0.0 } else { 1.0 };
        let now = match self.shut {
            Some(now) if !calm => now + (to - now).clamp(-dt / SHUT, dt / SHUT),
            _ => to,
        };
        if !open && self.shut != Some(to) {
            // Nothing goes on in there.
            self.glad.clear();
            self.said.clear();
            self.falls.clear();
            self.live.clear();
            self.pour = 0.0;
        }
        self.shut = Some(now);
        if now <= 0.0 {
            return;
        }
        let mut i = 0;
        for b in &tables().places.casino.shutters {
            let size: V3 = std::array::from_fn(|k| (b.max[k] - b.min[k]) as f32);
            let middle: V3 = std::array::from_fn(|k| ((b.min[k] + b.max[k]) / 2.0) as f32);
            let wide = size[0] > size[2];
            for k in 0..(size[1] / SLAT).ceil() as u32 {
                // Every second one lies back a little.
                let thin = if k % 2 == 1 { 1.0 } else { 0.8 };
                let color = light_of(if i % 2 == 1 { 0x8d8490 } else { 0x7b727e });
                i += 1;
                let y = b.min[1] as f32 + (k as f32 + 0.5) * SLAT + (1.0 - now) * size[1];
                if y <= b.max[1] as f32 {
                    let (x, z) = if wide { (1.0, thin) } else { (thin, 1.0) };
                    let size = [size[0] * x, 1.0, size[2] * z];
                    out.push(solid(self.shapes.slat, [middle[0], y, middle[2]], size, color));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stands_in_the_middle_of_its_sign() {
        let mut out = Vec::new();
        write(&mut out, &Wall::new([0.0; 3], 0.0), "+1,204", 1.0, [1.0; 4]);
        assert_eq!(out.len(), 12, "two halves each");
        // A wall at yaw 0 looks to -z: its right is where x gets less.
        let x = |f: &Flat| f.corners.map(|c| c.at[0]);
        let (first, last) = (x(&out[0]), x(&out[10]));
        assert!(first[0] > 0.0 && last[1] < 0.0 && (first[0] + last[1]).abs() < 0.07, "{first:?} {last:?}");
        assert_eq!(picture("mines", 1), Some([1026.0 / 1280.0, 322.0 / 512.0, 1278.0 / 1280.0, 507.0 / 512.0]));
        assert_eq!(picture("drop", 0), None);
    }
}
