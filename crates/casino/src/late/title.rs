//! What fills the whole screen: a big win, the jackpot, The End. Letters fall into place, then the
//! coins are counted on a torn ticket.

use std::f32::consts::FRAC_PI_2;

use aim_ui::prelude::*;

use super::LateShow;
use super::feature::Phase;
use super::layout::{GLASS, PIC};
use crate::bits::{Burst, UP};
use crate::fireworks::Fireworks;
use crate::pen::{BIG, Pen, Put, big_letter, hex, rgba};
use crate::scene::Base;
use crate::spring::{Spring, clamp01, ease, lerp};
use crate::tally::Tally;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Big,
    Jackpot,
    End,
    SoldOut,
}

struct Form {
    /// When all letters are there.
    all: f32,
    dur: f32,
    size: f32,
    y: f32,
}

impl Kind {
    fn form(self) -> Form {
        let (all, dur, size, y) = match self {
            Kind::Big => (0.98, 1.35, 86.0, 566.0),
            Kind::Jackpot => (1.1, 2.6, 104.0, 520.0),
            Kind::End => (1.25, 1.5, 104.0, 498.0),
            Kind::SoldOut => (1.35, 2.4, 112.0, 498.0),
        };
        Form { all, dur, size, y }
    }

    /// With the Sheriff on it.
    fn won(self) -> bool {
        matches!(self, Kind::Big | Kind::Jackpot)
    }
}

const CORN: [&str; 3] = ["crumb-0", "crumb-1", "crumb-2"];
/// A letter falls for so long.
const LETTER: f32 = 0.11;
/// Of each number before a film.
pub const BEAT: f32 = 0.62;

struct Letter {
    pic: &'static str,
    at: Vec2,
    rot: f32,
    s: f32,
    when: f32,
    hit: bool,
}

struct Word {
    text: &'static str,
    at: Vec2,
    step: f32,
    s: f32,
    tilt: f32,
    when: f32,
    bow: f32,
}

struct Up {
    kind: Kind,
    t: f32,
    /// The picture that grows until it is the screen, and where it is.
    from: Vec2,
    pic: String,
    /// More came back than was bet.
    loud: bool,
}

pub struct Title {
    is: Option<Up>,
    letters: Vec<Letter>,
    /// 1: below the edge of the screen.
    star: Spring,
    tally: Tally,
    rockets: Fireworks,
    beat: f32,
    /// Seconds since it goes.
    fade: Option<f32>,
}

impl Default for Title {
    fn default() -> Title {
        Title {
            is: None,
            letters: Vec::new(),
            star: Spring::new(1.0, 2.6, 0.52),
            tally: Tally::default(),
            rockets: Fireworks::default(),
            beat: 0.0,
            fade: None,
        }
    }
}

impl Title {
    pub fn up(&self) -> bool {
        self.is.is_some()
    }

    /// Nothing of the reels is left to see.
    pub fn full(&self) -> bool {
        self.is.as_ref().is_some_and(|i| i.t > 0.2)
    }

    pub fn counted(&self) -> bool {
        self.tally.done()
    }

    pub fn dances(&self) -> bool {
        self.counted() && self.is.as_ref().is_some_and(|i| i.loud)
    }

    pub fn clear(&mut self) {
        self.is = None;
        self.letters.clear();
        self.tally.clear();
        self.fade = None;
    }

    pub fn leave(&mut self) {
        self.fade = Some(0.0);
    }

    fn word(&mut self, w: Word) {
        let half = (w.text.len() - 1) as f32 / 2.0;
        for (i, c) in w.text.chars().enumerate().filter(|(_, c)| *c != ' ') {
            let k = i as f32 - half;
            self.letters.push(Letter {
                pic: big_letter(c),
                at: w.at + vec2(k * w.step, k * w.step * w.tilt.tan() + k * k * w.bow),
                rot: w.tilt + k * w.bow * 0.02,
                s: w.s,
                when: w.when + i as f32 * 0.075,
                hit: false,
            });
        }
    }
}

/// Popcorn from both sides.
pub fn corn(base: &mut Base<LateShow>, n: f32, delay: f32) {
    for s in [-1.0, 1.0] {
        base.bits.burst(Burst {
            n: n / 2.0,
            x: 720.0 + s * 470.0,
            y: 600.0,
            spread: 60.0,
            speed: (380.0, 1100.0),
            angle: -FRAC_PI_2 - s * 0.42,
            cone: 0.4,
            art: &CORN,
            size: (0.6, 1.3),
            grow: 0.9,
            life: (1.4, 2.3),
            g: 1250.0,
            drag: 0.35,
            delay,
            ..Burst::default()
        });
    }
}

