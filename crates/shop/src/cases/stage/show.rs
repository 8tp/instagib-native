//! What is seen of the stage: painted here, or by the game where it has three dimensions.

use aim_ui::draw::Painter;
use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::{Cx, Doll, Shown};

use super::Stage;
use crate::cases::card::{Colors, cards, in_air, sight};
use crate::cases::eye::{self, ROBOT, View, standing};
use crate::cases::ring::Ring;

impl Stage {
    /// What the game draws behind all of this, if it does: the robot, and the cases that stand.
    pub fn dolls(&self, cx: &mut Cx, looks: &Loadout, skin: usize) {
        let view = self.view();
        let (at, turn) = self.robot.place(&view);
        let what = Shown::Robot { looks: looks.clone(), skin, doing: None };
        cx.dolls.push(Doll { at, what, turn, near: 1.0 });
        for (at, turn) in self.crates.iter().filter_map(|c| c.place(&view)) {
            cx.dolls.push(Doll { at, what: Shown::Case(self.kind.clone(), 0.0), turn, near: 1.0 });
        }
    }

    /// `skin`: the robot's colour, as its pictures are called.
    pub fn show(&self, ui: &mut Ui, skin: &str) {
        let view = self.view();
        let street = standing(ui, "street");
        let case = standing(ui, &format!("case-{}", self.kind)).filter(|_| !crate::DOLLS);
        let [waits, aims] = ["waits", "aims"].map(|pose| standing(ui, &format!("{pose}-{skin}")));
        ui.canvas(block().cover(), |p, _| {
            if let (Some(street), false) = (street, crate::DOLLS) {
                eye::backdrop(p, &view, street);
            }
            let dim = self.dim.x.clamp(0.0, 1.0);
            self.night(p, &view, dim);
            let light = 1.0 - 0.1 * dim;
            let colors = eye::board(&self.kind).map(|b| Colors::of(b, dim));
            let ring = self.ring.as_ref().zip(colors.as_ref());
            if let Some((ring, c)) = ring {
                cards(p, &view, ring, c, false);
            }
            let line = Some(ROBOT[2]);
            self.crates.iter().for_each(|c| c.show(p, &view, case, light, line.map(|z| (z, false))));
            if !crate::DOLLS {
                let breath = if self.calm { 1.0 } else { 1.0 + 0.004 * (self.t * 2.1).sin() };
                self.robot.show(p, &view, breath, [waits, aims]);
            }
            self.crates.iter().for_each(|c| c.show(p, &view, case, light, line.map(|z| (z, true))));
            self.puffs.show(p, &view);
            self.robot.shot(p, &view, self.ink);
            let (from, mark) = (self.robot.muzzle(&view), Ring::mark(0));
            if let Some((ring, c)) = ring {
                cards(p, &view, ring, c, true);
                sight(p, &view, from, mark, self.sight.x, self.ink);
            }
            if let Some(h) = &self.hero {
                self.star.show(p, &view, h.at);
                let sways = if self.calm { 0.0 } else { (self.t * 1.7).sin() * 0.05 };
                in_air(p, &view, h.card, h.at, h.size, h.roll + sways, 1.0);
            }
            if let Some(shelf) = &self.shelf {
                shelf.show(p, &view, self.show.as_ref().map_or(1.0, |s| s.t));
            }
            self.paper.show(p, &view);
            self.sparks.show(p);
        });
    }

    /// The street goes dark behind them, and along the ground to where they stand.
    fn night(&self, p: &mut Painter, view: &View, dim: f32) {
        if dim < 0.004 {
            return;
        }
        const LONG: f32 = 5.4;
        let ink = |k: f32| Color::hex(0x1B0F26).alpha(dim * 0.82 * (1.0 - k).powf(1.6));
        let at = |k: f32| view.on([ROBOT[0], 0.0, ROBOT[2] - 3.4 + k * LONG]).0.y / view.window.y;
        let mut stops = [(0.0, ink(0.0)); 8];
        for (i, s) in stops.iter_mut().enumerate().skip(1) {
            let k = (i - 1) as f32 / 6.0;
            *s = (at(k).clamp(0.0, 4.0), ink(k));
        }
        p.gradient(view.window.to_rect(), Corners::SQUARE, 180.0, &stops);
    }
}
