//! From how far the stick is pushed to how fast the view turns, as one line. Its two points can be pulled up
//! and down; both are sliders, so keys and a controller move them, too. `src/screens/pad/Curve.tsx`.

use aim_ui::prelude::*;
use ig_pads::Setup;
use ig_pads::stick::{CURVE_AT, CURVES, curve_at, push};

use super::Feel;
use crate::kit::{self, Tone, slab, words};
use crate::options::rows::cloths;

const W: f32 = 500.0;
const H: f32 = 192.0;
const LEFT: f32 = 6.0;
const RIGHT: f32 = 494.0;
const TOP: f32 = 14.0;
const FLOOR: f32 = 186.0;
const STEPS: usize = 48;
/// The four slabs over it, and the gap.
const ABOVE: f32 = 42.0 + 16.0;

pub fn height(wide: f32) -> f32 {
    ABOVE + wide * H / W
}

fn x_of(r: f64) -> f32 {
    LEFT + r as f32 * (RIGHT - LEFT)
}

pub fn view(ui: &mut Ui, id: Id, wide: f32, feel: &Feel, s: &mut Setup) {
    col().width(wide).gap(16.0).show(ui, |ui| {
        grid(&[Track::Fr(1.0); 4]).gaps(10.0, 0.0).show(ui, |ui| {
            for (name, at) in CURVES {
                let on = s.stick.curve == at;
                let tone = if on { Tone::Paper } else { Tone::Plum };
                let one = slab("").key(name).tone(tone).pad(0.0).min_height(42.0).center();
                let r = one.holding(ui, |ui, cloth| {
                    row().gap(7.0).align(Align::Center).show(ui, |ui| {
                        ui.canvas(block().size(32.0, 18.0).inert(), |p, _| small(p, at, cloth.ink));
                        line(name, kit::CONTROL).color(cloth.ink).show(ui);
                    });
                });
                if r.clicked && !on {
                    s.stick.curve = at;
                }
            }
        });
        let k = wide / W;
        block().id(id).size(wide, H * k).round(5.0).fill(cloths().ink.alpha(0.62)).show(ui, |ui| {
            let drawn = *s;
            ui.canvas(block().cover().inert(), |p, _| {
                p.transformed(Affine::scale(k, k), |p| picture(p, feel, &drawn));
            });
            row().at(76.0, 6.0).align(Align::End).inert().show(ui, |ui| {
                let now = format!("{:.0}", feel.speed);
                kit::on_picture(&now, words(46.0)).show(ui);
                kit::on_picture("°/s", kit::LABEL).margin_bottom(7.0).show(ui);
            });
            for i in 0..2 {
                grip(ui, id.child(i), i, k, s);
            }
        });
    });
}

fn small(p: &mut Painter, curve: [f64; 2], ink: Color) {
    // 60 by 34, drawn 32 wide.
    let k = 32.0 / 60.0;
    let at = |i: usize| {
        let r = i as f64 / 16.0;
        vec2(3.0 + r as f32 * 54.0, 31.0 - curve_at(curve, r) as f32 * 28.0) * k
    };
    let points: [Vec2; 17] = std::array::from_fn(at);
    p.strand(&points, 4.5 * k, ink);
}