pub fn spark(base: &mut Base<LateShow>, at: Vec2, n: f32) {
    base.bits.burst(Burst {
        n,
        x: at.x,
        y: at.y,
        spread: 60.0,
        speed: (90.0, 330.0),
        colors: &[0xFFF1C4, 0xFFC71F, 0xFF8A3C],
        size: (2.4, 5.0),
        life: (0.25, 0.6),
        drag: 3.0,
        glow: 4.0,
        ..Burst::default()
    });
}

// --- what it does on the machine

impl LateShow {
    /// `from`: the picture that grows, and where it is. `loud`: more came back than was bet.
    pub fn title_up(&mut self, kind: Kind, coins: i64, from: Option<(Vec2, String)>, loud: bool) {
        let title = &mut self.title;
        title.clear();
        let (from, pic) = from.unwrap_or_else(|| (vec2(720.0, 385.0), "pic-sheriff".into()));
        title.is = Some(Up { kind, t: 0.0, from, pic, loud });
        title.star.snap(1.0);
        title.beat = 0.0;
        if kind.won() {
            self.base.cue("whoosh");
            self.base.later(0.2, |m| {
                (m.title.star.to, m.title.star.v) = (0.0, -2.4);
                m.cheer(1.0);
                m.base.cue("hero");
            });
        } else {
            self.base.cue("iris");
        }
        let form = kind.form();
        let title = &mut self.title;
        let word = Word { text: "", at: vec2(720.0, 316.0), step: 106.0, s: 1.04, tilt: 0.0, when: 0.62, bow: 2.2 };
        match kind {
            Kind::Big => {
                let word = Word { step: 100.0, s: 1.06, bow: 0.0, ..word };
                title.word(Word { text: "BIG", at: vec2(402.0, 388.0), tilt: -0.09, when: 0.42, ..word });
                title.word(Word { text: "WIN", at: vec2(1038.0, 388.0), tilt: 0.09, when: 0.72, ..word });
            }
            Kind::Jackpot => {
                let at = vec2(724.0, 214.0);
                title.word(Word { text: "JACKPOT!", at, step: 102.0, s: 0.98, when: 0.42, bow: 3.6, ..word });
            }
            Kind::End => title.word(Word { text: "THE END", ..word }),
            Kind::SoldOut => title.word(Word { text: "SOLD OUT", s: 1.02, ..word }),
        }
        self.base.later(form.all, move |m| {
            m.title.tally.begin(coins);
            if loud {
                corn(&mut m.base, if kind == Kind::Big { 90.0 } else { 150.0 }, 0.9);
            }
        });
        if matches!(kind, Kind::Jackpot | Kind::SoldOut) {
            for i in 0..16 {
                self.base.later(0.3 + i as f32 * 0.27, |m| {
                    let bits = &mut m.base.bits;
                    let at = (bits.rnd(120.0, 1320.0), bits.rnd(60.0, 250.0));
                    m.title.rockets.fire(at.0, at.1, bits);
                });
            }
        }
    }

    pub fn step_title(&mut self, dt: f32) {
        let (title, base) = (&mut self.title, &mut self.base);
        for _ in 0..title.rockets.step(dt, &mut base.bits) {
            base.cue("firework");
        }
        let Some(is) = &mut title.is else { return };
        is.t += dt;
        if let Some(fade) = &mut title.fade {
            *fade += dt;
            if *fade > 0.4 {
                return title.clear();
            }
        }
        let (t, loud, kind) = (is.t, is.loud, is.kind);
        if t > 0.2 {
            title.star.step(dt);
        }
        for (i, l) in title.letters.iter_mut().enumerate().filter(|(_, l)| !l.hit && t >= l.when + LETTER) {
            l.hit = true;
            base.cue_at("slam", i as f32);
            base.shove((l.at.x - 720.0) * 0.05, if loud { 62.0 } else { 24.0 });
            if !loud {
                continue;
            }
            base.punch(9.0);
            base.bits.burst(Burst {
                n: 9.0,
                x: l.at.x,
                y: l.at.y + 40.0,
                spread: 40.0,
                speed: (160.0, 620.0),
                angle: UP,
                cone: 1.5,
                art: &CORN,
                size: (0.5, 1.0),
                grow: 0.8,
                life: (0.9, 1.7),
                g: 1150.0,
                ..Burst::default()
            });
            spark(base, l.at + vec2(0.0, 60.0), 7.0);
        }
        title.tally.step(dt);
        let before = (title.tally.since() * 1000.0 / 55.0).floor();
        if let Some(now) = title.tally.count(dt, if loud { kind.form().dur } else { 0.4 }) {
            if now.more != 0 && loud && (title.tally.since() * 1000.0 / 55.0).floor() != before {
                base.cue_at("tick", now.k);
            }
            // In a show its sum is paid at once, when it is over.
            if self.feature.phase == Phase::Off {
                base.paid += now.more;
            }
            if now.end {
                self.title_counted(loud);
            }
        }
        // Heads and cars keep dancing while it is up.
        if self.title.tally.on() && loud {
            self.title.beat += dt;
            if self.title.beat >= 0.42 {
                self.title.beat -= 0.42;
                self.cheer(0.3);
            }
        }
    }

