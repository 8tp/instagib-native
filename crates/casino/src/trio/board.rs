//! The letter board and the bulbs around the sign.

use aim_ui::prelude::*;
use ig_items::count;

use super::Colors;
use super::layout::{BOARD, bulbs, seen};
use crate::letters::Letters;
use crate::pen::{Pen, rgba};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lights {
    Idle,
    Run,
    Win,
    Out,
}

pub struct Board {
    pub colors: &'static Colors,
    letters: Letters,
    /// The jackpot is what it says.
    says_pot: bool,
    coins: i64,
    lights: Lights,
    lights_t: f32,
}

impl Board {
    pub fn new(colors: &'static Colors) -> Board {
        let letters = Letters::default();
        let mut board = Board { colors, letters, says_pot: true, coins: 0, lights: Lights::Idle, lights_t: 0.0 };
        board.pot(true);
        board
    }

    pub fn say<const N: usize>(&mut self, line: [(String, u32); N]) {
        self.letters.say(line);
        self.says_pot = false;
    }

    /// Back to the jackpot, if it says something else.
    pub fn pot(&mut self, at_once: bool) {
        if self.says_pot && !at_once {
            return;
        }
        self.say([("JACKPOT".into(), self.colors.ink), (count(self.coins.max(0) as u64), self.colors.red)]);
        self.says_pot = true;
        if at_once {
            self.letters.stand();
        }
    }

    pub fn set_pot(&mut self, coins: i64) {
        if coins != self.coins {
            self.coins = coins;
            if self.says_pot {
                self.pot(true);
            }
        }
    }

    /// The second part while it is counted.
    pub fn won(&mut self, coins: i64) {
        self.letters.second(format!("+{}", count(coins as u64)));
    }

    pub fn lit(&mut self, lights: Lights) {
        (self.lights, self.lights_t) = (lights, 0.0);
    }

    pub fn step(&mut self, dt: f32) {
        self.letters.step(dt);
        self.lights_t += dt;
    }

    pub fn draw(&self, g: &mut Painter) {
        let from = seen(BOARD.x, BOARD.y, 36.0);
        let wide = seen(BOARD.right(), 0.0, 36.0).x - from.x;
        self.letters.draw(g, rect(from.x, from.y, wide, BOARD.h + 1.0), (22.0, 20.0), 35.0);
    }

    pub fn draw_bulbs(&self, g: &mut Painter, t: f32, calm: bool, dark: bool, card: bool) {
        let since = self.lights_t;
        for (i, at) in bulbs().enumerate() {
            let at = seen(at.x, at.y, 90.0);
            let n = i as f32;
            let on = match self.lights {
                _ if calm => 0.8,
                Lights::Idle => 0.55 + 0.45 * (t * 1.7 + (i % 2) as f32 * std::f32::consts::PI).sin(),
                Lights::Run => 0.2 + 0.8 * (1.0 - (n - t * 30.0).rem_euclid(6.0) / 3.0).max(0.0),
                Lights::Out => {
                    if since < 0.24 || dark {
                        0.05
                    } else {
                        0.6
                    }
                }
                Lights::Win if card => {
                    if (n - (t * 12.0).floor()).rem_euclid(3.0) == 0.0 {
                        0.3
                    } else {
                        1.0
                    }
                }
                Lights::Win => 0.7 + 0.3 * (since * 26.0).sin(),
            };
            if on < 0.03 {
                continue;
            }
            g.shine(0xFFB45C, at.x, at.y, 24.0, on * 0.7);
            g.shine(0xFFF3CF, at.x, at.y, 10.0, on);
            g.disc(at.x, at.y, 4.9, rgba(0xFFF8E0, on * 0.95));
        }
    }
}
