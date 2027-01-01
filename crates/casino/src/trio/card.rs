//! A big win or the jackpot on Popcorn and Overcharge: letters fall in front of the reels, and the
//! coins are counted under them.

use aim_ui::prelude::*;

use super::Trio;
use super::layout::GLASS;
use crate::pen::{Pen, Put, big_letter, hex};
use crate::scene::{Base, Scene};
use crate::spring::{clamp01, ease, lerp};
use crate::tally::Tally;

const FALL: f32 = 0.11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Big,
    Jackpot,
}

struct Form {
    /// When all letters are there.
    all: f32,
    dur: f32,
    size: f32,
    y: f32,
    words: &'static str,
    step: f32,
    s: f32,
}

const BIG: Form = Form { all: 1.02, dur: 1.35, size: 84.0, y: 474.0, words: "BIG WIN", step: 92.0, s: 0.98 };
const JACKPOT: Form = Form { all: 1.1, dur: 2.65, size: 100.0, y: 480.0, words: "JACKPOT!", step: 106.0, s: 1.04 };

impl Kind {
    fn form(self) -> &'static Form {
        match self {
            Kind::Big => &BIG,
            Kind::Jackpot => &JACKPOT,
        }
    }
}

struct Letter {
    pic: &'static str,
    at: Vec2,
    rot: f32,
    when: f32,
    hit: bool,
}

#[derive(Default)]
pub struct Card {
    is: Option<(Kind, f32)>,
    letters: Vec<Letter>,
    tally: Tally,
    beat: f32,
}

impl Card {
    pub fn up(&self) -> bool {
        self.is.is_some()
    }

    /// Nothing of the reels is left to see.
    pub fn full(&self) -> bool {
        self.is.is_some_and(|(_, t)| t > 0.2)
    }

    pub fn clear(&mut self) {
        self.is = None;
        self.letters.clear();
        self.tally.clear();
    }

    pub fn show(&mut self, base: &mut Base<Trio>, kind: Kind, coins: i64) {
        self.clear();
        self.is = Some((kind, 0.0));
        self.beat = 0.0;
        base.cue("whoosh");
        let form = kind.form();
        let half = (form.words.len() - 1) as f32 / 2.0;
        for (i, c) in form.words.chars().enumerate().filter(|(_, c)| *c != ' ') {
            let k = i as f32 - half;
            let at = vec2(722.0 + k * form.step, 316.0 + k * k * 3.4);
            let when = 0.36 + i as f32 * 0.075;
            self.letters.push(Letter { pic: big_letter(c), at, rot: k * 0.05, when, hit: false });
        }
        base.later(form.all, move |m| {
            m.card.tally.begin(coins);
            m.party(1.0, None);
        });
    }

    /// Some: it has been counted just now.
    pub fn step(&mut self, dt: f32, m: &mut Trio) -> Option<Kind> {
        let (kind, t) = self.is.as_mut()?;
        *t += dt;
        let (kind, t) = (*kind, *t);
        for (i, l) in self.letters.iter_mut().enumerate().filter(|(_, l)| !l.hit && t >= l.when + FALL) {
            l.hit = true;
            m.base().cue_at("slam", i as f32);
            m.base().shove((l.at.x - 720.0) * 0.05, 58.0);
            m.base().punch(9.0);
            m.party(0.12, Some(l.at + vec2(0.0, 50.0)));
        }
        self.tally.step(dt);
        let Some(now) = self.tally.count(dt, kind.form().dur) else {
            if self.tally.done() {
                self.beat += dt;
                if self.beat >= 0.42 {
                    self.beat -= 0.42;
                    m.party(0.05, None);
                }
            }
            return None;
        };
        m.base().paid += now.more;
        if !now.end {
            return None;
        }
        self.tally.finish();
        m.base().cue("final");
        m.base().punch(34.0);
        m.base().shove(0.0, 90.0);
        m.party(1.4, None);
        Some(kind)
    }

    /// Inside the frame: the light behind the letters.
    pub fn behind(&self, g: &mut Painter, [night, ray, warm]: [u32; 3]) {
        let Some((_, t)) = self.is else { return };
        let r = 20.0 + 360.0 * ease::out(clamp01(t / 0.2));
        let middle = GLASS.center();
        let round = rect(middle.x - r, middle.y - r, 2.0 * r, 2.0 * r);
        g.clipped(round, Corners::round(r), |g| {
            g.fill(GLASS, hex(night));
            g.rays((720.0, 400.0), 14, 480.0, t * 0.24, hex(ray));
            g.shine(warm, 720.0, 360.0, 400.0 * (1.0 + (t * 7.5).sin() * 0.04), 0.75);
        });
    }

    pub fn draw(&self, g: &mut Painter) {
        let Some((kind, t)) = self.is else { return };
        for l in &self.letters {
            let q = clamp01((t - l.when) / FALL);
            if q <= 0.0 {
                continue;
            }
            let e = ease::cube(q);
            let since = (t - l.when - FALL).max(0.0);
            let squash = if q < 1.0 { 0.0 } else { (-since * 11.0).exp() * (since * 34.0).cos() * 0.16 };
            let jig = if self.tally.done() { (t * 7.5 - l.at.x * 0.008).sin() * 4.0 } else { 0.0 };
            let how = Put {
                s: kind.form().s * lerp(2.3, 1.0, e),
                sx: 1.0 + squash,
                sy: 1.0 - squash,
                rot: l.rot + (1.0 - e) * 0.3,
                a: clamp01(q * 2.4),
                ..Put::default()
            };
            g.put_as(l.pic, l.at.x, l.at.y + jig, how);
        }
    }

    /// Over everything that flies.
    pub fn draw_amount(&self, g: &mut Painter) {
        if let Some((kind, _)) = self.is {
            self.tally.draw(g, "+", 720.0, kind.form().y, kind.form().size);
        }
    }
}
