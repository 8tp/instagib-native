//! Pictures in the air that always face us: a thing on its way to somebody, a word over a head.

use std::rc::Rc;

use aim_ui::prelude::Color;
use ig_items::Slot;
use ig_render::plaza::{Flat, How, Sheet};

use super::paper::{LONG, Paper, WHOLE};
use super::space::{Cut, Eye, Pen, Spring, V3, mixed, smooth};
use crate::pages::known::size_of;

pub const CREAM: Color = Color::hex(0xFBF0DC);
pub const GOLD: Color = Color::hex(0xFFC71F);
pub const GOLDEN: u32 = 0xff_c71f;
/// Long things (guns) are longer than others are wide, or nothing is left of them.
const LONGEST: f32 = 1.45;

/// Puts a thing's picture in a place of a page for them: the colour of a name as that name, and what this
/// program does not know as a question. Gives where it is, and how wide it is for its height.
pub fn lay(paper: &mut Paper, (page, cell): (u8, usize), id: &str, name: &str) -> (Cut, f32) {
    let item = ig_items::item(id);
    let words = match item {
        Some(item) if item.slot == Slot::NameColor => {
            let color = item.look.get("color").and_then(|c| c.as_str()).and_then(Color::parse);
            (name, color.unwrap_or(CREAM))
        }
        Some(_) => {
            let wide = size_of(id).map_or(1.0, |s| s.2);
            return (paper.thing(page, cell, &Rc::from(id)).1, wide);
        }
        None => ("?", CREAM),
    };
    (paper.named(page, cell, &Rc::from(words.0), words.1).1, LONG)
}

/// One thing in the air. It flies from where it is to wherever its place is now.
#[derive(Debug)]
pub struct Flyer {
    pub at: V3,
    place: (u8, usize),
    cut: Cut,
    /// How wide for its height.
    wide: f32,
    from: V3,
    pop: Spring,
    u: f32,
    sec: f32,
    arc: f32,
    wait: f32,
    /// The size it had, and has.
    was: f32,
    size: f32,
    /// Everything together.
    now: f32,
}

impl Flyer {
    pub fn new(paper: &mut Paper, place: (u8, usize), id: &str, name: &str) -> Flyer {
        let (cut, wide) = lay(paper, place, id, name);
        Flyer {
            at: [0.0; 3],
            place,
            cut,
            wide,
            from: [0.0; 3],
            pop: Spring::new(0.0, 2.8, 0.5).to(1.0),
            u: 1.0,
            sec: 1.0,
            arc: 0.0,
            wait: 0.0,
            was: 0.0,
            size: 0.0,
            now: 0.0,
        }
    }

    pub fn cell(&self) -> usize {
        self.place.1
    }

    /// How wide its picture is for its height.
    pub fn wide(&self) -> f32 {
        self.wide
    }

    fn most(&self) -> f32 {
        self.wide.sqrt().clamp(1.0, LONGEST)
    }

    /// `high`: of its picture there, in metres. 0: it grows on its way.
    pub fn put(&mut self, at: V3, high: f32) {
        self.at = at;
        self.size = high / (self.most() / self.wide).min(1.0);
        if high > 0.0 {
            self.pop.x = 1.0;
        }
    }

    pub fn go(&mut self, sec: f32, arc: f32, wait: f32) {
        (self.from, self.was) = (self.at, self.size);
        (self.u, self.sec, self.arc, self.wait) = (0.0, sec, arc, wait);
    }

    pub fn grow(&mut self) {
        self.pop.x = 0.25;
    }

    /// `to`, `size`: its place as it is this frame.
    pub fn step(&mut self, dt: f32, to: V3, size: f32) {
        if self.wait > 0.0 {
            self.wait -= dt;
        } else {
            self.u = (self.u + dt / self.sec).min(1.0);
        }
        let k = smooth(self.u);
        self.at = mixed(if self.u < 1.0 { self.from } else { to }, to, k);
        self.at[1] += (std::f32::consts::PI * k).sin() * self.arc;
        self.size = self.was + (size - self.was) * k;
        self.now = (self.size * self.pop.step(dt)).max(0.0);
    }

    /// `over`: nothing is before it.
    pub fn draw(&self, out: &mut Vec<Flat>, paper: &Paper, eye: &Eye, scale: f32, over: bool) {
        if self.size <= 0.01 || !paper.there(self.place.0, self.place.1) {
            return;
        }
        let most = self.most();
        // Its picture is in the middle of a square.
        let side = most.min(self.wide).max((most / self.wide).min(1.0)) * self.now * scale / WHOLE;
        let pen = Pen { sheet: Sheet::Page(self.place.0), how: if over { How::Over } else { How::Veil }, order: 7 };
        pen.facing(out, eye, self.at, [side; 2], self.cut, [1.0; 4]);
    }
}

/// A word that faces us, so many metres wide.
pub fn word(
    out: &mut Vec<Flat>,
    paper: &mut Paper,
    eye: &Eye,
    (text, color): (&str, Color),
    at: V3,
    wide: f32,
    (order, over): (u8, bool),
) {
    if wide <= 0.01 {
        return;
    }
    let (sheet, cut) = paper.word(text, color);
    let pen = Pen { sheet, how: if over { How::Over } else { How::Veil }, order };
    pen.facing(out, eye, at, [wide, wide / LONG], cut, [1.0; 4]);
}
