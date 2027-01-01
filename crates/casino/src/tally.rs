//! Coins that are counted up on a torn ticket, each figure with a jump of its own.

use aim_ui::prelude::*;
use ig_items::count;

use crate::pen::{Pen, Ticket};
use crate::spring::{Spring, clamp01, counted};

pub struct Tally {
    /// How many, how long since, how many are seen, and whether that is all of them.
    is: Option<(i64, f32, i64, bool)>,
    digits: [Spring; 9],
    /// How large the ticket is.
    pub amount: Spring,
}

impl Default for Tally {
    fn default() -> Tally {
        Tally { is: None, digits: [Spring::new(0.0, 7.0, 0.4); 9], amount: Spring::new(0.0, 4.6, 0.4) }
    }
}

/// What a step of counting did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counted {
    /// So many more are seen.
    pub more: i64,
    /// How far it is, 0 to 1.
    pub k: f32,
    /// It came to its end just now.
    pub end: bool,
}

impl Tally {
    pub fn clear(&mut self) {
        self.is = None;
        self.amount.snap(0.0);
    }

    pub fn begin(&mut self, coins: i64) {
        (self.amount.to, self.amount.v) = (1.0, 6.0);
        self.is = Some((coins, 0.0, 0, false));
    }

    pub fn on(&self) -> bool {
        self.is.is_some()
    }

    pub fn done(&self) -> bool {
        self.is.is_some_and(|i| i.3)
    }

    /// Seconds since it began.
    pub fn since(&self) -> f32 {
        self.is.map_or(0.0, |i| i.1)
    }

    pub fn step(&mut self, dt: f32) {
        self.amount.step(dt);
        for d in &mut self.digits {
            d.step(dt);
        }
    }

    /// Counts on for `dt` of the `dur` it takes. None: there is nothing to count.
    pub fn count(&mut self, dt: f32, dur: f32) -> Option<Counted> {
        let (to, t, last, done) = self.is.as_mut().filter(|i| !i.3)?;
        *t += dt;
        let k = clamp01(*t / dur);
        let v = counted(*to, k);
        let more = v - *last;
        if more != 0 {
            let (before, now) = (format!("{last:>8}"), format!("{v:>8}"));
            for ((a, b), d) in before.bytes().zip(now.bytes()).zip(&mut self.digits).take(6) {
                if a != b {
                    d.x = d.x.max(0.5);
                }
            }
            *last = v;
        }
        *done = k >= 1.0;
        Some(Counted { more, k, end: *done })
    }

    /// The last bit: everything jumps.
    pub fn finish(&mut self) {
        for d in &mut self.digits {
            d.x = 1.0;
        }
        self.amount.kick(9.0);
    }

    pub fn draw(&self, g: &mut Painter, sign: &str, x: f32, y: f32, size: f32) {
        let Some((_, _, last, _)) = self.is.filter(|_| self.amount.x > 0.02) else { return };
        let text = format!("{sign}{}", count(last.max(1) as u64));
        let bump: [f32; 9] = std::array::from_fn(|i| self.digits[i].x);
        g.ticket(x, y, Ticket { bump: &bump, ..Ticket::new(&text, size * self.amount.x) });
    }
}
