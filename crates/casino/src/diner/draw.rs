//! What is to be seen on the counter.

use std::f32::consts::{PI, TAU};

use aim_ui::prelude::*;
use ig_items::count;

use super::layout::{CAPS, COUNTER, DEALER, SHOE};
use super::{COOK, Diner, FLY, HandNo, Pose, Stamp, WON, Won};
use crate::cards::{self, Lie};
use crate::pen::{BIG, Pen, Put, hex, letters, rgba};
use crate::spring::{clamp01, ease, lerp};

/// How large a card is here.
const SIZE: f32 = 0.82;
const INK: u32 = 0x241630;
/// A shadow on the counter.
const SHADE: u32 = 0x102C3A;

impl Diner {
    pub(super) fn paint(&self, g: &mut Painter) {
        self.cook(g);
        g.put("diner-front", 720.0, 405.0);
        // Light from the hatch on the counter, and the cook's shadow.
        let edge = [(-480.0, 1.0), (480.0, 1.0), (494.0, 60.0), (-494.0, 60.0)];
        let dusk = Stops::two(rgba(0x14283C, 0.42), rgba(0x14283C, 0.0));
        let fill = Fill::Linear { from: vec2(0.0, 0.0), to: vec2(0.0, 1.0), stops: dusk };
        g.path(&Path::polygon(edge.map(|(x, y)| vec2(x, y))), vec2(720.0, COUNTER), Ink::Fill, fill);
        for (name, x, y, s, r) in [
            ("sauces", 344.0, 452.0, 0.92, 52.0),
            ("shake", 440.0, 470.0, 0.86, 30.0),
            ("napkins", SHOE.x, SHOE.y, 1.02, 82.0),
        ] {
            g.oval(x + 14.0, y + 1.0, (r, r * 0.24), 0.0, rgba(SHADE, 0.36));
            g.put_as(name, x, y, Put { s, ..Put::default() });
        }
        self.bet(g);
        self.cards(g);
        for hand in 0..3 {
            self.slip(g, hand);
        }
        for stamp in &self.stamps {
            self.stamped(g, stamp);
        }
        self.base.bits.draw(g);
        if let Some(won) = &self.won {
            self.sum(g, won);
        }
    }

    /// He stands between the wall and the counter.
    fn cook(&self, g: &mut Painter) {
        let r = rect(DEALER.x - 130.0, 140.0, 310.0, 256.0);
        let center = vec2((DEALER.x + 26.0 - r.x) / r.w, (290.0 - r.y) / r.h);
        let stops = Stops::new(&[(20.0 / 150.0, rgba(0x501428, 0.55)), (1.0, rgba(0x501428, 0.0))]);
        g.fill(r, Fill::Radial { center, radius: 150.0 / r.w, stops });
        let breath = (self.base.t * 1.7).sin() * 1.6;
        let name = match self.pose.0 {
            Pose::Idle => "dealer-idle",
            Pose::Deal => "dealer-deal",
            Pose::Win => "dealer-win",
            Pose::Happy => "dealer-happy",
        };
        let how = Put { rot: self.nod.x * 0.0022, ..Put::default() };
        g.put_as(name, DEALER.x, 210.0 + breath + self.nod.x * 0.4, how);
    }

    fn cards(&self, g: &mut Painter) {
        let t = self.base.t;
        for c in &self.cards {
            let Some(at) = c.at else { continue };
            let e = ease::out3(clamp01(c.t / FLY));
            let gone = c.off.map_or(0.0, |t| ease::square(clamp01(t / 0.28)));
            let yours = c.hand != COOK;
            let wins = self.won.is_some() && yours && self.stamps.iter().all(|k| k.hand != c.hand || k.word == WON);
            let glow = match () {
                () if wins => 0.55 + 0.45 * (t * 9.0).sin(),
                () if self.two && yours && c.hand == self.turn && c.off.is_none() => 0.85,
                () => 0.0,
            };
            let how = Lie {
                s: SIZE * if yours { 1.0 } else { 0.94 },
                rot: lerp(-1.5, c.rot, e),
                flip: c.flip,
                high: ((c.t / FLY).min(1.0) * PI).sin() * 42.0,
                glow,
            };
            let (x, y) = (lerp(SHOE.x - 30.0, at.x, e) - gone * 260.0, lerp(SHOE.y - 46.0, at.y, e));
            g.faded(1.0 - gone, |g| cards::draw(g, c.card, x, y, how));
        }
    }

    /// Where the slip with a hand's count lies.
    fn slip_at(&self, hand: HandNo) -> Vec2 {
        let n = self.count(hand);
        let two = self.two && hand != COOK;
        let left = (n as f32 - 1.0) / 2.0 * self.gap(hand, n) + if two { 88.0 } else { 96.0 };
        self.middle(hand) - vec2(left, if two { 14.0 } else { 0.0 })
    }

