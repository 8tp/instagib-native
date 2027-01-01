//! The shader effects every renderer knows. Draw them with `Painter::effect`, or as a node
//! with the functions below. Colours and numbers mean what each comment says.

use super::list::EffectId;
use crate::color::Color;
use crate::ui::Ui;
use crate::ui::node::El;
use std::panic::Location;

/// A band of light `a` at the cut's angle. `params`: place from 0 to 1, width in pixels.
pub const SHEEN: EffectId = EffectId(0);
/// Fine noise in colour `a`. `params`: speed in changes per second, 0 stands still.
pub const GRAIN: EffectId = EffectId(1);
/// An ordered dither from `a` at the bottom to `b` at the top. `params`: cell size in pixels,
/// where the middle lies from 0 to 1, how soft the change is.
pub const DITHER: EffectId = EffectId(2);
/// Horizontal lines in colour `a`. `params`: pixels from line to line, thickness, speed.
pub const SCAN_LINES: EffectId = EffectId(3);

pub(crate) const BUILT_IN: [&str; 4] = [
    include_str!("../gpu/sheen.wgsl"),
    include_str!("../gpu/grain.wgsl"),
    include_str!("../gpu/dither.wgsl"),
    include_str!("../gpu/scan.wgsl"),
];

/// Draws an effect as a node. With `runs` the UI asks for a frame after every frame.
#[track_caller]
pub fn effect(ui: &mut Ui, el: El, id: EffectId, params: [f32; 4], a: Color, b: Color, runs: bool) {
    let corners = el.deco.corners;
    let node = el.resolve_id(ui, Location::caller());
    if runs && !ui.reduced_motion() {
        ui.keep_animating();
    }
    ui.canvas(crate::ui::node::Widget::id(el, node), |p, size| {
        p.effect(id, size.to_rect(), corners, params, a, b);
    });
}
