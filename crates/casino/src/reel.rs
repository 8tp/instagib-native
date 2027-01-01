//! One strip of pictures that runs, stops at its time and swings a little: the same on every machine
//! with reels. And the pictures that are lifted off it.

use aim_ui::prelude::*;

use crate::pen::Pen;
use crate::roll::{self, Cell};
use crate::rules::slots::ROWS;
use crate::spring::{Spring, clamp01, ease, lerp, soon};

/// Pictures a second.
pub const SPEED: f32 = 21.0;
/// Drawn back before it runs.
const PULL: f32 = 0.1;
/// The one everybody waits for slows down for so long, to so many pictures a second.
const BRAKE: f32 = 0.62;
const CRAWL: f32 = 5.5;

/// How far a braking strip still gets.
fn travel(left: f32) -> f32 {
    CRAWL * left + (SPEED - CRAWL) * left.powi(3) / (3.0 * BRAKE * BRAKE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Still,
    Pull,
    Run,
    Land,
}

pub struct Reel {
    strip: Vec<char>,
    at: f32,
    v: f32,
    turn: Turn,
    since: f32,
    stop_at: f32,
    spring: Spring,
    pub glow: f32,
    pub dim: f32,
}

/// A picture on a strip, and the same rushing past: their names.
pub struct Print {
    pub letter: char,
    pub cell: String,
    pub rush: String,
}

impl Reel {
    pub fn still(col: &[char]) -> Reel {
        Reel {
            strip: col.to_vec(),
            at: 0.0,
            v: 0.0,
            turn: Turn::Still,
            since: 0.0,
            stop_at: 0.0,
            spring: Spring::new(0.0, 7.0, 0.36),
            glow: 0.0,
            dim: 0.0,
        }
    }

    /// Off it goes: the `i`-th of them, to stand still after `stop_at` seconds. `reel`: the whole of it
    /// from where it stops.
    pub fn start(&mut self, reel: &[char], i: usize, stop_at: f32) {
        (self.turn, self.since, self.v, self.stop_at) = (Turn::Pull, i as f32 * -0.022, 0.0, stop_at);
        // The strip is the reel itself: what stands before the stop is what comes before it.
        self.strip = roll::strip(reel, (stop_at * SPEED).ceil() as usize + ROWS + 6, &self.strip);
        // Counts down to 0.
        self.at = (self.strip.len() - ROWS) as f32;
    }

    /// `since`: seconds since all of them started. `slow`: everybody waits for this one. True: it came
    /// to its stop just now.
    pub fn step(&mut self, dt: f32, since: f32, dim: f32, slow: bool) -> bool {
        self.since += dt;
        self.glow *= (-7.0 * dt).exp();
        self.dim = lerp(self.dim, dim, soon(14.0, dt));
        match self.turn {
            Turn::Still => {}
            Turn::Pull => {
                self.spring.x = -ease::out(clamp01(self.since / PULL)) * 0.16;
                if self.since >= PULL {
                    (self.turn, self.since, self.v) = (Turn::Run, 0.0, 0.0);
                }
            }
            Turn::Run => {
                let left = self.stop_at - since;
                // Slow enough to be read.
                self.v = if slow && left < BRAKE {
                    CRAWL + (SPEED - CRAWL) * (left.max(0.0) / BRAKE).powi(2)
                } else {
                    SPEED.min(self.v + SPEED * 9.0 * dt)
                };
                self.spring.x = (self.spring.x + self.v * dt).min(0.0);
                if self.spring.x >= 0.0 {
                    self.at -= self.v * dt;
                }
                if left <= 0.0 {
                    self.land();
                    return true;
                }
                // The strip ends exactly at its time: the last pictures are the result.
                let go = match slow {
                    false => left * SPEED,
                    true if left > BRAKE => (left - BRAKE) * SPEED + travel(BRAKE),
                    true => travel(left),
                };
                self.at = go + (self.at - go).max(0.0) * (-7.0 * dt).exp();
            }
            Turn::Land => {
                self.spring.step(dt);
                if self.spring.still() {
                    self.turn = Turn::Still;
                    self.spring.snap(0.0);
                }
            }
        }
        false
    }

    fn land(&mut self) {
        (self.turn, self.at, self.glow) = (Turn::Land, 0.0, 1.0);
        self.strip.truncate(ROWS);
        self.spring.snap(0.0);
        self.spring.v = 2.5;
    }

    /// How far it swings over its place, in pictures. None while it runs.
    pub fn stands(&self) -> Option<f32> {
        matches!(self.turn, Turn::Land | Turn::Still).then_some(self.spring.x)
    }

    /// From the upper left corner of its window. `smear`: so much longer is a picture that rushes past.
    pub fn draw(&self, g: &mut Painter, x: f32, y: f32, cell: Vec2, smear: f32, prints: &[Print]) {
        let off = if self.stands().is_some() { 0.0 } else { self.at } - self.spring.x;
        let fast = if self.turn == Turn::Run { clamp01((self.v - 9.0) / 8.0) } else { 0.0 };
        let first = off.floor();
        g.at(x, y + (first - off) * cell.y, 0.0, (1.0, 1.0), |g| {
            for j in -1..=ROWS as i32 {
                let at = (first as i32 + j).rem_euclid(self.strip.len() as i32) as usize;
                let Some(print) = prints.iter().find(|p| p.letter == self.strip[at]) else { continue };
                let y = j as f32 * cell.y;
                if fast < 1.0 {
                    g.sheet(&print.cell, rect(0.0, y, cell.x, cell.y), 1.0);
                }
                if fast > 0.0 {
                    g.sheet(&print.rush, rect(0.0, y - smear / 2.0, cell.x, cell.y + smear), fast);
                }
            }
        });
    }
}

// --- lifted pictures

pub struct Pop {
    pub cell: Cell,
    /// How far it is lifted.
    pub s: Spring,
    pub flash: f32,
}

#[derive(Default)]
pub struct Pops(pub Vec<Pop>);

impl Pops {
    pub fn pop(&mut self, cell: Cell, k: f32, flash: f32) {
        let i = self.0.iter().position(|p| p.cell == cell).unwrap_or_else(|| {
            self.0.push(Pop { cell, s: Spring::new(0.0, 4.4, 0.34), flash: 0.0 });
            self.0.len() - 1
        });
        self.0[i].s.to = k;
        self.0[i].flash = flash;
    }

    /// Only these stay up, and so far.
    pub fn light(&mut self, cells: &[Cell], k: f32) {
        for p in self.0.iter_mut().filter(|p| !cells.contains(&p.cell)) {
            p.s.to = 0.0;
        }
        for c in cells {
            self.pop(*c, k, if k < 1.0 { 0.0 } else { 1.0 });
        }
    }

    pub fn step(&mut self, dt: f32) {
        for p in &mut self.0 {
            p.s.step(dt);
            p.flash *= (-6.0 * dt).exp();
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::book::tables;
    use crate::wire::Round;

    /// The reels stand where the server stopped them.
    pub fn stand(reels: &[Reel], round: &Round) {
        let machine = tables().machine(round.game).unwrap();
        let stops = &round.view.spins.as_ref().unwrap()[0].stops;
        assert_eq!(reels.len(), stops.len());
        for ((reel, stop), strip) in reels.iter().zip(stops).zip(&machine.reels) {
            let there: Vec<char> = strip.chars().cycle().skip(*stop).take(ROWS).collect();
            assert!(reel.stands().is_some());
            assert_eq!(reel.strip[..ROWS], there);
        }
    }

    /// Whatever the frames are, it stops at its time and on what was given.
    #[test]
    fn a_reel_ends_on_its_stop() {
        for (hz, slow) in [(30.0, false), (60.0, true), (240.0, true), (144.0, false)] {
            let (whole, before) = (['A', 'B', 'C', 'D', 'E', 'F'], ['X', 'Y', 'Z']);
            let mut reel = Reel::still(&before);
            reel.start(&whole, 1, 1.4);
            let mut t = 0.0;
            while t < 3.0 {
                t += 1.0 / hz;
                if reel.step(1.0 / hz, t, 0.0, slow) {
                    break;
                }
                assert!(reel.stands().is_none());
            }
            assert!((1.4..1.45).contains(&t), "{t}");
            assert_eq!(reel.strip, ['A', 'B', 'C']);
        }
    }
}
