//! `src/ui/training/MissPicture.tsx`: every miss of a drill around one robot, to scale, from our eye at the
//! moment of the shot. The arrow is the way the robot ran, or the way we turned to it: left of the robot is
//! too late or too short, right of it too early or too far. Shots that cover stopped are left out. If most
//! of the misses agree, one word says on what, with a soft ring where they lie.

use aim_ui::prelude::*;
use ig_shell::kit::{self, big};

use super::art;
use crate::range::Outcome;
use crate::tables::{Drill, tables};

/// Metres: what lies farther out sits on the edge.
const SIDE: f64 = 2.1;
const UP: f64 = 2.45;
const DOWN: f64 = -0.55;
const EDGE: f64 = 0.12;
/// Of the picture, and how large a metre is in it.
pub const SIZE: Vec2 = Vec2 { x: 560.0, y: 404.0 };
const METRE: f32 = SIZE.y / (UP - DOWN + 2.0 * EDGE) as f32;
const HIT: Color = Color::hex(0x1C8A50);

fn place(x: f64, y: f64) -> Vec2 {
    vec2(SIZE.x / 2.0 + x as f32 * METRE, (UP + EDGE - y) as f32 * METRE)
}

/// Around that place, so many metres wide and high.
fn around(at: Vec2, w: f32, h: f32) -> Rect {
    rect(at.x - w * METRE / 2.0, at.y - h * METRE / 2.0, w * METRE, h * METRE)
}

pub fn view(ui: &mut Ui, r: &Outcome) {
    let o = kit::over();
    block().size(SIZE.x, SIZE.y).show(ui, |ui| {
        ui.canvas(block().cover(), |p, _| draw(p, r));
        if let Some(word) = r.pattern.and_then(|p| tables().misses.get(p.word)) {
            kit::on_panel(word, big(76.0), o.gold).at(0.0, -6.0).show(ui);
        }
    });
}

fn draw(p: &mut Painter, r: &Outcome) {
    let o = kit::over();
    p.line(place(-SIDE, 0.0), place(SIDE, 0.0), 0.012 * METRE, o.dim);
    let [head, body] = art::robot();
    let figure = around(place(0.0, 0.95), 1.0, 1.9);
    p.icon(body, figure, o.text.alpha(if r.drill == Drill::Heads { 0.3 } else { 0.9 }));
    p.icon(head, figure, o.text.alpha(0.9));
    let inside = |x: f64, y: f64| (x.clamp(-SIDE, SIDE), y.clamp(DOWN, UP));
    if let Some(all) = r.pattern {
        let (x, y) = inside(all.x, all.y);
        let wide = 2.0 * all.r as f32;
        p.shape(around(place(x, y), wide, wide), Corners::round(wide * METRE / 2.0), o.bad.alpha(0.2), None);
    }
    let way = place(0.07, -0.32);
    p.icon(art::WAY, around(way, 1.14, 0.36), o.dim);
    for m in r.marks.iter().filter(|m| m.hit) {
        p.shape(around(place(m.x, m.y), 0.09, 0.09), Corners::round(0.045 * METRE), HIT, None);
    }
    let [cross, out] = art::misses();
    for m in r.marks.iter().filter(|m| !m.hit && !m.wall) {
        let (x, y) = inside(m.x, m.y);
        let far = (x, y) != (m.x, m.y);
        let turn = if far { (y - m.y).atan2(m.x - x) as f32 } else { std::f32::consts::FRAC_PI_4 };
        let to = place(x, y);
        p.transformed(Affine::translate(to.x, to.y) * Affine::rotate(turn), |p| {
            p.icon(if far { out } else { cross }, around(Vec2::ZERO, 0.26, 0.26), o.bad);
        });
    }
}
