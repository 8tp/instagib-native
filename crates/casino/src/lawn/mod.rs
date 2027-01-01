//! The Minefield: a lawn with things buried in it. Lift a piece of turf: a battery or a gear pays, a
//! sleeping mine wakes up. Where they lie is known to the server alone until it is over.

mod draw;
mod layout;
mod window;

use aim_ui::prelude::*;

use self::layout::{N, PEEK, middle};
pub use self::window::Window;
use crate::bits::{Burst, UP};
use crate::scene::{Base, Scene};
use crate::spring::{Spring, clamp01};

const TILES: usize = N * N;

#[derive(Clone, Copy)]
struct Piece {
    open: bool,
    mine: bool,
    /// It was there and never went off.
    asleep: bool,
    /// Since it was lifted.
    t: f32,
    s: Spring,
}

const TURF: Piece = Piece { open: false, mine: false, asleep: false, t: 0.0, s: Spring::new(0.0, 4.2, 0.34) };

struct Taken {
    t: f32,
    to: i64,
    now: i64,
    big: bool,
    s: Spring,
}

pub struct Lawn {
    base: Base<Lawn>,
    pieces: [Piece; TILES],
    bet: i64,
    /// What it pays now, after the next one, and after the first, in hundredths of the bet.
    now: i64,
    next: i64,
    first: i64,
    /// The mine went off: nothing is left to take.
    over: bool,
    /// The piece somebody is about to lift.
    hover: Option<usize>,
    lift: [Spring; TILES],
    sign: Spring,
    peek: Spring,
    look: Spring,
    boom: Option<(Vec2, f32)>,
    taken: Option<Taken>,
}

impl Lawn {
    pub fn new() -> Lawn {
        Lawn {
            base: Base::default(),
            pieces: [TURF; TILES],
            bet: 0,
            now: 100,
            next: 0,
            first: 0,
            over: false,
            hover: None,
            lift: [Spring::new(0.0, 6.0, 0.5); TILES],
            sign: Spring::new(0.0, 4.4, 0.3),
            peek: Spring::new(0.0, 3.0, 0.34),
            look: Spring::new(0.0, 2.6, 0.7),
            boom: None,
            taken: None,
        }
    }

    /// A lawn nobody has touched.
    fn begin(&mut self, bet: i64, next: i64) {
        (self.bet, self.now, self.next, self.first) = (bet, 100, next, next);
        (self.boom, self.taken, self.over) = (None, None, false);
        self.pieces = [TURF; TILES];
    }

    /// Straight to how it stood, for a round that was open already.
    fn lay(&mut self, open: &[usize], now: i64, next: i64) {
        for &i in open {
            if let Some(p) = self.pieces.get_mut(i) {
                (p.open, p.t) = (true, 9.0);
                p.s.snap(1.0);
            }
        }
        if !open.is_empty() {
            self.now = now;
        }
        self.next = next;
    }

    fn soil(&mut self, at: Vec2, n: f32) {
        self.base.bits.burst(Burst {
            n,
            x: at.x,
            y: at.y - 10.0,
            spread: 22.0,
            speed: (160.0, 430.0),
            angle: UP,
            cone: 0.95,
            art: &["clod-0", "clod-1"],
            size: (0.5, 1.05),
            life: (0.5, 0.9),
            g: 1350.0,
            floor: at.y + 34.0,
            ..Burst::default()
        });
    }

    /// The turf goes up. False: there is no such piece.
    fn open(&mut self, i: usize, mine: bool) -> bool {
        let Some(p) = self.pieces.get_mut(i) else { return false };
        (p.open, p.mine, p.t) = (true, mine, 0.0);
        (p.s.to, p.s.v) = (1.0, 4.0);
        self.base.cue("dig");
        true
    }

    /// Where they lay all the time, still asleep.
    fn show_others(&mut self, laid: Vec<usize>, from: f32) {
        for (k, i) in laid.into_iter().enumerate() {
            self.base.later(from + k as f32 * 0.07, move |l| {
                if let Some(p) = l.pieces.get_mut(i) {
                    (p.open, p.mine, p.asleep, p.t, p.s.to) = (true, true, true, 0.0, 1.0);
                    l.base.cue_at("pop", k as f32);
                }
            });
        }
    }

    fn dig(&mut self, i: usize, now: i64, next: i64) {
        if !self.open(i, false) {
            return;
        }
        let at = middle(i);
        self.base.later(0.09, move |l| {
            l.soil(at, 9.0);
            l.base.shove(0.0, 22.0);
        });
        self.base.later(0.17, move |l| {
            (l.now, l.next) = (now, next);
            l.sign.kick(9.0);
            l.peek.kick(-90.0);
            l.look.to = (at.x - PEEK.x) / 500.0;
            let open = l.pieces.iter().filter(|p| p.open).count();
            l.base.cue_at("found", open as f32);
            l.base.bits.burst(Burst {
                n: 10.0,
                x: at.x,
                y: at.y - 14.0,
                speed: (90.0, 260.0),
                colors: &[0xFFF1C4, 0xFFC71F],
                size: (2.0, 4.6),
                life: (0.25, 0.6),
                drag: 3.0,
                glow: 4.0,
                ..Burst::default()
            });
        });
    }

