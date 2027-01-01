//! What is picked from pictures: the three looks, the colours of maps, the shape of the crosshair and of the
//! hit marker. `settings-picks.tsx` and `settings-parts.tsx` of the web game.

use std::sync::LazyLock;

use aim_ui::prelude::*;
use serde::Deserialize;

use super::color::paint_of;
use super::rows::{card, cloths};
use crate::hud::crosshair;
use crate::kit;
use crate::settings::flat::{self, FLAT, Flat};
use crate::settings::looks::{HitMark, Picture};
use crate::settings::{Crosshair, Settings, Shape};

// --- pretty, clean, fast

/// A handful of settings at once. Everything stays free to change afterwards, and what is yours, colours,
/// crosshair and keys, is never touched. Nobody sees more of an enemy with any of them.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Look {
    id: String,
    low_spec: bool,
    plain_water: bool,
    map_style: Option<String>,
    bloom: bool,
    bloom_intensity: f64,
    shadows: bool,
    antialias: bool,
    vignette: bool,
    beam_width: f64,
    push: String,
    other_shots: String,
    kill_fx: String,
    /// The fewest and the most pixels for one of the screen's.
    least: f64,
    most: f64,
}

static LOOKS: LazyLock<Vec<Look>> = LazyLock::new(|| crate::settings::content("looks"));

impl Look {
    fn put(&self, s: &mut Settings) {
        s.fine = !self.low_spec;
        s.walls.flat = self.map_style.as_deref() == Some("flat");
        s.picture = Picture {
            auto: s.picture.auto,
            scale: s.picture.scale.clamp(self.least, self.most),
            plain_water: self.plain_water,
            shadows: self.shadows,
            smooth: self.antialias,
            corners: self.vignette,
            bloom: self.bloom,
            bloom_strength: self.bloom_intensity,
            less_shots: self.other_shots == "less",
            less_kills: self.kill_fx == "less",
        };
        (s.beam.width, s.beam.push) = (self.beam_width, self.push == "on");
    }

    /// The simple graphics turn the effects off themselves, so what they are set to does not count there.
    fn is(&self, s: &Settings) -> bool {
        let p = &s.picture;
        let effects = self.low_spec
            || (p.plain_water == self.plain_water
                && p.shadows == self.shadows
                && p.smooth == self.antialias
                && p.corners == self.vignette
                && p.bloom == self.bloom
                && p.bloom_strength == self.bloom_intensity);
        effects
            && s.fine != self.low_spec
            && s.walls.flat == (self.map_style.as_deref() == Some("flat"))
            && s.beam.width == self.beam_width
            && s.beam.push == (self.push == "on")
            && p.less_shots == (self.other_shots == "less")
            && p.less_kills == (self.kill_fx == "less")
    }
}

pub fn looks(ui: &mut Ui, s: &mut Settings) {
    grid(&[Track::Fr(1.0); 3]).gaps(18.0, 18.0).show(ui, |ui| {
        for look in LOOKS.iter() {
            let name = match look.id.as_str() {
                "pretty" => "Pretty",
                "clean" => "Clean",
                _ => "Fast",
            };
            let on = look.is(s);
            let taken = card(ui, col().key(&look.id).height(121.0), on, |ui, ink| {
                col().expand(1.0).height(121.0).pads(5.0, 5.0, 5.0, 5.0).show(ui, |ui| {
                    let el = block().height(78.0).round(3.0).clip();
                    el.show(ui, |ui| {
                        // A band of it, a little under the middle.
                        let id = ui.id("band");
                        let wide = ui.rect_of(id).map_or(345.0, |r| r.w);
                        let high = wide * 270.0 / 480.0;
                        let up = (high - 78.0) * 0.62;
                        kit::image(ui, block().id(id).at(0.0, -up).width(pct(100.0)).height(high), &path(&look.id));
                    });
                    row().expand(1.0).center().show(ui, |ui| _ = line(name, kit::LABEL).color(ink).show(ui));
                });
            });
            if taken {
                look.put(s);
            }
        }
    });
}

fn path(id: &str) -> String {
    format!("settings/{id}")
}

// --- the colours of maps

