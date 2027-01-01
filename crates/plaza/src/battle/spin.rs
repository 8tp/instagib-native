//! The two reels of a round: where they stand at any moment, worked out before they start and then only
//! read. `makePair` of `src/screens/case/spin.ts`, number for number: everybody who watches a battle sees
//! the same.
//!
//! Honest: a spin is made from random numbers and nothing else. It is never told what was won or what is
//! on the cards. Unit: cards. `at(t)` = 7 means that card 7 is exactly at the mark.

use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    /// Stops dead somewhere on a card.
    Dead,
    /// Creeps to a hair before an edge, hangs there, tips over.
    Over,
    /// Rolls a hair over an edge, hangs there, falls back.
    Back,
    /// Creeps to an edge and stays there, a hair before or behind it.
    Stays,
}

/// The endings, and how often. Which one it is depends on nothing.
const ODDS: [(Ending, f64); 4] =
    [(Ending::Dead, 0.3), (Ending::Over, 0.28), (Ending::Back, 0.22), (Ending::Stays, 0.2)];

fn draw(rnd: &mut dyn FnMut() -> f64) -> Ending {
    let mut r = rnd();
    for (ending, k) in ODDS {
        r -= k;
        if r < 0.0 {
            return ending;
        }
    }
    Ending::Dead
}

/// The pace of a battle: so many cards on the way in, which takes this long alone.
const CARDS: f64 = 12.0;
const SEC: f64 = 1.6;
/// Cards a second it still has when it stops dead.
const DEAD: f64 = 1.8;
/// Cards a second up to the edge, from this far before it.
const CREEP: (f64, f64) = (0.32, 0.38);
const SHORT: (f64, f64) = (0.08, 0.1);
/// The breath, of a whole one, and how steep it is on both sides of the edge.
const WAIT: f64 = 0.6;
const STEEP: f64 = 11.0;
/// So far from the edge it stops tipping and falls into its place.
const HILL: f64 = 0.2;
const LAST: f64 = 0.035;

type Way = Box<dyn Fn(f64) -> f64 + Send + Sync>;

pub struct Spin {
    /// The card it ends on.
    pub land: i32,
    /// From here on every card counts: the last two or so.
    pub slow: f64,
    /// Nearly still. The breath begins.
    pub edge: f64,
    /// It has landed.
    pub stop: f64,
    /// From when on, and where it is so long after that.
    parts: Vec<(f64, Way)>,
}

impl std::fmt::Debug for Spin {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Spin to {} in {}", self.land, self.stop)
    }
}

/// Comes to rest at `c`, from `x` with speed `v`: a damped spring, solved exactly.
fn rest(c: f64, x: f64, v: f64, hz: f64, damp: f64) -> Way {
    let w = hz * TAU;
    let wd = w * (1.0 - damp * damp).sqrt();
    let a = x - c;
    let b = (v + damp * w * a) / wd;
    Box::new(move |t| c + (-damp * w * t).exp() * (a * (wd * t).cos() + b * (wd * t).sin()))
}

impl Spin {
    pub fn at(&self, t: f64) -> f64 {
        let (from, f) = self.parts.iter().rev().find(|(from, _)| t >= *from).unwrap_or(&self.parts[0]);
        f((t - from).max(0.0))
    }

