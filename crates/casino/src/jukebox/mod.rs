//! Video poker as a jukebox: the hands are the song titles, held cards stay up, lights bubble through
//! the glass. Which cards come is decided elsewhere.

mod draw;
mod layout;
mod window;

use aim_ui::prelude::*;

pub use self::window::Window;
use crate::bits::{Burst, UP};
use crate::book::tables;
use crate::scene::{Base, Level, Scene};
use crate::spring::{Spring, clamp01};
use crate::wire::Card;

/// Cards before us.
const FIVE: usize = 5;

struct Slot {
    /// None: only its back was ever there.
    card: Option<Card>,
    held: bool,
    /// Part of the hand that won.
    lit: bool,
    out: bool,
    /// -1 is down in the slot, 0 is there.
    y: Spring,
    flip: f32,
    key: Spring,
}

struct Bubble {
    /// Half a tube's way, from its foot to the top.
    k: f32,
    v: f32,
    r: f32,
    tube: usize,
    left: bool,
    w: f32,
}

struct Won {
    t: f32,
    to: i64,
    now: i64,
    big: bool,
    s: Spring,
}

pub struct Jukebox {
    base: Base<Jukebox>,
    /// What each hand is called and brings, the best first.
    hands: Vec<(&'static str, String)>,
    slots: [Slot; FIVE],
    /// The keys do something now.
    live: bool,
    /// The hand that counts now.
    hit: Option<usize>,
    hit_s: Spring,
    party: bool,
    bubbles: Vec<Bubble>,
    won: Option<Won>,
    /// All five are there, and it is somebody's turn.
    ready: bool,
}

impl Jukebox {
    pub fn new() -> Jukebox {
        let mut base = Base::default();
        let hands = &tables().hands;
        let hands =
            hands.iter().filter(|h| h.pays > 0).map(|h| (h.name.as_str(), (h.pays / 100).to_string())).collect();
        let bubbles = (0..46)
            .map(|i| Bubble {
                k: base.bits.rnd(0.0, 1.0),
                v: base.bits.rnd(0.05, 0.13),
                r: base.bits.rnd(2.4, 6.4),
                tube: i % 2,
                left: i % 4 < 2,
                w: base.bits.rnd(0.0, 6.3),
            })
            .collect();
        let slot = || Slot {
            card: None,
            held: false,
            lit: false,
            out: false,
            y: Spring::new(0.0, 4.2, 0.5),
            flip: 0.0,
            key: Spring::new(0.0, 6.0, 0.4),
        };
        Jukebox {
            base,
            hands,
            slots: std::array::from_fn(|_| slot()),
            live: false,
            hit: None,
            hit_s: Spring::new(0.0, 5.0, 0.4),
            party: false,
            bubbles,
            won: None,
            ready: false,
        }
    }

    /// Down with the old one, up with the new one.
    fn swap(&mut self, i: usize, card: Card, wait: f32) {
        self.base.later(wait, move |j| j.slots[i].y.to = -1.1);
        self.base.later(wait + 0.16, move |j| {
            let s = &mut j.slots[i];
            (s.card, s.flip, s.lit, s.out) = (Some(card), 0.0, false, false);
            s.y.snap(-1.1);
            s.y.to = 0.0;
            j.base.cue_at("card", i as f32);
        });
    }

    fn deal(&mut self, cards: &[Card]) {
        (self.won, self.hit, self.party, self.live) = (None, None, false, false);
        for (i, card) in cards.iter().enumerate().take(FIVE) {
            self.hold(i, false);
            self.swap(i, *card, i as f32 * 0.085);
        }
    }

    /// Straight to how it stood, for a round that was open already.
    fn lay(&mut self, cards: &[Card]) {
        for (s, card) in self.slots.iter_mut().zip(cards) {
            (s.card, s.flip) = (Some(*card), 1.0);
        }
        self.live = true;
    }

    fn hold(&mut self, i: usize, held: bool) {
        let s = &mut self.slots[i];
        s.held = held;
        s.key.to = f32::from(u8::from(held));
    }

