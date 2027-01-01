//! From the server's stops to what is seen on reels: what every machine with reels needs of it.

use crate::book::Machine;
use crate::rules::slots::{self, ROWS};
use crate::rules::{WinStep, win_step};
use crate::wire::{Film, Spin};

/// Reel and row.
pub type Cell = (usize, usize);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tier {
    #[default]
    None,
    /// Something, but no more than was bet.
    Back,
    Small,
    Good,
    Big,
}

/// Everything in hundredths but `whole`, the whole coins that came.
pub fn tier(won: i64, staked: i64, whole: i64) -> Tier {
    match win_step(won, staked) {
        WinStep::Over if whole > 0 => Tier::Back,
        WinStep::Over => Tier::None,
        WinStep::Win => Tier::Small,
        WinStep::Good => Tier::Good,
        WinStep::Big => Tier::Big,
    }
}

#[derive(Clone, Debug, Default)]
pub struct Stop {
    pub grid: Vec<Vec<char>>,
    /// Every reel whole, from where it stopped.
    pub reels: Vec<Vec<char>>,
    /// What pays, the best line first.
    pub lines: Vec<Vec<Cell>>,
}

pub fn stop(m: &Machine, film: Option<Film>, spin: &Spin) -> Stop {
    let grid = slots::grid(m, film, &spin.stops, spin.stay.as_deref().unwrap_or(&[]));
    let mut lines = slots::read(m, &grid).lines;
    lines.sort_by_key(|l| -l.pays);
    let whole = |(strip, at): (&String, &usize)| {
        let n = strip.chars().count();
        strip.chars().cycle().skip(*at).take(n).collect()
    };
    Stop {
        reels: slots::reels(m, film).iter().zip(&spin.stops).map(whole).collect(),
        lines: lines.iter().map(|l| (0..l.count).map(|i| (i, m.lines[l.line][i])).collect()).collect(),
        grid,
    }
}

/// Every place of these lines once, in the order they are met.
pub fn cells(lines: &[Vec<Cell>]) -> Vec<Cell> {
    let mut all: Vec<Cell> = Vec::new();
    for cell in lines.iter().flatten() {
        if !all.contains(cell) {
            all.push(*cell);
        }
    }
    all
}

/// The reels of `cells`, from the left.
pub fn columns(cells: &[Cell]) -> Vec<usize> {
    let mut all: Vec<usize> = cells.iter().map(|c| c.0).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// A strip that ends on `last`, for a reel that runs so many pictures before it.
pub fn strip(reel: &[char], run: usize, before: &[char]) -> Vec<char> {
    let mut all: Vec<char> = reel.iter().copied().cycle().take(run).collect();
    all.extend(before.iter().take(ROWS));
    all
}
