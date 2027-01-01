//! Words that stand over a head, with an edge all around them.

use aim_ui::prelude::*;

use super::INK;

/// Where copies of a word lie under it, in parts of its size, and from there the two shadows of each:
/// an edge all around. `--k-tag` of the web game, which has nine shadows; text here has two.
const EDGE: [([f32; 2], [[f32; 2]; 2]); 3] = [
    ([0.07, 0.0], [[-0.14, 0.0], [-0.07, -0.07]]),
    ([0.05, 0.06], [[-0.1, 0.0], [0.0, -0.11]]),
    ([-0.05, -0.05], [[0.0, 0.0], [0.0, 0.0]]),
];

/// Words that stand over a head. `one` shows them in this colour, with these shadows.
#[track_caller]
pub fn tagged(ui: &mut Ui, size: f32, color: Color, one: impl Fn(&mut Ui, Color, [Shadow; 2])) {
    let hard = |[x, y]: [f32; 2]| Shadow { offset: vec2(x, y) * size, ..Shadow::glow(0.0, INK) };
    block().rigid().show(ui, |ui| {
        for (i, ([x, y], more)) in EDGE.into_iter().enumerate() {
            let under = block().key(i).at(0.0, 0.0).offset(x * size, y * size);
            under.show(ui, |ui| one(ui, INK, more.map(hard)));
        }
        one(ui, color, [Shadow::glow(0.3 * size, INK.alpha(0.75)), hard([0.0, 0.09])]);
    });
}

/// The same for one line, no wider than this.
#[track_caller]
pub fn tag(ui: &mut Ui, s: &str, style: TextStyle, color: Color, widest: f32) {
    tagged(ui, style.size, color, |ui, color, [a, b]| {
        line(s, style).color(color).shadow(a).shadow(b).max_width(widest).show(ui);
    });
}