    fn title_counted(&mut self, loud: bool) {
        if loud {
            self.title.tally.finish();
            self.base.cue("final");
            self.base.punch(34.0);
            self.base.shove(0.0, 90.0);
            corn(&mut self.base, 130.0, 0.05);
            self.cheer(2.0);
        } else {
            self.base.cue("paid-back");
        }
        if self.feature.phase == Phase::Ending {
            self.ended();
        } else if let Some(next) = self.next.take() {
            next(self);
        }
    }
}

// --- drawing

impl Title {
    fn seen(&self) -> f32 {
        self.fade.map_or(1.0, |t| 1.0 - clamp01(t / 0.35))
    }

    pub fn behind(&self, g: &mut Painter) {
        self.rockets.draw(g);
    }

    pub fn draw(&self, g: &mut Painter) {
        let Some(is) = &self.is else { return };
        g.faded(self.seen(), |g| {
            if is.kind.won() {
                self.grown(g, is);
            } else {
                iris(g, is.t, is.kind == Kind::SoldOut);
            }
            if is.t > 0.2 {
                if is.kind.won() {
                    self.hero(g, is);
                }
                self.draw_letters(g, is.t);
            }
        });
    }

    /// The last picture grows until it is the screen.
    fn grown(&self, g: &mut Painter, is: &Up) {
        let t = is.t;
        let k = ease::cube(clamp01(t / 0.2));
        let size = vec2(lerp(PIC.x * 1.13, GLASS.w, k), lerp(PIC.y * 1.13, GLASS.h, k));
        let at = is.from + (GLASS.center() - is.from) * k;
        let r = rect(at.x - size.x / 2.0, at.y - size.y / 2.0, size.x, size.y);
        g.clipped(r, Corners::round(7.0 * (1.0 - k)), |g| {
            if k < 1.0 {
                let c = (size.x / PIC.x).max(size.y / PIC.y);
                g.sheet(&is.pic, rect(at.x - PIC.x * c / 2.0, at.y - PIC.y * c / 2.0, PIC.x * c, PIC.y * c), 1.0);
                return;
            }
            g.fill(GLASS, hex(0x3B1C4F));
            g.rays((720.0, 470.0), 16, 800.0, t * 0.22, hex(0x8B2F57));
            let pulse = 1.0 + (t * 7.5).sin() * 0.05;
            g.shine(0xFF9A4A, 720.0, 410.0, 520.0 * pulse, 0.85);
            g.shine(0xFFD48A, 720.0, 380.0, 250.0 * pulse, 0.7);
            let white = 1.0 - clamp01((t - 0.2) / 0.22);
            if white > 0.0 {
                g.fill(GLASS, rgba(0xFFF6DE, white));
            }
        });
    }

    /// He stands behind the lower edge and reaches over the upper one.
    fn hero(&self, g: &mut Painter, is: &Up) {
        let (t, counted) = (is.t, self.counted());
        let hop = if counted { (t * 7.5).sin().abs() * 9.0 } else { 0.0 };
        let sq = clamp01(self.tally.amount.v / 40.0) * 0.12;
        let (up, s) = if is.kind == Kind::Big { (282.0, 1.02) } else { (180.0, 1.06) };
        g.clipped(rect(0.0, -400.0, 1440.0, 400.0 + GLASS.bottom()), Corners::SQUARE, |g| {
            let how = Put { s, sx: 1.0 - sq, sy: 1.0 + sq, rot: (t * 3.7).sin() * 0.014, ..Put::default() };
            let name = if counted { "star-sheriff-2" } else { "star-sheriff" };
            g.put_as(name, 722.0, GLASS.bottom() - up + self.star.x * 380.0 - hop, how);
        });
    }