fn picture(p: &mut Painter, feel: &Feel, s: &Setup) {
    let (st, cream) = (&s.stick, cloths().cream);
    let most = st.turn + st.edge;
    let y = |v: f64| FLOOR - (v / most) as f32 * (FLOOR - TOP);
    let along = |r: f64| x_of(st.dead + r * (st.full - st.dead));
    let points: [Vec2; STEPS + 1] = std::array::from_fn(|i| {
        let r = i as f64 / STEPS as f64;
        vec2(along(r), y(curve_at(st.curve, r) * st.turn))
    });
    // Nothing happens here …
    p.fill(rect(x_of(0.0), TOP - 8.0, x_of(st.dead) - x_of(0.0), FLOOR - TOP + 8.0), Color::hex(0xD9483A).alpha(0.38));
    // … what is under the line …
    let under = points.iter().copied();
    let end = [vec2(x_of(1.0), y(st.turn)), vec2(x_of(1.0), FLOOR), vec2(x_of(st.dead), FLOOR)];
    p.path(&Path::polygon(under.chain(end)), Vec2::ZERO, Ink::Fill, cream.alpha(0.12));
    // … and from here on it is all the way.
    let full = x_of(st.full);
    let mut at = TOP - 8.0;
    while at < FLOOR {
        p.fill(rect(full - 1.25, at, 2.5, 9.0f32.min(FLOOR - at)), kit::YELLOW);
        at += 16.0;
    }
    if st.edge > 0.0 {
        let ink = cream.alpha(0.45);
        let (low, high) = (y(st.turn), y(most));
        let mut at = low;
        while at > high {
            p.fill(rect(full - 1.5, (at - 3.0).max(high), 3.0, 3.0), ink);
            at -= 9.0;
        }
        let mut at = full;
        while at < x_of(1.0) {
            p.fill(rect(at, high - 1.5, 3.0f32.min(x_of(1.0) - at), 3.0), ink);
            at += 9.0;
        }
    }
    let begin = [vec2(x_of(0.0), FLOOR)];
    let last = [vec2(x_of(1.0), y(st.turn))];
    let line: Vec<Vec2> = begin.into_iter().chain(points).chain(last).collect();
    p.strand(&line, 5.0, cream);
    p.fill(rect(0.0, FLOOR + 1.0, W, 2.0), cream.alpha(0.3));
    // Two words, along what they name.
    let style = words(13.0);
    let mut along_it = |text: &str, x: f32| {
        let m = Affine::translate(x - 4.5, FLOOR - 9.0) * Affine::rotate(-std::f32::consts::FRAC_PI_2);
        p.transformed(m, |p| _ = p.number(text, style, vec2(0.0, -4.0), cream.alpha(0.72)));
    };
    if st.dead >= 0.05 {
        along_it("Dead zone", x_of(st.dead / 2.0) + 4.5);
    }
    along_it("Full speed", full - 8.0);
    // Where the stick is now.
    let on = push(feel.sticks[1][0], feel.sticks[1][1], st.dead, st.full) > 0.0;
    let dot = vec2(x_of(feel.far), y(feel.sideways.min(most)));
    p.fill(rect(dot.x - 1.0, dot.y, 2.0, (FLOOR - dot.y).max(0.0)), cream.alpha(0.25));
    let r = rect(dot.x - 10.5, dot.y - 10.5, 21.0, 21.0);
    let edge = Border { width: 3.0, color: cloths().ink };
    p.shape(r, Corners::round(10.5), if on { kit::YELLOW } else { cream }, Some(edge));
}

/// One of the two points, as a slider that stands upright.
fn grip(ui: &mut Ui, id: Id, i: usize, k: f32, s: &mut Setup) {
    let st = s.stick;
    let most = (st.turn + st.edge) as f32;
    let high = FLOOR - st.turn as f32 / most * (FLOOR - TOP);
    let along = x_of(st.dead + CURVE_AT[i] * (st.full - st.dead)) * k;
    let (top, tall) = (high * k, (FLOOR - high) * k);
    let state = ui.peek(id);
    let mut value = st.curve[i];
    const THUMB: f32 = 16.0;
    if let Some(drag) = state.drag {
        value = f64::from(1.0 - (drag.pos.y - THUMB / 2.0) / (tall - THUMB).max(1.0));
    } else if state.focused {
        crate::options::rows::says(ig_pads::place::Press::Change);
        ui.take_key(|key| {
            value += match () {
                () if key.is(NamedKey::ArrowUp) || key.is(NamedKey::ArrowRight) => 0.01,
                () if key.is(NamedKey::ArrowDown) || key.is(NamedKey::ArrowLeft) => -0.01,
                () => return false,
            };
            true
        });
    }
    let value = (value.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    if value != st.curve[i] {
        let [a, b] = st.curve;
        s.stick.curve = if i == 0 { [value, b.max(value)] } else { [a.min(value), value] };
        ui.again();
    }
    let at = (1.0 - s.stick.curve[i] as f32) * (tall - THUMB);
    let el = block().id(id).at(along - 17.0, top).size(34.0, tall).draggable().quiet_focus().cursor(Cursor::Hand);
    ui.canvas(el, |p, _| {
        let r = rect(5.0, at, 24.0, THUMB);
        p.shape(r.translate(vec2(0.0, 4.0)), kit::ROUND, Color::hex(0xC67C00), None);
        p.shape(r, kit::ROUND, kit::YELLOW, None);
        if state.focus_visible {
            crate::options::rows::ring(p, r);
        }
    });
}