/// A corner of a street in four colours, with somebody in it, drawn in 120 by 68.
fn scene(p: &mut Painter, size: Vec2, c: &Flat, light: f32, around: Option<Color>) {
    thread_local! {
        static PARTS: [Path; 11] = [
            "M0 4 36 19V41L0 57z",
            "M36 24H88V41H36z",
            "M120 2 88 17V41l32 15z",
            "M0 57 36 41H88l32 15V68H0z",
            "M0 57 36 41H60L30 68H0z",
            "M74 46 80 42H101L99 46z",
            "M74 46H99V59H74z",
            "M99 46 101 42V53L99 59z",
            "M74 46H99V48H74zM99 46 101 42V44L99 48z",
            "M36 41H88V42H36z",
            "M54 34.5a3 3 0 0 1 6 0v2l3 2-1 7h-2l-.5 9H55l-.5-9h-2l-1-7 2.5-2z",
        ]
        .map(Path::svg);
    }
    let k = (size.x / 120.0).max(size.y / 68.0);
    let at = Affine::translate((size.x - 120.0 * k) / 2.0, (size.y - 68.0 * k) / 2.0) * Affine::scale(k, k);
    let [walls, floor, ceiling, details] = [&c.walls, &c.floor, &c.ceiling, &c.details].map(|c| paint_of(c));
    let sides = paint_of(&flat::sides(c));
    let dim = |a: f32| Color::hex(0).alpha(a * light);
    p.fill(size.to_rect(), ceiling);
    p.transformed(at, |p| {
        PARTS.with(|[left, far, right, ground, shade, top, front, side, edges, line, robot]| {
            let mut draw = |path: &Path, ink: Color| p.path(path, Vec2::ZERO, Ink::Fill, ink);
            [left, far, right].into_iter().for_each(|path| draw(path, walls));
            draw(left, dim(0.3));
            draw(far, dim(0.12));
            draw(ground, floor);
            draw(shade, dim(0.22));
            draw(top, floor);
            draw(front, sides);
            draw(side, sides);
            draw(side, dim(0.4));
            draw(edges, details);
            draw(line, details.alpha(0.5));
            draw(robot, Color::hex(0x5A86B0));
            if let Some(ink) = around {
                p.path(robot, Vec2::ZERO, Ink::RoundStroke(1.6), ink);
            }
        });
    });
}

pub fn maps(ui: &mut Ui, s: &mut Settings) {
    let around = s.others.outline.then(|| paint_of(&s.others.outline_color));
    let light = s.walls.light as f32;
    let now = if s.walls.flat { s.walls.colors.clone() } else { "painted".to_owned() };
    // Their own, or what they come from: the ones that are chosen.
    let own = s.walls.own.clone().unwrap_or_else(|| flat::colors(s));
    let fair = flat::fair(&own, s);
    let mut take = None;
    grid(&[Track::Fr(1.0); 4]).gaps(12.0, 16.0).pads(0.0, 6.0, 0.0, 12.0).show(ui, |ui| {
        let mut one = |ui: &mut Ui, id: &str, name: &str, colors: Option<&Flat>| {
            let taken = card(ui, col().key(("map", id)).height(109.0), id == now, |ui, ink| {
                col().expand(1.0).height(109.0).pads(5.0, 5.0, 5.0, 5.0).show(ui, |ui| {
                    match colors {
                        Some(c) => {
                            let el = block().height(68.0).round(3.0).clip().inert();
                            ui.canvas(el, |p, size| {
                                p.clipped(size.to_rect(), Corners::round(3.0), |p| scene(p, size, c, light, around));
                            });
                        }
                        // A piece of it at its own size.
                        None => {
                            _ = block().height(68.0).round(3.0).clip().show(ui, |ui| {
                                let el = block().at(-120.0, -125.0).size(480.0, 270.0);
                                kit::image(ui, el, &path("pretty"));
                            })
                        }
                    }
                    row().expand(1.0).center().show(ui, |ui| _ = line(name, kit::CONTROL).color(ink).show(ui));
                });
            });
            if taken {
                take = Some(id.to_owned());
            }
        };
        one(ui, "painted", "Painted", None);
        for f in &FLAT.sets {
            one(ui, &f.id, &f.name, Some(&f.colors));
        }
        one(ui, "own", "Own", Some(&fair));
    });
    match take.as_deref() {
        None => {}
        Some("painted") => s.walls.flat = false,
        Some(id) => {
            if id == "own" {
                s.walls.own = Some(own);
            }
            (s.walls.flat, s.walls.colors) = (true, id.to_owned());
        }
    }
}

// --- crosshairs

