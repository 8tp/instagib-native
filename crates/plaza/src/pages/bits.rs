//! Small parts of the Drive-in's pages: coins, heaps of them, words on a picture, and moments.

use aim_ui::draw::Stops;
use aim_ui::prelude::*;
use ig_shell::kit::{self, Cloth, What, signs, symbols, words};

use super::known::INK;
use crate::words::number;

/// `public/ui/coin.svg`, its ellipses written as curves.
pub const COIN: Icon = Icon::new(
    "plaza-coin",
    r##"<svg viewBox="0 0 286 300"><path fill="#241630" d="M276.5 121.6C293.2 200.2 246.6 276.7 172.3 292.5C98.0 308.3 24.2 257.4 7.5 178.8C-9.2 100.2 37.5 23.7 111.8 7.9C186.1 -7.9 259.8 43.0 276.5 121.6Z"></path><path fill="#cf8f0c" d="M263.8 124.3C279.0 195.9 236.8 265.5 169.6 279.8C102.3 294.1 35.5 247.7 20.2 176.1C5.0 104.5 47.2 34.9 114.5 20.6C181.7 6.3 248.6 52.7 263.8 124.3Z"></path><path fill="#f5b91f" d="M255.5 126.1C271.4 200.9 231.3 272.8 165.9 286.7C100.6 300.6 34.7 251.2 18.8 176.4C2.9 101.6 43.0 29.7 108.3 15.8C173.7 1.9 239.6 51.3 255.5 126.1Z"></path><path fill="#e09800" d="M222.6 135.1C234.8 192.4 204.0 247.5 153.7 258.1C103.5 268.8 52.9 231.0 40.7 173.8C28.5 116.5 59.4 61.4 109.6 50.8C159.9 40.1 210.5 77.9 222.6 135.1Z"></path><path fill="#fbf0dc" d="M146 58 58 166l49 11-6 74 94-109-52-10Z"></path></svg>"##,
);

// --- coins

/// An amount, the coin before it. `gain`: "+5", and the coin after it.
#[track_caller]
pub fn coins(ui: &mut Ui, value: i64, style: TextStyle, ink: Color, gain: bool) {
    row().gap(0.3 * style.size).align(Align::Center).rigid().show(ui, |ui| {
        if !gain {
            icon(COIN, 1.12 * style.size).show(ui);
        }
        let style = style.line_height(1.0);
        let written = number(value);
        line(&if gain { format!("+{written}") } else { written }, style).color(ink).show(ui);
        if gain {
            icon(COIN, 1.3 * style.size).show(ui);
        }
    });
}

/// More coins, a higher heap. Each coin's place.
const HEAP: [(f32, f32); 6] = [(0.0, 0.0), (-19.0, 2.0), (18.0, 1.0), (-9.0, 13.0), (10.0, 14.0), (0.0, 26.0)];

/// Standing on the middle of a box's floor.
pub fn heap(p: &mut Painter, size: Vec2, coins: i64, scale: f32) {
    let n = match coins {
        ..=0 => 0,
        1..50 => 1,
        50..150 => 3,
        150..400 => 5,
        _ => 6,
    };
    for (x, y) in &HEAP[..n] {
        let side = 28.0 * scale;
        let at = rect(size.x / 2.0 + (x - 14.0) * scale, size.y - (y - 3.0) * scale - side, side, side);
        let low = at.translate(vec2(0.0, 2.0 * scale)).inset(0.5 * scale);
        p.shape(low, Corners::round(side), INK.alpha(0.5), None);
        p.icon(COIN, at, Color::WHITE);
    }
}

// --- words

/// The hard edge a name has in a match: `--k-tag`.
pub fn tag(s: &str, style: TextStyle) -> Text<'_> {
    let soft = Shadow::glow(0.3 * style.size, INK.alpha(0.75));
    let edge = Shadow { spread: 0.07 * style.size, offset: vec2(0.0, 0.01 * style.size), ..Shadow::glow(0.0, INK) };
    line(s, style).color(kit::CREAM).shadow(soft).shadow(edge)
}