    /// From the cook's pad.
    fn slip(&self, g: &mut Painter, hand: HandNo) {
        const HALF: f32 = 31.0;
        let (words, s) = &self.slips[hand];
        if s.x < 0.02 {
            return;
        }
        let at = self.slip_at(hand);
        let rot = -0.07 + if hand == COOK { 0.0 } else { 0.03 };
        thread_local! {
            /// Torn off at its lower edge.
            static PAPER: Path = {
                let teeth = (0..6).map(|k| {
                    let down = if k % 2 == 1 { -5.0 } else { 1.0 };
                    vec2(HALF - (k as f32 + 0.5) * 2.0 * HALF / 6.0, HALF + down)
                });
                let top = [vec2(-HALF, -HALF), vec2(HALF, -HALF), vec2(HALF, HALF - 5.0)];
                Path::polygon(top.into_iter().chain(teeth).chain([vec2(-HALF, HALF - 5.0)]))
            };
        }
        g.at(at.x, at.y, rot, (s.x, s.x), |g| {
            g.fill(rect(4.0 - HALF, 6.0 - HALF, 2.0 * HALF, 2.0 * HALF), rgba(SHADE, 0.34));
            PAPER.with(|p| g.path(p, Vec2::ZERO, Ink::Fill, hex(0xFFF3D6)));
            g.fill(rect(-HALF, -HALF, 2.0 * HALF, 9.0), hex(0xE5402C));
            let size = [37.0, 37.0, 37.0, 30.0, 27.0, 22.0][words.len().min(5)];
            g.label(words, letters(size), 0.0, 8.0, hex(INK));
        });
    }

    fn bet(&self, g: &mut Painter) {
        if self.one == 0 {
            return;
        }
        let text = self.one.to_string();
        let mut pile = |from: Vec2, r: f32, n: i64| {
            for j in 0..n {
                for i in 0..3 {
                    let i = i as f32;
                    let falls = if j == n - 1 { self.drop.x.min(0.0) * (1.0 + i * 0.5) } else { 0.0 };
                    let (x, y) = (from.x + j as f32 * r * 2.2, from.y - i * r / 3.0 + falls);
                    if i == 0.0 {
                        g.oval(x + 7.0, y + r * 0.4, (r * 1.15, r * 0.48), 0.0, rgba(SHADE, 0.36));
                    }
                    cap(g, x, y, r, if i == 2.0 { &text } else { "" });
                }
            }
        };
        let many = |hand: HandNo| (self.bets[hand] as f32 / self.one as f32).round() as i64;
        if !self.two {
            return pile(CAPS, 27.0, many(1));
        }
        for hand in [1, 2] {
            let (n, at) = (many(hand), self.slip_at(hand));
            pile(at + vec2((n - 1) as f32 * -22.0, 62.0), 20.0, n);
        }
    }

    /// Across the cards: how this hand ended.
    fn stamped(&self, g: &mut Painter, stamp: &Stamp) {
        let at = self.middle(stamp.hand);
        let style = TextStyle { size: 40.0, ..BIG };
        let (paper, ink) = if stamp.word == WON { (0xFFC71F, INK) } else { (0xFFF3D6, 0x5D3A52) };
        g.at(at.x, at.y + 30.0, -0.09, (stamp.s.x, stamp.s.x), |g| {
            let w = g.measure(stamp.word, style) / 2.0 + 18.0;
            g.slab(rect(-w, -20.0, w * 2.0, 52.0), 7.0, rgba(0x1B0C2A, 0.42));
            g.slab(rect(-w, -26.0, w * 2.0, 52.0), 7.0, hex(paper));
            g.label(stamp.word, style, 0.0, 2.0, hex(ink));
        });
    }

    fn sum(&self, g: &mut Painter, won: &Won) {
        let s = won.s.x;
        // Two hands take more room, and say themselves how they ended.
        let x = if self.two { 1056.0 } else { 1000.0 };
        if !self.two {
            let style = TextStyle { size: 58.0, ..BIG };
            g.at(x, 524.0, -0.035, (s, s), |g| {
                let w = g.measure(won.word, style) / 2.0 + 34.0;
                for (down, high, color) in
                    [(9.0, 76.0, rgba(0x1B0C2A, 0.4)), (5.0, 76.0, hex(0xB5341F)), (0.0, 74.0, hex(0xFF4D2E))]
                {
                    g.slab(rect(-w, down - 36.0, w * 2.0, high), 10.0, color);
                }
                g.label(won.word, style, 0.0, 3.0, hex(0xFFF3D6));
            });
        }
        g.shine(0xFFD48A, x, 612.0, 170.0 * s, 0.4);
        g.figures(&format!("+{}", count(won.now.max(1) as u64)), x, 613.0, 70.0 * s, &[]);
    }
}

/// A bottle cap that lies there with this on it.
pub fn cap(g: &mut Painter, x: f32, y: f32, r: f32, text: &str) {
    const OWN: f32 = 27.0;
    thread_local! {
        static EDGE: Path = Path::polygon((0..84).map(|i| {
            let a = i as f32 / 84.0 * TAU;
            let q = OWN * (1.0 + 0.055 * (a * 21.0).cos());
            vec2(a.cos() * q, a.sin() * q * 0.72)
        }));
    }
    g.at(x, y, 0.0, (r / OWN, r / OWN), |g| {
        EDGE.with(|edge| {
            for (down, color) in [(7.0, 0xA85F00), (3.5, 0xD98A10), (0.0, 0xFFC71F)] {
                g.path(edge, vec2(0.0, down * OWN / r), Ink::Fill, hex(color));
            }
        });
    });
    g.oval(x, y - 0.5, (r * 0.68, r * 0.49), 0.0, hex(0xFFF3D6));
    if !text.is_empty() {
        let size = r * if text.len() > 2 { 0.66 } else { 0.8 };
        g.at(x, y, 0.0, (1.0, 0.76), |g| {
            g.label(text, letters(size), 0.0, 1.0, hex(INK));
        });
    }
}
