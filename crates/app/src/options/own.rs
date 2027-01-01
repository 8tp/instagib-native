//! Our own four colours of a flat map, picked on the page: which part, a field of every hue from soft to
//! strong, and how light. The field is painted with what the map gets (own colours stay as fair as the sets,
//! `settings/flat.rs`), so what is under the knob is true. `settings-color.tsx`.

use aim_ui::prelude::*;
use ig_pads::place::Press;

use super::color::{Words, paint_of, painted, swatch};
use super::rows::{ring, says, way};
use crate::kit;
use crate::settings::Settings;
use crate::settings::flat::{self, FLAT, Flat, Part, light_of};
use crate::settings::theme::{Rgb, hex, rgb};

fn strongest(part: Part) -> f64 {
    if part == Part::Details { 255.0 } else { FLAT.strong }
}

/// Hue 0 to 360, strength 0 to 1, light 0 to 255. Less strong where light or dark leaves no room.
fn mix(part: Part, hue: f64, strength: f64, light: f64) -> String {
    let pure: Rgb = [5.0, 3.0, 1.0].map(|n| {
        let k = (n + hue / 60.0) % 6.0;
        1.0 - k.min(4.0 - k).clamp(0.0, 1.0)
    });
    let grey = light_of(pure);
    let tint = pure.map(|v| (v - grey) * strength * strongest(part));
    let most = tint.iter().fold(1.0, |a: f64, b| a.max(*b));
    let least = tint.iter().fold(1.0, |a: f64, b| a.max(-*b));
    let room = ((255.0 - light) / most).min(light / least).min(1.0);
    hex(tint.map(|v| light + v * room))
}

/// None: a grey has no hue.
fn unmix(part: Part, color: &str) -> (Option<f64>, f64, f64) {
    let c = rgb(color);
    let [r, g, b] = c;
    let most = r.max(g).max(b);
    let spread = most - r.min(g).min(b);
    let hue = (spread >= 3.0).then(|| {
        let at = match () {
            () if most == r => (g - b) / spread,
            () if most == g => (b - r) / spread + 2.0,
            () => (r - g) / spread + 4.0,
        };
        (at * 60.0 + 360.0) % 360.0
    });
    (hue, (spread / strongest(part)).min(1.0), light_of(c))
}

/// The part, how wide, the colours around it, and both switches.
type Painted = (Part, u32, Flat, [String; 2], [bool; 2]);

struct Picking {
    part: Part,
    /// The hue of a grey one: where it was left.
    grey: f64,
    /// How light it is stays put while the knob is pulled.
    held: f64,
    /// What the field shows, and for what it was painted.
    field: Vec<Color>,
    key: Option<Painted>,
}

impl Default for Picking {
    fn default() -> Picking {
        Picking { part: Part::Walls, grey: 0.0, held: 0.0, field: Vec::new(), key: None }
    }
}

const WIDE: usize = 60;
const HIGH: usize = 14;

pub fn view(ui: &mut Ui, s: &mut Settings) {
    let id = Id::global("own colours");
    let mut p = std::mem::take(ui.memory::<Picking>(id));
    let picked = s.walls.own.clone().unwrap_or_else(|| flat::colors(s));
    let shown = flat::colors(s);
    col().gap(16.0).pads(0.0, 8.0, 0.0, 6.0).show(ui, |ui| {
        grid(&[Track::Fr(1.0); 4]).gaps(12.0, 0.0).show(ui, |ui| {
            for (part, name) in Part::ALL {
                let id = ui.id(("part", name));
                if swatch(ui, id, row().min_height(38.0), shown.of(part), Words::Middle(name), part == p.part).clicked {
                    p.part = part;
                }
            }
        });
        let (hue, strength, light) = unmix(p.part, shown.of(p.part));
        field(ui, id, &mut p, s, &picked, (hue, strength, light));
        let at = hue.unwrap_or(p.grey);
        let [least, most] = FLAT.range(p.part);
        let stops = [0.0f32, 0.5, 1.0]
            .map(|t| (t, paint_of(&mix(p.part, at, strength, least + (most - least) * f64::from(t)))));
        let mut to = light.round();
        if painted(ui, id.child("light"), way(least, most, 1.0), &mut to, &stops) {
            pick(s, &mut p, &picked, at, strength, to);
        }
    });
    *ui.memory::<Picking>(id) = p;
}