    fn bang(&mut self, i: usize, others: Vec<usize>) {
        if self.open(i, true) {
            let at = middle(i);
            self.base.later(0.1, move |l| {
                l.soil(at, 9.0);
                l.base.cue("eye");
            });
            // It looks at you for a moment, and then.
            self.base.later(0.52, move |l| l.goes_off(at - vec2(0.0, 12.0)));
        }
        self.show_others(others, 0.8);
        self.base.later(1.25, |l| l.peek.to = 0.0);
    }

    fn goes_off(&mut self, at: Vec2) {
        self.base.hold(0.06);
        (self.boom, self.over, self.next) = (Some((at, 0.0)), true, self.first);
        self.sign.kick(16.0);
        self.base.cue("boom");
        self.base.shove(60.0, 170.0);
        self.base.punch(24.0);
        self.soil(at, 34.0);
        self.base.bits.burst(Burst {
            n: 34.0,
            x: at.x,
            y: at.y,
            spread: 20.0,
            speed: (120.0, 560.0),
            colors: &[0xFFF1C4, 0xFFC71F, 0xFF7A3C, 0xE5402C],
            size: (4.0, 11.0),
            life: (0.25, 0.7),
            drag: 2.6,
            glow: 3.2,
            ..Burst::default()
        });
        self.base.bits.burst(Burst {
            n: 16.0,
            x: at.x,
            y: at.y,
            spread: 26.0,
            speed: (30.0, 150.0),
            angle: UP,
            cone: 1.5,
            colors: &[0x6A5470, 0x4C3A56, 0x87708B],
            size: (16.0, 34.0),
            life: (0.7, 1.4),
            g: -90.0,
            drag: 1.4,
            ..Burst::default()
        });
        for (j, s) in self.lift.iter_mut().enumerate() {
            s.kick(1500.0 / ((middle(j) - at).length() + 60.0));
        }
        self.peek.to = 60.0;
    }

    /// `step`: how big it is, 0 for nothing won.
    fn take(&mut self, got: i64, laid: Vec<usize>, step: u8) {
        self.show_others(laid, 0.35);
        self.next = 0;
        self.taken = Some(Taken { t: 0.0, to: got, now: 0, big: step > 2, s: Spring::on(0.0, 1.0, 4.0, 0.4) });
        self.peek.kick(-260.0);
        self.base.punch(14.0);
        if step > 0 {
            self.base.cue_at("win", f32::from(step));
        }
    }
}

impl Scene for Lawn {
    fn base(&mut self) -> &mut Base<Lawn> {
        &mut self.base
    }

    fn now(&self) -> &Base<Lawn> {
        &self.base
    }

    fn moved(&mut self, dt: f32) {
        for (i, s) in self.lift.iter_mut().enumerate() {
            s.to = if self.hover == Some(i) && !self.pieces[i].open { 9.0 } else { 0.0 };
            s.step(dt);
        }
        for p in self.pieces.iter_mut().filter(|p| p.open) {
            p.t += dt;
            if p.t > 0.1 {
                p.s.step(dt);
            }
        }
        for s in [&mut self.sign, &mut self.peek, &mut self.look] {
            s.step(dt);
        }
        if let Some((_, t)) = &mut self.boom {
            *t += dt;
        }
        if let Some(w) = &mut self.taken {
            w.t += dt;
            w.s.step(dt);
            let v = (w.to as f64 * f64::from(clamp01((w.t - 0.1) / 0.6))).round() as i64;
            if v != w.now {
                self.base.paid += v - w.now;
                w.now = v;
                self.base.cue("tick");
                if v == w.to && w.big {
                    self.base.cue("final");
                }
            }
        }
    }

    fn draw(&self, g: &mut Painter) {
        self.paint(g);
    }
}

#[cfg(test)]
impl Lawn {
    fn shows(&self, v: &crate::wire::View) {
        let some = |f: fn(&Piece) -> bool| -> Vec<usize> {
            self.pieces.iter().enumerate().filter(|(_, p)| f(p)).map(|(i, _)| i).collect()
        };
        let mut open = v.open.clone().unwrap();
        let laid = v.laid.clone().unwrap_or_default();
        open.extend(laid.iter().filter(|i| !v.open.as_ref().unwrap().contains(i)));
        open.sort_unstable();
        assert_eq!((some(|p| p.open), some(|p| p.mine)), (open, laid));
        if let (None, Some(next)) = (&v.laid, v.next) {
            assert_eq!(self.next, next);
            assert!(v.now == Some(0) || v.now == Some(self.now));
        }
    }
}