/// What each card is chosen for, what it sets, and how it is drawn on it.
pub fn shapes(ui: &mut Ui, c: &mut Crosshair) {
    let cross = matches!(c.style, Shape::Cross | Shape::CrossDot);
    let first = Crosshair::default();
    let of = |style, size, thickness, gap, dot| Crosshair { style, size, thickness, gap, dot, ..first.clone() };
    let all = [
        ("Gap", cross && c.gap > 0.0, of(Shape::Cross, 6.0, 2.0, 4.0, 0.0), of(Shape::Cross, 12.0, 4.0, 8.0, 0.0)),
        ("Plus", cross && c.gap == 0.0, of(Shape::Cross, 8.0, 2.0, 0.0, 0.0), of(Shape::Cross, 20.0, 4.0, 0.0, 0.0)),
        ("Dot", c.style == Shape::Dot, of(Shape::Dot, 0.0, 2.0, 0.0, 3.0), of(Shape::Dot, 6.0, 2.0, 4.0, 6.0)),
        (
            "Circle",
            c.style == Shape::Circle,
            of(Shape::Circle, 6.0, 2.0, 4.0, 0.0),
            of(Shape::Circle, 8.0, 4.0, 7.0, 0.0),
        ),
    ];
    let mut take = None;
    cards(ui, 30.0, all.map(|(name, on, to, shown)| (name, on, (to, shown))), |ui, ink, (to, shown), taken| {
        let look = Crosshair { outline: false, color: format!("#{:06x}", ink.to_hex()), ..shown.clone() };
        if let Some(ui) = ui {
            ui.canvas(block().size(60.0, 48.0).inert(), |p, size| crosshair(p, size.to_rect().center(), &look));
        }
        if taken {
            take = Some(to.clone());
        }
    });
    if let Some(Crosshair { style, size, thickness, gap, dot, .. }) = take {
        *c = Crosshair { style, size, thickness, gap, dot, ..c.clone() };
    }
}

/// Four cards beside each other, 94 high, each with something drawn and its name. `each` draws, or hears that
/// the card was taken.
fn cards<T>(
    ui: &mut Ui,
    above: f32,
    all: [(&str, bool, T); 4],
    mut each: impl FnMut(Option<&mut Ui>, Color, &T, bool),
) {
    grid(&[Track::Fr(1.0); 4]).gaps(12.0, 12.0).margin_top(above).show(ui, |ui| {
        for (name, on, one) in &all {
            let taken = card(ui, col().key(*name).height(94.0), *on, |ui, ink| {
                col().expand(1.0).height(94.0).align(Align::Center).pads(0.0, 14.0, 0.0, 0.0).show(ui, |ui| {
                    row().height(47.0).center().show(ui, |ui| each(Some(ui), ink, one, false));
                    line(name, kit::LABEL).color(ink).show(ui);
                });
            });
            if taken {
                each(None, cloths().ink, one, true);
            }
        }
    });
}

/// Round the crosshair when a shot of ours hits, in a square of 80. `HitMark` in `src/screens/match/Hud.tsx`.
pub fn hit_mark(p: &mut Painter, middle: Vec2, size: f32, shape: HitMark, color: Color) {
    let k = size / 80.0;
    let at = Affine::translate(middle.x - size / 2.0, middle.y - size / 2.0) * Affine::scale(k, k);
    let dark = kit::NIGHT;
    p.transformed(at, |p| match shape {
        HitMark::Off => {}
        HitMark::Cross => {
            for (wide, ink) in [(9.0, dark), (5.0, color)] {
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let at = |far: f32| vec2(40.0 + x * far, 40.0 + y * far);
                    p.line(at(19.0), at(9.0), wide, ink);
                }
            }
        }
        HitMark::Ring => {
            for (wide, ink) in [(9.0, dark), (5.0, color)] {
                let r = 31.0 + wide / 2.0;
                let around = rect(40.0 - r, 40.0 - r, 2.0 * r, 2.0 * r);
                p.shape(around, Corners::round(r), Fill::None, Some(Border { width: wide, color: ink }));
            }
        }
        HitMark::Dots => {
            for (wide, ink) in [(14.0, dark), (10.0, color)] {
                for (x, y) in [(24.0, 24.0), (56.0, 24.0), (24.0, 56.0), (56.0, 56.0)] {
                    let r = wide / 2.0;
                    p.shape(rect(x - r, y - r, wide, wide), Corners::round(r), ink, None);
                }
            }
        }
    });
}

pub fn hits(ui: &mut Ui, mark: &mut HitMark, color: &str) {
    let ink = paint_of(color);
    let all = [("Cross", HitMark::Cross), ("Ring", HitMark::Ring), ("Dots", HitMark::Dots), ("Off", HitMark::Off)];
    let mut take = None;
    cards(ui, 8.0, all.map(|(name, one)| (name, one == *mark, one)), |ui, _, one, taken| {
        if let Some(ui) = ui {
            ui.canvas(block().size(60.0, 48.0).inert(), |p, size| {
                hit_mark(p, size.to_rect().center(), 48.0, *one, ink)
            });
        }
        if taken {
            take = Some(*one);
        }
    });
    *mark = take.unwrap_or(*mark);
}