    fn toggle(&mut self, i: usize) {
        let held = !self.slots[i].held;
        self.hold(i, held);
        let s = &mut self.slots[i];
        s.key.kick(6.0);
        s.y.to = if held { 0.1 } else { 0.0 };
        s.y.kick(if held { 1.4 } else { -0.6 });
        self.base.cue_at(if held { "hold" } else { "let-go" }, i as f32);
    }

    fn held(&self) -> impl Iterator<Item = usize> {
        self.slots.iter().enumerate().filter(|(_, s)| s.held).map(|(i, _)| i)
    }

    /// This hand is there.
    fn mark(&mut self, hand: usize) {
        self.hit = Some(hand);
        (self.hit_s.x, self.hit_s.to) = (0.0, 1.0);
        self.hit_s.kick(4.0);
        self.base.cue_at("strip", 8.0 - hand as f32);
    }

    /// Those not held go. Returns how long it takes until the last one is there.
    fn draw_new(&mut self, cards: &[Card], held: &[usize]) -> f32 {
        self.live = false;
        let mut n = 0.0;
        for (i, card) in cards.iter().enumerate().take(FIVE) {
            self.hold(i, held.contains(&i));
            if !held.contains(&i) {
                self.swap(i, *card, n * 0.11);
                n += 1.0;
            }
        }
        if n > 0.0 { 0.55 + n * 0.11 } else { 0.2 }
    }

    /// The cards that make the hand, brighter than the others.
    fn show(&mut self, cards: &[usize]) {
        for i in 0..FIVE {
            let on = cards.contains(&i);
            self.base.later(i as f32 * 0.06, move |j| {
                j.hold(i, false);
                let s = &mut j.slots[i];
                (s.lit, s.out) = (on, !on);
                s.y.to = if on { 0.06 } else { 0.0 };
                if on {
                    s.y.kick(2.0);
                }
            });
        }
    }

    /// No more than was bet: said, not celebrated.
    fn back(&mut self, hand: usize, cards: &[usize], got: i64) {
        self.mark(hand);
        self.show(cards);
        self.base.cue("back");
        self.base.paid += got;
    }

    fn lose(&mut self) {
        self.hit = None;
        self.show(&[]);
        self.base.cue("nothing");
    }

    fn win(&mut self, hand: usize, cards: &[usize], got: i64, step: u8) {
        self.mark(hand);
        self.party = true;
        self.won = Some(Won { t: 0.0, to: got, now: 0, big: step > 2, s: Spring::on(0.0, 1.0, 4.0, 0.4) });
        self.base.shove(0.0, 60.0);
        self.base.punch(20.0);
        // After the note of the hand.
        self.base.later(0.2, move |j| j.base.cue_at("win", f32::from(step)));
        self.show(cards);
        self.base.bits.burst(Burst {
            n: 60.0,
            x: 720.0,
            y: 330.0,
            spread: 300.0,
            speed: (200.0, 680.0),
            angle: UP,
            cone: 1.4,
            colors: &[0xFF5A34, 0xFF8F3C, 0xFFC71F, 0xFF9A4A, 0xF0567A, 0xFFF1C4],
            size: (4.0, 10.0),
            life: (0.8, 1.6),
            g: 640.0,
            drag: 1.0,
            ..Burst::default()
        });
    }
}

impl Scene for Jukebox {
    fn base(&mut self) -> &mut Base<Jukebox> {
        &mut self.base
    }

    fn now(&self) -> &Base<Jukebox> {
        &self.base
    }

    fn moved(&mut self, dt: f32) {
        self.hit_s.step(dt);
        for s in &mut self.slots {
            s.y.step(dt);
            s.key.step(dt);
            if s.card.is_some() && s.y.x > -0.45 && s.y.to >= 0.0 {
                s.flip = (s.flip + dt / 0.2).min(1.0);
            }
        }
        if self.base.level != Level::Off {
            let fast = if self.party { 3.2 } else { 1.0 };
            for b in &mut self.bubbles {
                b.k += b.v * dt * fast;
                if b.k > 0.5 {
                    b.k -= 0.5;
                }
            }
        }
        if let Some(w) = &mut self.won {
            w.t += dt;
            w.s.step(dt);
            let v = (w.to as f32 * clamp01((w.t - 0.1) / 0.8).powf(1.6)).round() as i64;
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
