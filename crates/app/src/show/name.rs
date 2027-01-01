//! The name at the end of an intro, which comes down on the picture like a stamp: `ui/IntroName.tsx` and
//! `intro-name.css`.

use aim_ui::prelude::*;

use crate::kit;

const INK: Color = Color::hex(0x241630);
/// Behind it, so that it reads on anything.
const DARK: Color = Color::hex(0x140A1E);
/// Soft ones in each other, which make half of it dark in the middle, 0.3 a little less than half way out,
/// and nothing at the edge: how large each is, and how dark.
const SHADES: [[f32; 2]; 5] = [[0.91, 0.1], [0.73, 0.111], [0.54, 0.125], [0.34, 0.143], [0.11, 0.167]];
/// How far the jolt throws it, each at a share of its time: in letters of the page.
const JOLT: [[f32; 3]; 5] =
    [[0.0, 0.0, 0.0], [0.12, -0.5, 0.42], [0.34, 0.26, -0.22], [0.6, -0.1, 0.08], [1.0, 0.0, 0.0]];
const LETTER: f32 = 21.0;

/// `since` it began to fall, in seconds.
pub fn stamp(ui: &mut Ui, name: &str, right: bool, since: f32) {
    if since < 0.0 {
        return;
    }
    let window = ui.window();
    let u = (window.x / 100.0).min(window.y * 0.01778);
    let long = name.chars().count().max(5) as f32;
    let size = (15.5 * u).min(104.0 * u / long);
    let small = kit::words(2.5 * u).line_height(1.0);

    let (written, style) = kit::name_big(name, size);
    let id = ui.res.text.shape(&[(&written, style)]);
    let wide = ui.res.text.measure(id, f32::INFINITY, 0).x;
    let (high, line) = (size * 0.95, 3.2 * u);
    let (w, h) = (wide.max(12.0 * 2.5 * u * 0.62), high + line);
    let edge = 5.4 * u;
    let [x, y] = jolt((since - 0.1) / 0.3).map(|v| v * LETTER);
    let at = vec2(if right { window.x - edge - w } else { edge } + x, window.y - 5.5 * u - h + y);

    let dark = (since / 0.16).min(1.0);
    ui.canvas(block().cover().inert(), |p, _| {
        // It fades from the middle to its edge.
        let all = rect(at.x - 9.0 * u, at.y - 4.0 * u, w + 18.0 * u, h + 10.0 * u);
        for [share, much] in SHADES {
            let (wide, high) = (all.w * share, all.h * share);
            let one = rect(all.center().x - wide / 2.0, all.center().y - high / 2.0, wide, high);
            p.shadow(one, Corners::round(high / 2.0), Shadow::glow(0.1 * all.h, DARK.alpha(much * dark)));
        }
    });
    let side = if right { Align::End } else { Align::Start };
    col().at(at.x, at.y).width(w).align(side).inert().show(ui, |ui| {
        let t = ((since - 0.2) / 0.16).clamp(0.0, 1.0);
        let out = 1.0 - (1.0 - t) * (1.0 - t);
        let of = row()
            .height(line)
            .align(Align::Start)
            .pads(0.35 * u, 0.0, 0.0, 0.0)
            .opacity(out)
            .offset(0.0, 0.8 * 2.5 * u * (1.0 - out));
        of.show(ui, |ui| {
            let around = Shadow { spread: 0.09 * 2.5 * u, ..Shadow::glow(0.0, INK) };
            let below = Shadow { offset: vec2(0.0, 0.15 * 2.5 * u), ..Shadow::glow(0.0, INK) };
            line_of("Play of the game", small).shadow(around).shadow(below).show(ui);
        });
        let t = (since / 0.11).clamp(0.0, 1.0);
        let grow = 2.6 - 1.6 * bezier([0.5, 0.0, 1.0, 0.6], t);
        // It grows around a place of its own, a little above its foot.
        let off = vec2(-0.1 * wide, 0.2 * high) * (1.0 - grow);
        let name = row().height(high).scale(grow).offset(off.x, off.y).opacity((t / 0.35).min(1.0));
        name.show(ui, |ui| {
            let under = |k: f32| Shadow { offset: vec2(0.0, k * size), ..Shadow::glow(0.0, INK) };
            line_of(&written, style.line_height(0.95)).shadow(under(0.075)).shadow(under(0.045)).show(ui);
        });
    });
}

fn line_of(s: &str, style: TextStyle) -> Text<'_> {
    text(s, style).color(kit::palette().cream).max_lines(1)
}

fn jolt(t: f32) -> [f32; 2] {
    let Some(i) = JOLT.windows(2).position(|w| (w[0][0]..w[1][0]).contains(&t)) else { return [0.0; 2] };
    let (a, b) = (JOLT[i], JOLT[i + 1]);
    let k = (t - a[0]) / (b[0] - a[0]);
    [a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}

/// `cubic-bezier` of a style sheet.
fn bezier([ax, ay, bx, by]: [f32; 4], x: f32) -> f32 {
    let on = |a: f32, b: f32, t: f32| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..16 {
        let t = (low + high) / 2.0;
        if on(ax, bx, t) < x { low = t } else { high = t }
    }
    on(ay, by, (low + high) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_falls_as_the_style_sheet_says() {
        assert_eq!((jolt(-1.0), jolt(0.0), jolt(1.0)), ([0.0; 2], [0.0; 2], [0.0; 2]));
        assert!((jolt(0.12)[0] + 0.5).abs() < 1e-4 && (jolt(0.34)[1] + 0.22).abs() < 1e-4);
        let fall = |t| bezier([0.5, 0.0, 1.0, 0.6], t);
        assert!(fall(0.0) < 1e-3 && fall(1.0) > 0.999 && (bezier([0.25, 0.25, 0.75, 0.75], 0.3) - 0.3).abs() < 1e-3);
        // Slow first, and then down.
        assert!(fall(0.5) < 0.3);
    }
}