    /// `sec`: how long the way in takes; None: as chance says. `roll`: six random numbers.
    fn new(ending: Ending, sec: Option<f64>, roll: &[f64; 6]) -> Spin {
        let between = |(a, b): (f64, f64), n: usize| a + (b - a) * roll[n];
        let sec = sec.unwrap_or(SEC);
        let mut parts: Vec<(f64, Way)> = Vec::with_capacity(5);
        // The way in: fast, then slower and slower, until it creeps at `v`. Returns when there are two
        // cards left of it.
        let way = |parts: &mut Vec<(f64, Way)>, to: f64, v: f64, power: f64| {
            let far = to - v * sec;
            let f = move |t: f64| v * t + far * (1.0 - (1.0 - t / sec).powf(power));
            let mut slow = sec;
            while slow > 0.0 && f(slow) > to - 2.0 {
                slow -= 0.01;
            }
            parts.push((0.0, Box::new(f)));
            slow
        };
        let done = |parts, land: f64, slow, stop| Spin { land: land as i32, slow, edge: sec, stop, parts };

        if ending == Ending::Dead {
            let to = CARDS + between((-0.28, 0.28), 1);
            let slow = way(&mut parts, to, DEAD, 2.6);
            parts.push((sec, rest(to, to, DEAD, 4.5, 0.32)));
            return done(parts, CARDS, slow, sec);
        }

        let edge = CARDS + 0.5;
        let v = between(CREEP, 1);
        // So far before the edge the creeping begins.
        let short = between(SHORT, 2);
        let slow = way(&mut parts, edge - short, v, 3.0);
        if ending == Ending::Over {
            // Up the last bit, as slow as it can and still get there …
            let before = 0.02;
            let t1 = sec + (short - before) / v;
            parts.push((sec, Box::new(move |t| edge - short + v * t)));
            let k1 = (v / before) * 0.94;
            parts.push((t1, Box::new(move |t| edge - before * (k1 * t).cosh() + (v / k1) * (k1 * t).sinh())));
            let t2 = t1 + ((before * k1) / v).atanh() / k1;
            let v2 = (v * v - (k1 * before).powi(2)).sqrt();
            // … over it, and down on the other side.
            parts.push((t2, Box::new(move |t| edge + (v2 / STEEP) * (STEEP * t).sinh())));
            let t3 = t2 + ((HILL * STEEP) / v2).asinh() / STEEP;
            parts.push((t3, rest(CARDS + 1.0, edge + HILL, v2.hypot(STEEP * HILL), 2.6, 0.5)));
            return done(parts, CARDS + 1.0, slow, t3 + 0.14);
        }
        // Creeps on, and runs out over the last bit: `to` is where it comes to a stand.
        let run = |parts: &mut Vec<(f64, Way)>, to: f64| {
            parts.push((sec, Box::new(move |t| edge - short + v * t)));
            let t1 = sec + (to - LAST - edge + short) / v;
            let s = LAST / v;
            parts.push((t1, Box::new(move |t| to - LAST * (-t / s).exp())));
            (t1, s)
        };
        if ending == Ending::Back {
            let (t0, s) = run(&mut parts, edge + between((0.04, 0.05), 3));
            // What is left of the way then is less than a pixel or two.
            let stands = s * 2.2 + 0.14 * WAIT;
            let t1 = t0 + stands;
            let x1 = (parts[2].1)(stands);
            let v1 = v * (-stands / s).exp();
            let k = STEEP;
            // The rest of its speed against the slope, which wins.
            let lean = ((v1 / k) * 1.6).max(0.012);
            let falls = move |t: f64| x1 + lean - lean * (k * t).cosh() + (v1 / k) * (k * t).sinh();
            let mut t2 = 0.0;
            while falls(t2) > edge - HILL {
                t2 += 1.0 / 240.0;
            }
            let (x2, v2) = (falls(t2), -lean * k * (k * t2).sinh() + v1 * (k * t2).cosh());
            parts.push((t1, Box::new(falls)));
            parts.push((t1 + t2, rest(CARDS, x2, v2, 2.6, 0.5)));
            return done(parts, CARDS, slow, t1 + t2 + 0.14);
        }
        let over = roll[3] < 0.5;
        let (t1, s) = run(&mut parts, edge + if over { 0.045 } else { -0.04 });
        done(parts, if over { CARDS + 1.0 } else { CARDS }, slow, t1 + s * 2.6 + 0.5 * WAIT)
    }

    /// The two of a battle: they begin together and slow down together, and then each has an ending of
    /// its own, so one stops a moment before the other. The later one stops `sec` after the beginning.
    pub fn pair(sec: f64, rnd: &mut dyn FnMut() -> f64) -> [Spin; 2] {
        /// Seconds between the two, at least.
        const APART: f64 = 0.2;
        loop {
            let endings = [draw(rnd), draw(rnd)];
            if endings[0] == endings[1] {
                continue;
            }
            let rolls: [[f64; 6]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| rnd()));
            // (Made twice from the same numbers: the ending says how long the way in may be.)
            let rests = [0, 1].map(|i| {
                let s = Spin::new(endings[i], None, &rolls[i]);
                s.stop - s.edge
            });
            if (rests[0] - rests[1]).abs() < APART {
                continue;
            }
            let way = sec - rests[0].max(rests[1]);
            return [0, 1].map(|i| Spin::new(endings[i], Some(way), &rolls[i]));
        }
    }
}