/// The same in the big face, with another edge `low` under it.
#[track_caller]
pub fn loud(ui: &mut Ui, s: &str, style: TextStyle, ink: Color, low: f32) {
    block().rigid().show(ui, |ui| {
        // (A line has two shadows at most.)
        block().at(0.0, 0.0).show(ui, |ui| {
            let under = Shadow { offset: vec2(0.0, low), spread: 0.05 * style.size, ..Shadow::glow(0.0, INK) };
            line(s, style).color(INK).shadow(Shadow::glow(0.3 * style.size, INK.alpha(0.75))).shadow(under).show(ui);
        });
        tag(s, style).color(ink).show(ui);
    });
}

/// Words in the big face that stand on something dark.
#[track_caller]
pub fn big(ui: &mut Ui, s: &str, size: f32, ink: Color) {
    line(s, kit::big(size).line_height(1.0)).color(ink).show(ui);
}

/// What it was before, struck out.
#[track_caller]
pub fn struck(ui: &mut Ui, s: &str, style: TextStyle, ink: Color) {
    let wide = (0.13 * style.size).max(1.5);
    row().rigid().show(ui, |ui| {
        line(s, style.line_height(1.0)).color(ink).show(ui);
        ui.canvas(block().cover(), |p, size| {
            p.fill(rect(0.0, 0.54 * size.y - wide / 2.0, size.x, wide), ink);
        });
    });
}

/// A key with a symbol or a word beside it, as large as the Drive-in's own are.
#[track_caller]
pub fn cap(ui: &mut Ui, what: Option<What>, name: &str, high: f32, size: f32, lip: f32) {
    if signs::instead(ui, what, kit::SIGN * size) {
        return;
    }
    let paper = kit::cloth(kit::Tone::Paper);
    let el = row().key(("cap", name)).min_width(high).height(high).center().rigid();
    el.show(ui, |ui| {
        ui.canvas(block().cover(), |p, size| {
            let r = size.to_rect();
            if lip > 0.0 {
                p.shape(r.translate(vec2(0.0, lip)), kit::ROUND, super::known::PAPER_LIP, None);
            }
            p.shape(r, kit::ROUND, paper.face, None);
        });
        line(name, words(size).line_height(1.0)).color(paper.ink).show(ui);
    });
}

/// The ring of who goes by the keyboard. A controller has its own frame.
pub fn ring(seen: &Response) -> bool {
    seen.focus_visible && !signs::now().on
}

/// A small key on a slab.
#[track_caller]
pub fn cap_on(ui: &mut Ui, what: Option<What>, name: &str, side: f32, size: f32, cloth: Cloth) {
    if signs::instead(ui, what, kit::SIGN * size) {
        return;
    }
    let el = row().key(("cap", name)).min_width(side).height(side).pad_x(0.3 * size).center().rigid();
    el.corners(kit::ROUND).fill(cloth.ink.alpha(0.16)).show(ui, |ui| {
        line(name, words(size).line_height(1.0)).color(cloth.ink).show(ui);
    });
}

/// Something new: at the upper right corner of what is built around it.
#[track_caller]
pub fn dot(ui: &mut Ui) {
    block().inset(Len::Auto, -5.0, -5.0, Len::Auto).size(13.0, 13.0).round(6.5).fill(kit::YELLOW).leaf(ui);
}

/// Taken out: a cross over it all.
pub fn crossed(p: &mut Painter, at: Vec2, side: f32) {
    let r = rect(at.x - side / 2.0, at.y - side / 2.0, side, side);
    p.icon(symbols::CLOSE.0[0], r.translate(vec2(0.0, 3.0)), INK.alpha(0.7));
    p.icon(symbols::CLOSE.0[0], r, super::known::TOMATO);
}

// --- light

