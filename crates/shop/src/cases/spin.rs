//! How a reel of cards turns: where it stands at any moment, worked out before it starts and then
//! only read. `src/screens/case/spin.ts`, number for number.
//!
//! Honest: a spin is made from random numbers and nothing else. It is never told what was won or
//! what is on the cards, so neither its length nor its ending can say anything about it. The
//! endings share their way in: at the edge between two cards, nearly still, it may go on or not,
//! and the motion up to there is the same.
//!
//! Unit: cards. `at(t)` = 7 means that card 7 is exactly at the mark, 7.5 that the edge between 7
//! and 8 is.

use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    /// Stops dead somewhere on a card.
    Dead,
    /// Creeps to an edge and stays there, a hair before or behind it.
    Stays,
    /// Creeps to a hair before an edge, hangs there, tips over.
    Over,
    /// Rolls a hair over an edge, hangs there, falls back.
    Back,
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

/// How fast: opened alone, and from the third in a row.
pub struct Pace {
    /// On the way in, which takes this long.
    cards: f64,
    sec: (f64, f64),
    /// Cards a second it still has when it stops dead.
    dead: f64,
    /// Cards a second up to the edge, from this far before it.
    creep: (f64, f64),
    short: (f64, f64),
    /// The breath, of a whole one.
    wait: f64,
    /// How steep it is on both sides of the edge.
    hill: f64,
}

pub const ALONE: Pace =
    Pace { cards: 25.0, sec: (2.9, 3.25), dead: 1.5, creep: (0.15, 0.2), short: (0.085, 0.11), wait: 1.0, hill: 10.0 };
pub const FAST: Pace =
    Pace { cards: 8.0, sec: (0.78, 0.86), dead: 2.4, creep: (0.7, 0.7), short: (0.07, 0.07), wait: 0.35, hill: 16.0 };

/// So far from the edge it stops tipping and falls into its place.
const HILL: f64 = 0.2;

/// From when on, and where it is so long after that.
type Part = (f64, Box<dyn Fn(f64) -> f64>);

pub struct Spin {
    /// The card it ends on.
    pub land: i32,
    /// From here on every card counts: the last two or so.
    pub slow: f32,
    /// Nearly still. The breath begins.
    pub edge: f32,
    /// It has landed.
    pub stop: f32,
    parts: Vec<Part>,
}

/// Comes to rest at `c`, from `x` with speed `v`: a damped spring, solved exactly.
fn rest(c: f64, x: f64, v: f64, hz: f64, damp: f64) -> Box<dyn Fn(f64) -> f64> {
    let w = hz * TAU;
    let wd = w * (1.0 - damp * damp).sqrt();
    let a = x - c;
    let b = (v + damp * w * a) / wd;
    Box::new(move |t| c + (-damp * w * t).exp() * (a * (wd * t).cos() + b * (wd * t).sin()))
}

impl Spin {
    pub fn at(&self, t: f32) -> f32 {
        let t = f64::from(t);
        let (from, f) = self.parts.iter().rev().find(|(from, _)| t >= *from).unwrap_or(&self.parts[0]);
        f((t - from).max(0.0)) as f32
    }

    /// `ending`: for a test. Otherwise chance says it.
    pub fn new(pace: &Pace, ending: Option<Ending>, rnd: &mut dyn FnMut() -> f64) -> Spin {
        let ending = ending.unwrap_or_else(|| draw(rnd));
        let mut between = |(a, b): (f64, f64)| a + (b - a) * rnd();
        let sec = between(pace.sec);
        let cards = pace.cards;
        let mut parts: Vec<Part> = Vec::with_capacity(5);
        // The way in: fast, then slower and slower, until it creeps at `v`. Returns when there are
        // two cards left of it.
        let way = |parts: &mut Vec<Part>, to: f64, v: f64, power: f64| {
            let far = to - v * sec;
            let f = move |t: f64| v * t + far * (1.0 - (1.0 - t / sec).powf(power));
            let mut slow = sec;
            while slow > 0.0 && f(slow) > to - 2.0 {
                slow -= 0.01;
            }
            parts.push((0.0, Box::new(f)));
            slow
        };
        let done = |parts, land: f64, slow: f64, stop: f64| Spin {
            land: land as i32,
            slow: slow as f32,
            edge: sec as f32,
            stop: stop as f32,
            parts,
        };

        if ending == Ending::Dead {
            let to = cards + between((-0.28, 0.28));
            let slow = way(&mut parts, to, pace.dead, 2.6);
            parts.push((sec, rest(to, to, pace.dead, 4.5, 0.32)));
            return done(parts, cards, slow, sec);
        }

        let edge = cards + 0.5;
        let v = between(pace.creep);
        // So far before the edge the creeping begins.
        let short = between(pace.short);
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
            let k2 = pace.hill;
            parts.push((t2, Box::new(move |t| edge + (v2 / k2) * (k2 * t).sinh())));
            let t3 = t2 + ((HILL * k2) / v2).asinh() / k2;
            parts.push((t3, rest(cards + 1.0, edge + HILL, v2.hypot(k2 * HILL), 2.6, 0.5)));
            return done(parts, cards + 1.0, slow, t3 + 0.14);
        }
        // Creeps on, and runs out over the last bit: `to` is where it comes to a stand.
        const LAST: f64 = 0.035;
        let run = |parts: &mut Vec<Part>, to: f64| {
            parts.push((sec, Box::new(move |t| edge - short + v * t)));
            let t1 = sec + (to - LAST - edge + short) / v;
            let s = LAST / v;
            parts.push((t1, Box::new(move |t| to - LAST * (-t / s).exp())));
            (t1, s)
        };
        if ending == Ending::Back {
            let over = between((0.04, 0.05));
            let (t0, s) = run(&mut parts, edge + over);
            // What is left of the way then is less than a pixel or two.
            let stands = s * 2.2 + 0.14 * pace.wait;
            let t1 = t0 + stands;
            let x1 = (parts[2].1)(stands);
            let v1 = v * (-stands / s).exp();
            let k = pace.hill;
            // The rest of its speed against the slope, which wins.
            let lean = ((v1 / k) * 1.6).max(0.012);
            let falls = move |t: f64| x1 + lean - lean * (k * t).cosh() + (v1 / k) * (k * t).sinh();
            let mut t2 = 0.0;
            while falls(t2) > edge - HILL {
                t2 += 1.0 / 240.0;
            }
            let x2 = falls(t2);
            parts.push((t1, Box::new(falls)));
            let v2 = -lean * k * (k * t2).sinh() + v1 * (k * t2).cosh();
            parts.push((t1 + t2, rest(cards, x2, v2, 2.6, 0.5)));
            return done(parts, cards, slow, t1 + t2 + 0.14);
        }
        let over = between((0.0, 1.0)) < 0.5;
        let (t1, s) = run(&mut parts, edge + if over { 0.045 } else { -0.04 });
        done(parts, if over { cards + 1.0 } else { cards }, slow, t1 + s * 2.6 + 0.5 * pace.wait)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::spring::Dice;

