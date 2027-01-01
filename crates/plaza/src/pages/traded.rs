//! It is done: both robots shake hands, what was traded flies over between them, and what is ours now
//! stands below for a moment. `screens/plaza/Traded.tsx`, `meet.css`.

use aim_ui::prelude::*;
use ig_shell::kit::{self, Symbol, symbols};

use super::bits::{coins, eased, heap, loud};
use super::goods::Good;
use super::known::{INK, PAPER_LIP};
use super::stand::{Form, Stand, flying};
use crate::inside::signs::Place;
use crate::wire::Gone;

/// Seconds it is up, and one thing flies.
pub const DONE: f64 = 4.6;
const FLIES: f32 = 1.1;

#[derive(Debug)]
pub struct Traded {
    since: f64,
    gave: (Vec<Good>, i64),
    got: (Vec<Good>, i64),
}

fn half(h: Option<&Gone>) -> (Vec<Good>, i64) {
    h.map_or_else(Default::default, |h| (h.items.iter().map(Good::of).collect(), h.coins))
}

impl Traded {
    pub fn new(now: f64, gave: Option<&Gone>, got: Option<&Gone>) -> Traded {
        Traded { since: now, gave: half(gave), got: half(got) }
    }

    pub fn over(&self, now: f64) -> bool {
        now - self.since >= DONE
    }

    /// `hands`: our head and theirs in the picture; they fly between the two.
    pub fn view(&self, ui: &mut Ui, now: f64, hands: [Place; 2], you: &str) {
        let (t, window) = ((now - self.since) as f32, ui.window());
        ui.keep_animating();
        word(ui, t, "Traded", 104.0, 56.0, kit::CREAM);
        if !ui.reduced_motion() {
            let [from, to] = flights(hands, window);
            ui.canvas(block().cover(), |p, size| {
                for (s, (things, coins)) in [&self.gave, &self.got].into_iter().enumerate() {
                    let (a, b) = if s == 0 { (from, to) } else { (to, from) };
                    let all = things.iter().map(Some).chain((*coins > 0).then_some(None));
                    for (i, thing) in all.enumerate() {
                        let wait = 0.23 * i as f32 + 0.115 * s as f32;
                        let k = (t - wait) / FLIES;
                        let high = if s == 0 { 26.0 + 2.0 * i as f32 } else { -5.0 - 3.0 * i as f32 };
                        let turn = if s == 0 { 24.0 } else { -24.0 };
                        let Some(f) = fly(k, turn) else { continue };
                        let at = vec2(a.x + (b.x - a.x) * k, a.y - f.up * high * size.y / 100.0);
                        let m = Affine::translate(at.x, at.y)
                            * Affine::rotate(f.turn.to_radians())
                            * Affine::scale(f.grow, f.grow);
                        p.faded(f.seen, |p| {
                            p.transformed(m, |p| match thing {
                                Some(good) => {
                                    let box_ = Affine::translate(-52.0, -52.0);
                                    p.transformed(box_, |p| flying(p, good, vec2(104.0, 104.0), you));
                                }
                                None => {
                                    let box_ = Affine::translate(-60.0, -30.0);
                                    p.transformed(box_, |p| heap(p, vec2(120.0, 60.0), *coins, 1.25));
                                }
                            });
                        });
                    }
                }
            });
        }
        let (things, coins) = &self.got;
        if !things.is_empty() || *coins > 0 {
            let up = 1.0 - eased(ui, t - 0.45, 300.0, Curve::Bezier(0.2, 0.9, 0.3, 1.15));
            strip(ui, "Yours now", things, *coins, up, you);
        }
    }
}

/// Where the hands are: a little under the heads' signs, or where they usually stand.
fn flights(hands: [Place; 2], window: Vec2) -> [Vec2; 2] {
    let or = |p: Place, x: f32| p.map_or(vec2(x * window.x, 0.52 * window.y), |[x, y]| vec2(x, y));
    [or(hands[0], 0.36), or(hands[1], 0.64)]
}

struct Fly {
    up: f32,
    grow: f32,
    turn: f32,
    seen: f32,
}

