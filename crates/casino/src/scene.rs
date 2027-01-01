//! One machine's moving part over its baked picture, in units of a 1440x810 window. It knows what
//! came out before anything moves; what it does afterwards it does by seconds.

use aim_ui::prelude::*;

use crate::bits::Bits;
use crate::pen::NIGHT;
use crate::spring::Spring;

/// How much moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    #[default]
    Full,
    /// A third of what flies, and no trails.
    Low,
    /// No flight and no flash: results simply appear.
    Off,
}

/// What is to be heard, and how high, how far or which.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub name: &'static str,
    pub detail: Option<f32>,
}

type Then<M> = Box<dyn FnOnce(&mut M)>;

pub struct Base<M> {
    pub t: f32,
    /// Time runs slower for a moment.
    pub slow: f32,
    freeze: f32,
    waits: Vec<(f32, Then<M>)>,
    /// How much of what is far behind the machine is there.
    pub sky: f32,
    /// The light going: over the baked picture, and over the place around it while no sky is there.
    pub shade: f32,
    pub shade_color: u32,
    /// Somebody is in a hurry: so many steps in the time of one.
    pub rush: u32,
    pub bits: Bits,
    pub level: Level,
    // The whole machine: a shove, and a step towards you.
    sx: Spring,
    sy: Spring,
    zoom: Spring,
    /// The view leans in on something.
    lean: Spring,
    lean_x: Spring,
    lean_y: Spring,
    pub cues: Vec<Cue>,
    /// Coins counted on the screen since somebody asked.
    pub paid: i64,
    /// The round is over on the screen, too.
    pub done: bool,
}

impl<M> Default for Base<M> {
    fn default() -> Base<M> {
        Base {
            t: 0.0,
            slow: 1.0,
            freeze: 0.0,
            waits: Vec::new(),
            sky: 0.0,
            shade: 0.0,
            shade_color: NIGHT,
            rush: 1,
            bits: Bits::default(),
            level: Level::Full,
            sx: Spring::new(0.0, 9.0, 0.28),
            sy: Spring::new(0.0, 9.0, 0.28),
            zoom: Spring::new(0.0, 5.0, 0.42),
            lean: Spring::new(0.0, 1.9, 0.95),
            lean_x: Spring::new(720.0, 2.4, 1.0),
            lean_y: Spring::new(405.0, 2.4, 1.0),
            cues: Vec::new(),
            paid: 0,
            done: false,
        }
    }
}

impl<M> Base<M> {
    pub fn later(&mut self, s: f32, then: impl FnOnce(&mut M) + 'static) {
        self.waits.push((self.t + s, Box::new(then)));
    }

    pub fn forget(&mut self) {
        self.waits.clear();
    }

    /// Nothing is still to come.
    #[cfg(test)]
    pub fn quiet(&self) -> bool {
        self.waits.is_empty()
    }

    /// Everything stands still for a moment.
    pub fn hold(&mut self, s: f32) {
        if self.level == Level::Full {
            self.freeze = self.freeze.max(s);
        }
    }

    pub fn cue(&mut self, name: &'static str) {
        self.cues.push(Cue { name, detail: None });
    }

    pub fn cue_at(&mut self, name: &'static str, detail: f32) {
        self.cues.push(Cue { name, detail: Some(detail) });
    }

    pub fn lean_in(&mut self, by: f32, x: f32, y: f32) {
        self.lean.to = if self.level == Level::Full { by } else { 0.0 };
        if by == 0.0 {
            return;
        }
        if self.lean.x < 0.004 {
            self.lean_x.snap(x);
            self.lean_y.snap(y);
        }
        (self.lean_x.to, self.lean_y.to) = (x, y);
    }

    pub fn lean_out(&mut self) {
        self.lean_in(0.0, 720.0, 405.0);
    }

    /// Units a second.
    pub fn shove(&mut self, x: f32, y: f32) {
        if self.level != Level::Off {
            self.sx.kick(x);
            self.sy.kick(y);
        }
    }

    pub fn punch(&mut self, v: f32) {
        if self.level != Level::Off {
            self.zoom.kick(v);
        }
    }

    pub fn calm(&self) -> bool {
        self.level == Level::Off
    }

    /// Where the whole machine is: moved by so much, and so large. What it leans in on stays where it is.
    pub fn place(&self) -> (Vec2, f32) {
        let s = (1.0 + self.zoom.x / 100.0) * (1.0 + self.lean.x);
        let at = vec2(self.sx.x + (1.0 - s) * (self.lean_x.x - 720.0), self.sy.x + (1.0 - s) * (self.lean_y.x - 445.0));
        if at.x.abs() + at.y.abs() < 0.02 && (s - 1.0).abs() < 0.0002 { (Vec2::ZERO, 1.0) } else { (at, s) }
    }

    fn settle(&mut self, dt: f32) {
        for spring in [&mut self.sx, &mut self.sy, &mut self.zoom, &mut self.lean, &mut self.lean_x, &mut self.lean_y] {
            spring.step(dt);
        }
    }
}

pub trait Scene: Sized + 'static {
    fn base(&mut self) -> &mut Base<Self>;
    fn now(&self) -> &Base<Self>;
    fn moved(&mut self, dt: f32);
    fn draw(&self, g: &mut Painter);
    /// Behind the machine, as large as the window: only while there is a sky.
    fn behind(&self, _g: &mut Painter, _window: Rect) {}

    fn step(&mut self, raw: f32, level: Level) {
        let base = self.base();
        base.level = level;
        base.bits.amount = match level {
            Level::Full => 1.0,
            Level::Low => 0.34,
            Level::Off => 0.0,
        };
        for _ in 0..self.base().rush.max(1) {
            self.tick(raw);
        }
        self.base().settle(raw);
    }

    fn tick(&mut self, mut raw: f32) {
        let base = self.base();
        if base.freeze > 0.0 {
            base.freeze -= raw;
            raw = 0.0;
        }
        let dt = raw * base.slow;
        base.t += dt;
        // What is due may add to what waits, or empty it.
        let mut i = 0;
        while let Some((at, _)) = self.base().waits.get(i) {
            if *at > self.base().t {
                i += 1;
                continue;
            }
            let (_, then) = self.base().waits.remove(i);
            then(self);
        }
        self.moved(dt);
        self.base().bits.step(dt);
    }
}
