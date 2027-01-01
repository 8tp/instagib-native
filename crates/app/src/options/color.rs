//! Colours to pick: a slab in the colour itself, and what opens when it is pressed. A browser shows its own
//! window there; here it is the one that the web game has for controllers (`src/pad/Painting.tsx`), which
//! works with everything one can hold.

use aim_ui::prelude::*;

use super::rows::{Row, Way, cloths, ring, thumb};
use crate::kit::{self, Tone, slab, symbols};
use crate::settings::theme::{hex, rgb};

/// Where each name ends, in degrees round the colour wheel.
const HUES: [(f64, &str); 11] = [
    (14.0, "Red"),
    (42.0, "Orange"),
    (68.0, "Yellow"),
    (94.0, "Lime"),
    (155.0, "Green"),
    (178.0, "Teal"),
    (198.0, "Cyan"),
    (252.0, "Blue"),
    (290.0, "Purple"),
    (342.0, "Pink"),
    (360.0, "Red"),
];

/// As people say it: "Dark blue". `colorName` in `src/kit/fields.tsx`.
pub fn name_of(color: &str) -> String {
    let [r, g, b] = rgb(color).map(|v| v / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (light, spread) = ((most + least) / 2.0, most - least);
    match () {
        () if light < 0.09 => return "Black".into(),
        () if light > 0.95 => return "White".into(),
        () if spread < 0.07 || spread / most < 0.12 => return if light > 0.86 { "White" } else { "Gray" }.into(),
        () => {}
    }
    let hue = hue_of([r, g, b]);
    let name = HUES.iter().find(|(end, _)| hue <= *end).map_or("Red", |h| h.1);
    match () {
        () if matches!(name, "Orange" | "Red") && light < 0.38 && hue > 8.0 && hue < 45.0 => "Brown".into(),
        () if light < 0.27 => format!("Dark {}", name.to_lowercase()),
        () if light > 0.76 => format!("Light {}", name.to_lowercase()),
        () => name.into(),
    }
}

/// In degrees. 0 for a grey.
fn hue_of([r, g, b]: [f64; 3]) -> f64 {
    let (most, spread) = (r.max(g).max(b), r.max(g).max(b) - r.min(g).min(b));
    let at = match () {
        () if spread == 0.0 => 0.0,
        () if most == r => (g - b) / spread,
        () if most == g => (b - r) / spread + 2.0,
        () => (r - g) / spread + 4.0,
    };
    (at * 60.0 + 360.0) % 360.0
}

/// The ink that reads on a colour.
pub fn ink_on(color: &str) -> Color {
    let [r, g, b] = rgb(color);
    if r * 0.299 + g * 0.587 + b * 0.114 > 118.0 { cloths().ink } else { cloths().cream }
}

pub fn paint_of(color: &str) -> Color {
    Color::parse(color).unwrap_or(Color::hex(0))
}

/// Hue 0 to 360, strength and brightness 0 to 100, and back: `src/pad/color.ts`.
fn hsv(color: &str) -> [f64; 3] {
    let c = rgb(color).map(|v| v / 255.0);
    let (most, least) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    let strong = if most > 0.0 { (most - least) / most * 100.0 } else { 0.0 };
    [hue_of(c).round(), strong.round(), (most * 100.0).round()]
}

fn of_hsv([h, s, v]: [f64; 3]) -> String {
    let at = |n: f64| {
        let k = (n + h / 60.0) % 6.0;
        v / 100.0 * (1.0 - s / 100.0 * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0
    };
    hex([at(5.0), at(3.0), at(1.0)])
}

/// What the three tracks say while the window is open: a grey has no hue of its own, and keeps the one it was
/// left at.
#[derive(Default)]
struct Mixing {
    open: bool,
    at: [f64; 3],
    color: String,
}

/// What stands on a slab in a colour.
#[derive(Clone, Copy, PartialEq)]
pub enum Words<'a> {
    /// One of a few colours: a tick when it is the chosen one.
    None,
    Left(&'a str),
    /// A part that has this colour, with a frame round it when it is the chosen one.
    Middle(&'a str),
}

/// A slab in a colour, with its own lip.
pub fn swatch(ui: &mut Ui, id: Id, el: El, color: &str, words: Words, on: bool) -> Response {
    let (face, state) = (paint_of(color), ui.peek(id));
    let sink = ui.animate(id.child("sink"), if state.pressed { 5.0 } else { 0.0 }, Motion::curve(100.0, Curve::OUT));
    ig_pads::place::control(id);
    let r = el.id(id).rigid().clickable().quiet_focus().show(ui, |ui| {
        ui.canvas(block().cover().inert(), |p, size| {
            let r = size.to_rect();
            let shade =
                Shadow { offset: vec2(0.0, 10.0), blur: 18.0, spread: 0.0, color: Color::hex(0x1E0E2A).alpha(0.3) };
            p.shadow(r, kit::ROUND, shade);
            p.shape(r.translate(vec2(0.0, 5.0)), kit::ROUND, face.mix(Color::hex(0x241630), 0.45), None);
            p.shape(r.translate(vec2(0.0, sink)), kit::ROUND, face, None);
            if state.focus_visible {
                ring(p, r);
            } else if on && matches!(words, Words::Middle(_)) {
                let edge = Border { width: 4.0, color: cloths().cream };
                p.shape(r.inset(-7.0), Corners::round(12.0), Fill::None, Some(edge));
            }
        });
        let ink = ink_on(color);
        let inside = row().cover().offset(0.0, sink).pad_x(14.0).align(Align::Center).inert();
        match words {
            Words::None if on => {
                _ = inside.center().show(ui, |ui| {
                    icon(symbols::CHECK.0[3], 25.0).color(ink).show(ui);
                })
            }
            Words::None => {}
            Words::Left(words) => _ = inside.show(ui, |ui| _ = line(words, kit::CONTROL).color(ink).show(ui)),
            Words::Middle(words) => {
                _ = inside.pad_x(0.0).center().show(ui, |ui| _ = line(words, kit::CONTROL).color(ink).show(ui));
            }
        }
    });
    if r.clicked {
        ui.cue(Cue::Select);
    }
    r
}

/// Pressed, it opens three tracks: colour, how strong, how bright. `words`: instead of the colour's name.
pub fn color(ui: &mut Ui, id: Id, width: f32, value: &mut String, words: Option<&str>) -> bool {
    let before = value.clone();
    let own = name_of(value);
    let words = words.map_or(Words::Left(&own), Words::Middle);
    let r = swatch(ui, id, row().width(width).min_height(38.0), value, words, false);
    let mut mixing = std::mem::take(ui.memory::<Mixing>(id.child("mixing")));
    if r.clicked {
        mixing = Mixing { open: !mixing.open, at: hsv(value), color: value.clone() };
    }
    if mixing.open {
        if *value != mixing.color {
            (mixing.at, mixing.color) = (hsv(value), value.clone());
        }
        let place = Place::Beside { anchor: id, side: Side::Below, align: 1.0, gap: 14.0 };
        ui.float(id.child("window"), Level::Popover, place, true, |ui| {
            if ui.take_key(|k| k.is(NamedKey::Escape)) || ui.pressed_outside() {
                mixing.open = false;
                return;
            }
            window(ui, &mut mixing);
        });
        if !mixing.open {
            ui.again();
        }
        value.clone_from(&mixing.color);
    }
    *ui.memory::<Mixing>(id.child("mixing")) = mixing;
    *value != before
}

fn window(ui: &mut Ui, m: &mut Mixing) {
    let el = col().width(420.0).pad(18.0).gap(12.0).round(8.0).fill(cloths().panel);
    el.shadow(Shadow::glow(40.0, Color::hex(0x1E0E2A).alpha(0.6))).block_pointer().show(ui, |ui| {
        block().height(54.0).round(5.0).fill(paint_of(&m.color)).leaf(ui);
        let [h, s, v] = m.at;
        let at = |h, s, v| paint_of(&of_hsv([h, s, v]));
        let wheel: [(f32, Color); 7] =
            std::array::from_fn(|i| (i as f32 / 6.0, at(i as f64 * 60.0 % 360.0, 100.0, 100.0)));
        type Track<'a> = (&'a str, f64, &'a [(f32, Color)]);
        let all: [Track; 3] = [
            ("Color", 360.0, &wheel),
            ("Strong", 100.0, &[(0.0, at(h, 0.0, v)), (1.0, at(h, 100.0, v))]),
            ("Bright", 100.0, &[(0.0, Color::hex(0)), (1.0, at(h, s, 100.0))]),
        ];
        for (i, (name, most, stops)) in all.into_iter().enumerate() {
            row().key(name).gap(14.0).align(Align::Center).show(ui, |ui| {
                line(name, kit::CONTROL).color(cloths().cream).width(64.0).show(ui);
                let id = ui.id(("mix", i));
                if painted(ui, id, Way { least: 0.0, most, step: 1.0 }, &mut m.at[i], stops) {
                    m.color = of_hsv(m.at);
                }
            });
        }
        row().justify(Justify::End).margin_top(4.0).show(ui, |ui| {
            if slab("Done").tone(Tone::Yellow).small().style(kit::CONTROL).min_height(38.0).show(ui).clicked {
                m.open = false;
            }
        });
    });
}

/// A track whose slot shows what one gets there.
pub fn painted(ui: &mut Ui, id: Id, way: Way, value: &mut f64, stops: &[(f32, Color)]) -> bool {
    let mut changed = false;
    row().height(34.0).expand(1.0).show(ui, |ui| {
        ui.canvas(block().inset(0.0, 12.0, 0.0, 12.0).inert(), |p, size| {
            p.gradient(size.to_rect(), kit::ROUND, 90.0, stops);
        });
        changed = thumb(ui, id, way, value);
    });
    changed
}

/// A colour in a row.
pub fn color_row(ui: &mut Ui, r: Row, value: &mut String, first: &str) {
    let id = ui.id(("color", r.name));
    if r.changed(!value.eq_ignore_ascii_case(first)).show(ui, |ui| _ = color(ui, id, 210.0, value, None)) {
        *value = first.into();
    }
}

/// A few to take at once, and "Any".
pub fn few(ui: &mut Ui, key: &str, value: &mut String, colors: &[&str]) {
    row().key(key).gap(10.0).pads(0.0, 4.0, 0.0, 14.0).show(ui, |ui| {
        for c in colors {
            let on = value.eq_ignore_ascii_case(c);
            let id = ui.id((key, *c));
            if swatch(ui, id, row().size(58.0, 38.0), c, Words::None, on).clicked {
                *value = (*c).into();
            }
        }
        let id = ui.id((key, "any"));
        color(ui, id, 66.0, value, Some("Any"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_have_the_names_people_give_them() {
        for (color, name) in [
            ("#ff2bd6", "Pink"),
            ("#000000", "Black"),
            ("#ffffff", "White"),
            ("#00ff88", "Green"),
            ("#808080", "Gray"),
            ("#5a3010", "Brown"),
            ("#000060", "Dark blue"),
            ("#ffc0ff", "Light pink"),
        ] {
            assert_eq!(name_of(color), name, "{color}");
        }
        for color in ["#ff2bd6", "#123456", "#00ff88"] {
            let back = rgb(&of_hsv(hsv(color)));
            assert!(back.iter().zip(rgb(color)).all(|(a, b)| (a - b).abs() < 4.0), "{color}");
        }
    }
}