fn pick(s: &mut Settings, p: &mut Picking, picked: &Flat, hue: f64, strength: f64, light: f64) {
    p.grey = hue;
    let mut own = picked.clone();
    own.set(p.part, mix(p.part, hue, strength, light));
    let fair = flat::fair(&own, s);
    own.set(p.part, fair.of(p.part).to_owned());
    s.walls.own = Some(own);
}

fn field(
    ui: &mut Ui,
    id: Id,
    p: &mut Picking,
    s: &mut Settings,
    picked: &Flat,
    (hue, strength, light): (Option<f64>, f64, f64),
) {
    let o = &s.others;
    let key = (
        p.part,
        light.round() as u32,
        picked.clone(),
        [o.outline_color.clone(), o.color.clone()],
        [o.outline, o.bright],
    );
    if p.key.as_ref() != Some(&key) {
        p.field = (0..WIDE * HIGH)
            .map(|i| {
                let (x, y) = ((i % WIDE) as f64 / WIDE as f64, 1.0 - (i / WIDE) as f64 / (HIGH - 1) as f64);
                let mut own = picked.clone();
                own.set(p.part, mix(p.part, x * 360.0, y, light));
                paint_of(flat::fair(&own, s).of(p.part))
            })
            .collect();
        p.key = Some(key);
    }
    let id = id.child("field");
    let state = ui.peek(id);
    let at = hue.unwrap_or(p.grey);
    if let Some(drag) = state.drag {
        if drag.began {
            p.held = light;
        }
        let share = |v: f32, of: f32| f64::from((v / of.max(1.0)).clamp(0.0, 1.0));
        let (x, y) = (share(drag.pos.x, state.rect.w), share(drag.pos.y, state.rect.h));
        let held = p.held;
        pick(s, p, picked, x * 359.9, 1.0 - y, held);
    } else if state.focused {
        says(Press::Change);
        let mut by = (0.0, 0.0);
        ui.take_key(|k| {
            by = match () {
                () if k.is(NamedKey::ArrowLeft) => (-6.0, 0.0),
                () if k.is(NamedKey::ArrowRight) => (6.0, 0.0),
                () if k.is(NamedKey::ArrowUp) => (0.0, 0.08),
                () if k.is(NamedKey::ArrowDown) => (0.0, -0.08),
                () => return false,
            };
            true
        });
        if by != (0.0, 0.0) {
            pick(s, p, picked, (at + by.0 + 360.0) % 360.0, (strength + by.1).clamp(0.0, 1.0), light);
        }
    }
    let shown = paint_of(flat::colors(s).of(p.part));
    let cells = &p.field;
    let el = block().id(id).height(96.0).draggable().quiet_focus().cursor(Cursor::Hand);
    ui.canvas(el, |p, size| {
        // Each cell reaches into the next one, so that they run into each other.
        let (w, h) = (size.x / WIDE as f32, size.y / HIGH as f32);
        p.clipped(size.to_rect(), kit::ROUND, |p| {
            for y in 0..HIGH {
                for x in 0..WIDE {
                    let (here, next) = (cells[y * WIDE + x], cells[y * WIDE + (x + 1) % WIDE]);
                    let r = rect(x as f32 * w, y as f32 * h, w + 0.5, h + 0.5);
                    p.fill(r, Fill::horizontal(here, next));
                }
            }
        });
        let knob = vec2(at as f32 / 360.0 * size.x, (1.0 - strength as f32) * size.y);
        let r = rect(knob.x - 11.0, knob.y - 11.0, 22.0, 22.0);
        p.shadow(
            r,
            kit::ROUND,
            Shadow { offset: vec2(0.0, 3.0), ..Shadow::glow(6.0, Color::hex(0x241630).alpha(0.45)) },
        );
        p.shape(r, kit::ROUND, shown, Some(Border { width: 4.0, color: kit::palette().cream }));
        if state.focus_visible {
            ring(p, size.to_rect());
        }
    });
}