/// A soft light around the middle of this box, as a CSS `radial-gradient(closest-side, …)`.
pub fn light(p: &mut Painter, r: Rect, stops: &[(f32, Color)]) {
    // The fill is as round as the box is square.
    let side = r.w.max(r.h);
    let square = rect(-side / 2.0, -side / 2.0, side, side);
    let m = Affine::scale(r.w / side, r.h / side);
    let m = Affine { tx: r.x + r.w / 2.0, ty: r.y + r.h / 2.0, ..m };
    p.transformed(m, |p| {
        let fill = Fill::Radial { center: vec2(0.5, 0.5), radius: 0.5, stops: Stops::new(stops) };
        p.shape(square, Corners::round(side / 2.0), fill, None);
    });
}

// --- moments

#[derive(Default)]
struct Since(Option<f64>);

/// Seconds since this began to be so. None: it is not.
pub fn since(ui: &mut Ui, id: Id, so: bool) -> Option<f32> {
    let now = ui.now();
    let kept = &mut ui.memory::<Since>(id).0;
    if !so {
        *kept = None;
        return None;
    }
    Some((now - *kept.get_or_insert(now)) as f32)
}

/// `t` seconds into something that takes `ms`, along a CSS curve. Keeps the page moving until then.
pub fn eased(ui: &mut Ui, t: f32, ms: f32, curve: Curve) -> f32 {
    let share = (t * 1000.0 / ms).clamp(0.0, 1.0);
    if share < 1.0 {
        ui.keep_animating();
    }
    if ui.reduced_motion() { 1.0 } else { curve.at(share) }
}

/// To the left and right a few times: `pz-shake`.
pub fn shake(ui: &mut Ui, t: f32, ms: f32) -> f32 {
    let share = t * 1000.0 / ms;
    if share >= 1.0 || ui.reduced_motion() {
        return 0.0;
    }
    ui.keep_animating();
    // -5 at a fifth and three fifths, 5 at two and four.
    let x = share * 5.0;
    let (from, to) = match x as u32 {
        0 => (0.0, -5.0),
        1 | 3 => (-5.0, 5.0),
        2 => (5.0, -5.0),
        _ => (5.0, 0.0),
    };
    from + (to - from) * Curve::OUT.at(x.fract())
}

/// Something that goes back and forth all the time, 0 to 1, each way in `ms`.
pub fn swaying(ui: &mut Ui, ms: f64) -> f32 {
    if ui.reduced_motion() {
        return 0.0;
    }
    ui.keep_animating();
    let t = (ui.now() * 1000.0 / ms).rem_euclid(2.0);
    Curve::Bezier(0.42, 0.0, 0.58, 1.0).at(if t > 1.0 { 2.0 - t } else { t } as f32)
}

// --- hands

/// A window opens while one runs, shoots or writes, and its last page while one presses something
/// else. Nothing on it takes a key or a press that comes in the same rush: only after the hands were
/// still for a moment is one meant for it.
#[derive(Clone, Copy, Debug)]
pub struct Hands {
    last: f64,
    meant: bool,
}

/// Seconds.
const STILL: f64 = 0.35;

impl Hands {
    pub fn fresh(now: f64) -> Hands {
        Hands { last: now, meant: false }
    }

    pub fn ready(&self, now: f64) -> bool {
        self.meant || now - self.last >= STILL
    }

    /// Before the window is built: takes away what is not for it.
    pub fn keys(&mut self, ui: &mut Ui) {
        let now = ui.now();
        if self.meant {
            return;
        }
        let taken = !self.ready(now);
        if ui.take_key(|k| taken || k.repeat) {
            self.last = now;
        } else if !taken && ui.sees_key(|_| true) {
            self.meant = true;
        }
        if taken {
            ui.wake_at(self.last + STILL);
        }
    }

    /// After it: nothing under this can be pressed yet.
    pub fn cover(&mut self, ui: &mut Ui) {
        let now = ui.now();
        if self.ready(now) {
            return;
        }
        let r = block().cover().block_pointer().clickable_only().cursor(Cursor::Arrow).leaf(ui);
        if r.pressed || r.clicked {
            self.last = now;
        }
    }
}