/// `k`: how much of its flight is over. Up with one curve, down with the other.
fn fly(k: f32, turn: f32) -> Option<Fly> {
    if !(0.0..1.0).contains(&k) {
        return None;
    }
    let seen = (k / 0.12).min((1.0 - k) / 0.12).clamp(0.0, 1.0);
    Some(if k < 0.5 {
        let e = Curve::Bezier(0.1, 0.6, 0.5, 1.0).at(k / 0.5);
        Fly { up: e, grow: 0.3 + 0.8 * e, turn: -turn * (1.0 - e), seen }
    } else {
        let e = Curve::Bezier(0.5, 0.0, 0.9, 0.4).at((k - 0.5) / 0.5);
        Fly { up: 1.0 - e, grow: 1.1 - 0.8 * e, turn: turn * e, seen }
    })
}

/// One word in the big face, over everything: it jumps in.
pub fn word(ui: &mut Ui, t: f32, s: &str, size: f32, top: f32, ink: Color) {
    let k = eased(ui, t, 420.0, Curve::Bezier(0.25, 1.5, 0.4, 1.0));
    let (s, style) = kit::name_big(s, size);
    let el = row().at(0.0, top).width(pct(100.0)).justify(Justify::Center);
    el.scale(0.3 + 0.7 * k).rotate(-4.0 * (1.0 - k)).opacity(k.clamp(0.0, 1.0)).show(ui, |ui| {
        loud(ui, &s, style.line_height(1.0), ink, 7.0);
    });
}

/// What is ours from now on. `low`: so much of it is still under the edge.
pub fn strip(ui: &mut Ui, words: &str, things: &[Good], sum: i64, low: f32, you: &str) {
    let ten = things.len() > 6;
    let form = Form {
        wide: Some(if ten { 92.0 } else { 124.0 }),
        pic: if ten { 68.0 } else { 78.0 },
        face: 50.0,
        text: if ten { 15.0 } else { 18.0 },
        tight: false,
        ..Form::GOT
    };
    let el = row().inset(0.0, Len::Auto, 0.0, 34.0).justify(Justify::Center);
    el.offset(0.0, low * 240.0).show(ui, |ui| {
        let top = if ten { 14.0 } else { 10.0 };
        let all = if ten { col().align(Align::Start) } else { row().align(Align::End) };
        let all =
            all.gap(if ten { 6.0 } else { 12.0 }).pads(20.0, top, 16.0, 16.0).round(8.0).fill(INK.alpha(0.78)).inert();
        all.show(ui, |ui| {
            let title = row().gap(12.0).align(Align::Center).pads(0.0, 0.0, 10.0, 0.0).rigid();
            let title = if ten { title } else { title.align_self(Align::Center) };
            title.show(ui, |ui| {
                kit::sym(ui, Symbol(symbols::LOCKER.0), 34.0, kit::cloth(kit::Tone::Plum));
                line(words, kit::MID.line_height(1.0)).color(kit::CREAM).show(ui);
            });
            let mut rows = things.chunks(if ten { 10 } else { 6 });
            let first = rows.next().unwrap_or(&[]);
            let lay = |ui: &mut Ui, some: &[Good]| {
                for g in some {
                    Stand::new(Id::global(("got", &g.uid)), g, form, you).show(ui);
                }
            };
            if !ten {
                lay(ui, first);
            } else {
                row().gap(6.0).align(Align::End).show(ui, |ui| lay(ui, first));
                for (i, some) in rows.enumerate() {
                    row().key(i).gap(6.0).align(Align::End).show(ui, |ui| lay(ui, some));
                }
            }
            if sum > 0 {
                col().width(124.0).rigid().show(ui, |ui| {
                    ui.canvas(block().height(form.pic), |p, size| heap(p, size, sum, 1.0));
                    col().height(form.face).pad_y(11.0).align(Align::Center).show(ui, |ui| {
                        block().at(0.0, 0.0).size(pct(100.0), 4.0).round(2.0).fill(PAPER_LIP).leaf(ui);
                        coins(ui, sum, kit::words(22.0), kit::CREAM, true);
                    });
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_goes_up_and_comes_down() {
        assert!(fly(-0.1, 24.0).is_none() && fly(1.0, 24.0).is_none());
        let (a, b, c) = (fly(0.0, 24.0).unwrap(), fly(0.5, 24.0).unwrap(), fly(0.999, 24.0).unwrap());
        assert!(a.up < 0.01 && a.seen < 0.01 && (a.turn + 24.0).abs() < 0.1);
        assert!(b.up > 0.99 && (b.grow - 1.1).abs() < 0.01 && b.turn.abs() < 0.1);
        assert!(c.up < 0.02 && c.seen < 0.02 && c.turn > 23.0);
    }
}