    fn draw_letters(&self, g: &mut Painter, t: f32) {
        for l in &self.letters {
            let q = clamp01((t - l.when) / LETTER);
            if q <= 0.0 {
                continue;
            }
            let (x, y) = (l.at.x, l.at.y);
            if q < 1.0 {
                let e = ease::cube(q);
                let (s, rot) = (l.s * lerp(2.3, 1.0, e), l.rot + (1.0 - e) * 0.3);
                g.put_as(l.pic, x, y, Put { s, rot, a: clamp01(q * 2.4), ..Put::default() });
                continue;
            }
            let since = t - l.when - LETTER;
            let squash = (-since * 11.0).exp() * (since * 34.0).cos() * 0.16;
            let jig = if self.dances() { (t * 7.5 - x * 0.008).sin() * 4.0 } else { 0.0 };
            g.oval(x + 6.0, y + 74.0, (46.0, 7.0), l.rot, rgba(0x1B0C2A, 0.3));
            let how = Put { s: l.s, sx: 1.0 + squash, sy: 1.0 - squash, rot: l.rot, ..Put::default() };
            g.put_as(l.pic, x, y + jig, how);
        }
    }

    /// Over the cars and everything that flies.
    pub fn draw_amount(&self, g: &mut Painter) {
        let Some(is) = &self.is else { return };
        let form = is.kind.form();
        let sign = if is.kind.won() { "+" } else { "" };
        g.faded(self.seen(), |g| self.tally.draw(g, sign, 720.0, form.y, form.size));
    }
}

/// The picture closes to a point, as old films do; then the last card.
fn iris(g: &mut Painter, t: f32, sold: bool) {
    let at = GLASS.center();
    let r = 520.0 * (1.0 - ease::square(clamp01(t / 0.5)));
    g.clipped(GLASS, Corners::SQUARE, |g| {
        if r > 0.5 {
            // All around the hole.
            g.ring(at.x, at.y, r + 300.0, 600.0, hex(0x150A1E));
            g.ring(at.x, at.y, r, 3.0, rgba(0xFFF0D6, 0.5));
            return;
        }
        g.fill(GLASS, hex(if sold { 0x7C1F3A } else { 0x1D1030 }));
        if sold {
            g.rays((at.x, at.y), 16, 700.0, t * 0.22, hex(0xA53346));
        }
        g.shine(if sold { 0xFF9A4A } else { 0xA4506E }, at.x, at.y - 20.0, 470.0, 0.7);
        for (x, y, round, width) in [(18.0, 16.0, 16.0, 3.0), (25.0, 23.0, 11.0, 1.2)] {
            // A stroke lies on both sides of its line.
            let r = rect(GLASS.x + x, GLASS.y + y, GLASS.w - 2.0 * x, GLASS.h - 2.0 * y).inset(-width / 2.0);
            let edge = Border { width, color: hex(0xF7E3BD) };
            g.shape(r, Corners::round(round + width / 2.0), Fill::None, Some(edge));
        }
    });
}

/// The strip before every film: 3, 2, 1.
pub fn leader(g: &mut Painter, t: f32) {
    let k = t % BEAT / BEAT;
    let at = GLASS.center();
    let line = hex(0x3A2A3A);
    g.fill(GLASS, hex(0xE4D6B8));
    g.arc(at, 700.0, 700.0, 0.0, k, rgba(0x46303E, 0.42));
    g.fill(rect(GLASS.x, at.y - 1.5, GLASS.w, 3.0), line);
    g.fill(rect(at.x - 1.5, GLASS.y, 3.0, GLASS.h), line);
    for r in [148.0, 126.0] {
        g.ring(at.x, at.y, r, 6.0, line);
    }
    let figure = match (t / BEAT) as u32 {
        0 => "3",
        1 => "2",
        2 => "1",
        _ => return,
    };
    let s = 1.0 + (-k * 14.0).exp() * 0.3;
    let style = TextStyle { size: 232.0, ..BIG };
    let wide = g.measure(figure, style);
    g.at(at.x, at.y + 8.0, 0.0, (s, s), |g| {
        g.text(figure, style, vec2(-wide / 2.0, -130.0), hex(0xD8391F));
    });
}
