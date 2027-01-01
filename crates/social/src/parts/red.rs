//! What is gone for good is red, and asks once more.

use aim_ui::prelude::*;
use ig_shell::kit::{self, CREAM, ROUND, Slab};

const FACE: Color = Color::hex(0xC03E2F);
const LIT: Color = Color::hex(0xCF4A3A);
const LIP: Color = Color::hex(0x7D2116);

/// How long "Sure?" waits for the second press.
const WAITS: f64 = 3.0;

/// A red slab. The kit has none.
pub struct Red<'a> {
    id: Id,
    label: &'a str,
    small: bool,
    tall: bool,
    off: bool,
    busy: bool,
}

pub fn red<'a>(key: &str, label: &'a str) -> Red<'a> {
    red_at(Id::global(("people-red", key)), label)
}

fn red_at(id: Id, label: &str) -> Red<'_> {
    Red { id, label, small: false, tall: false, off: false, busy: false }
}

impl Red<'_> {
    pub fn small(mut self, yes: bool) -> Self {
        self.small = yes;
        self
    }
    /// The one a form is sent with.
    pub fn tall(mut self) -> Self {
        self.tall = true;
        self
    }
    pub fn off(mut self, yes: bool) -> Self {
        self.off = yes;
        self
    }
    pub fn busy(mut self, yes: bool) -> Self {
        self.busy = yes;
        self
    }

    pub fn show(self, ui: &mut Ui) -> bool {
        let id = self.id;
        if self.off {
            kit::slab(self.label).id(id).off(true).show(ui);
            return false;
        }
        let state = ui.peek(id);
        let (lip, high, style) = match () {
            _ if self.small => (5.0, 38.0, kit::CONTROL),
            _ if self.tall => (7.0, 62.0, kit::LABEL_L),
            _ => (7.0, 46.0, kit::LABEL),
        };
        let down = f32::from(u8::from(self.busy || state.pressed));
        let way = if down > 0.0 { 80.0 } else { 120.0 };
        let sink = ui.animate(id.child("sink"), down * lip, Motion::curve(way, Curve::OUT));
        let lit = (state.hovered || state.pressed) && !self.busy;
        let face = ui.animate_color(id.child("face"), if lit { LIT } else { FACE }, Motion::linear(90.0));
        let mut el = row().id(id).min_height(high).rigid().quiet_focus().align(Align::Stretch);
        if self.tall {
            el = el.expand(1.0);
        }
        if !self.busy {
            el = el.clickable();
        }
        let r = el.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let r = size.to_rect();
                let dark = Color::hex(0x1E0E2A).alpha(0.3);
                p.shadow(r, ROUND, Shadow { offset: vec2(0.0, 2.0 * lip), ..Shadow::glow(3.6 * lip, dark) });
                p.shape(r.translate(vec2(0.0, lip)), ROUND, LIP, None);
                p.shape(r.translate(vec2(0.0, sink)), ROUND, face, None);
                if state.focus_visible {
                    let edge = Border { width: 4.0, color: CREAM };
                    p.shape(r.translate(vec2(0.0, sink)).inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
                }
            });
            let inner = row().gap(11.0).pad_x(14.0).expand(1.0).center().offset(0.0, sink);
            inner.show(ui, |ui| {
                line(self.label, style).color(CREAM).show(ui);
            });
        });
        if r.clicked {
            ui.cue(Cue::Select);
        }
        r.clicked
    }
}

/// Until when it asks.
#[derive(Default)]
struct Asks(f64);

/// A slab that turns into a red "Sure?" and does it at the second press.
pub fn sure(ui: &mut Ui, id: Id, small: bool, plain: Slab<'_>) -> bool {
    let now = ui.now();
    let until = ui.memory::<Asks>(id).0;
    if now < until {
        ui.wake_at(until);
        let yes = red_at(id, "Sure?").small(small).show(ui);
        if yes {
            ui.memory::<Asks>(id).0 = 0.0;
        }
        return yes;
    }
    if plain.id(id).show(ui).clicked {
        ui.memory::<Asks>(id).0 = now + WAITS;
        ui.again();
    }
    false
}

/// A slab in one of the colours to choose from.
pub fn swatch(ui: &mut Ui, key: &str, color: Color, on: bool) -> bool {
    const LIP: f32 = 5.0;
    let id = Id::global(("people-swatch", key));
    let state = ui.peek(id);
    let down = f32::from(u8::from(state.pressed && !on));
    let sink = ui.animate(id.child("sink"), down * LIP, Motion::curve(100.0, Curve::OUT));
    let el = row().id(id).size(53.0, 52.0).rigid().quiet_focus().clickable();
    let r = el.show(ui, |ui| {
        ui.canvas(block().cover(), |p, size| {
            let r = size.to_rect();
            let dark = Color::hex(0x1E0E2A).alpha(0.3);
            p.shadow(r, ROUND, Shadow { offset: vec2(0.0, 2.0 * LIP), ..Shadow::glow(3.6 * LIP, dark) });
            p.shape(r.translate(vec2(0.0, LIP)), ROUND, color.mix(super::INK, 0.45), None);
            p.shape(r.translate(vec2(0.0, sink)), ROUND, color, None);
            if state.focus_visible {
                let edge = Border { width: 4.0, color: CREAM };
                p.shape(r.translate(vec2(0.0, sink)).inset(-9.0), Corners::round(14.0), Fill::None, Some(edge));
            }
        });
        if on {
            row().cover().center().offset(0.0, sink).show(ui, |ui| {
                icon(kit::symbols::CHECK.0[0], 27.0).color(super::INK).show(ui);
            });
        }
    });
    if r.clicked {
        ui.cue(Cue::Select);
    }
    r.clicked
}