    const AT: [f32; 9] = [0.0, 0.3, 0.9, 1.7, 2.8, 3.3, 3.8, 4.4, 5.5];

    /// What `makeSpin` of the web game answers to the same random numbers: where it lands, when it
    /// gets slow and stops, and where it is at the moments of `AT`.
    #[rustfmt::skip]
    const WEB: [(bool, Ending, i32, f32, f32, [f32; 9]); 8] = [
        (false, Ending::Dead, 25, 2.1685, 3.0085, [0.0, 5.38258, 13.79818, 20.81938, 24.81847, 25.1552, 25.15123, 25.1512, 25.1512]),
        (false, Ending::Over, 26, 1.7585, 4.11848, [0.0, 6.77245, 16.46175, 23.12122, 25.36443, 25.46695, 25.53327, 25.99121, 26.0]),
        (false, Ending::Back, 25, 1.7585, 4.60863, [0.0, 6.77245, 16.46175, 23.12122, 25.36443, 25.46695, 25.53751, 25.42208, 24.99997]),
        (false, Ending::Stays, 25, 1.7585, 4.06022, [0.0, 6.77245, 16.46175, 23.12122, 25.36443, 25.44944, 25.45929, 25.45997, 25.46]),
        (true, Ending::Dead, 8, 0.3948, 0.8048, [0.0, 5.09003, 8.17231, 8.15118, 8.1512, 8.1512, 8.1512, 8.1512, 8.1512]),
        (true, Ending::Over, 9, 0.3248, 1.27466, [0.0, 6.13538, 8.49195, 9.00095, 9.0, 9.0, 9.0, 9.0, 9.0]),
        (true, Ending::Back, 8, 0.3248, 1.46506, [0.0, 6.13538, 8.49664, 8.0125, 8.0, 8.0, 8.0, 8.0, 8.0]),
        (true, Ending::Stays, 8, 0.3248, 1.10266, [0.0, 6.13538, 8.45548, 8.46, 8.46, 8.46, 8.46, 8.46, 8.46]),
    ];

    #[test]
    fn it_turns_as_in_the_web_game() {
        for (fast, ending, land, slow, stop, at) in WEB {
            let mut numbers = [0.31, 0.77, 0.12, 0.58, 0.44, 0.9].into_iter().cycle();
            let s = Spin::new(if fast { &FAST } else { &ALONE }, Some(ending), &mut || numbers.next().unwrap());
            assert_eq!(s.land, land, "{ending:?}");
            assert!((s.slow - slow).abs() < 0.011 && (s.stop - stop).abs() < 1e-3, "{ending:?} {} {}", s.slow, s.stop);
            for (t, want) in AT.into_iter().zip(at) {
                assert!((s.at(t) - want).abs() < 2e-3, "{ending:?} at {t}: {} and not {want}", s.at(t));
            }
        }
    }

    #[test]
    fn it_never_jumps_and_ends_on_its_card() {
        let mut dice = Dice::from(11);
        for i in 0..400 {
            let s = Spin::new(if i % 2 == 0 { &ALONE } else { &FAST }, None, &mut || dice.roll());
            let (mut was, mut t) = (s.at(0.0), 0.0);
            while t < s.stop + 1.0 {
                t += 1.0 / 240.0;
                let now = s.at(t);
                assert!((now - was).abs() < 0.16, "{i}: {was} to {now} at {t}");
                was = now;
            }
            assert_eq!(was.round() as i32, s.land, "{i}");
        }
    }
}
