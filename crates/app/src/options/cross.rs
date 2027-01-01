//! The crosshair, and what rings and flashes round it when a shot hits.

use aim_ui::prelude::*;

use super::color::{color_row, few};
use super::rows::{named, select, slide, switch, way};
use super::{Book, Col, Want, codes, live, picks, small};
use crate::ears::HitSound;
use crate::kit::symbols;
use crate::settings::looks::HitMark;
use crate::settings::{Crosshair, Settings, Shape};

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    b.group(ui, Col::Left, "", |ui, b| {
        b.row(ui, "aim-picture", "crosshair test preview reticle hit marker", |ui, b| {
            live::crosshair_picture(ui, b, s);
        });
        b.row(ui, "aim-shapes", "crosshair shape style gap plus cross dot circle preset", |ui, _| {
            picks::shapes(ui, &mut s.crosshair);
        });
    });
    b.group(ui, Col::Left, "Hit marker", |ui, b| {
        b.row(ui, "hit-mark", "hitmarker shape cross ring dots off", |ui, _| {
            picks::hits(ui, &mut s.hit.mark, &s.hit.color);
        });
        if s.hit.mark != HitMark::Off {
            b.row(ui, "hit-color", "hitmarker color colour", |ui, _| {
                block().height(14.0).leaf(ui);
                few(
                    ui,
                    "hit colour",
                    &mut s.hit.color,
                    &["#ff4d2e", "#ffffff", "#ffe100", "#00e5ff", "#ff2bd6", "#00ff88"],
                );
            });
        }
        b.row(ui, "hit-sound", "hit sound hitsound marker ding tick bell knock", |ui, b| hit_sound(ui, b, s));
    });
    shape(ui, b, &mut s.crosshair);
    b.group(ui, Col::Right, "Color", |ui, b| {
        let c = &mut s.crosshair;
        b.row(ui, "aim-color", "crosshair color colour", |ui, _| {
            few(
                ui,
                "crosshair colour",
                &mut c.color,
                &["#00ff88", "#ffffff", "#ff2bd6", "#ffe100", "#00e5ff", "#ff3b30"],
            );
        });
        b.row(ui, "aim-outline", "crosshair outline border", |ui, _| {
            switch(ui, "Outline", "", &mut c.outline, new.crosshair.outline, false);
        });
        b.row(ui, "aim-outline-width", "crosshair outline width border thickness", |ui, _| {
            let one = slide("Outline width", way(1.0, 4.0, 1.0), new.crosshair.outline_width);
            one.off(!c.outline).draw(ui, &mut c.outline_width);
        });
        b.row(ui, "aim-outline-color", "crosshair outline color colour", |ui, _| {
            color_row(ui, named("Outline color").off(!c.outline), &mut c.outline_color, &new.crosshair.outline_color);
        });
    });
    b.group(ui, Col::Right, "", |ui, b| {
        b.row(ui, "aim-code", "crosshair code share copy paste import export", |ui, b| {
            let c = &mut s.crosshair;
            let code = c.code();
            codes::codes(ui, b, 4.0, || code, |text| Crosshair::from_code(text).map(|new| *c = new).is_some());
        });
    });
}

fn shape(ui: &mut Ui, b: &mut Book, c: &mut Crosshair) {
    let new = Crosshair::default();
    let dot = c.style == Shape::Dot;
    b.group(ui, Col::Right, "Shape", |ui, b| {
        let mut one = |ui: &mut Ui, id, name, words: &str, (least, most), value: &mut f64, first| {
            b.row(ui, id, words, |ui, _| {
                slide(name, way(least, most, 1.0), first).off(dot).draw(ui, value);
            });
        };
        one(ui, "aim-size", "Length", "crosshair length size", (0.0, 30.0), &mut c.size, new.size);
        one(ui, "aim-thickness", "Thickness", "crosshair width", (1.0, 8.0), &mut c.thickness, new.thickness);
        one(ui, "aim-gap", "Gap", "crosshair gap spread", (0.0, 20.0), &mut c.gap, new.gap);
        // "Cross with dot" is a cross with this above 0.
        b.row(ui, "aim-dot", "crosshair center centre dot", |ui, _| {
            let mut value = if dot || c.style == Shape::CrossDot { c.dot.max(c.thickness) } else { c.dot };
            let least = if dot { 1.0 } else { 0.0 };
            let first = if dot { value } else { new.dot };
            if slide("Dot", way(least, 10.0, 1.0), first).draw(ui, &mut value) {
                c.dot = value;
                if dot {
                    c.thickness = c.thickness.min(value.max(1.0));
                } else if c.style == Shape::CrossDot {
                    c.style = Shape::Cross;
                }
            }
        });
    });
}

fn hit_sound(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let before = s.sound.hit;
    let id = ui.id("list");
    let reset = named("Hit sound").changed(before != HitSound::default()).show(ui, |ui| {
        let hear = small("").key("hear").sym(symbols::PLAY).off(before == HitSound::Off);
        if hear.show(ui).clicked {
            b.wants.push(Want::Ring(before, s.sound.kill));
        }
        select(ui, id, &mut s.sound.hit, &HitSound::ALL);
    });
    if reset {
        s.sound.hit = HitSound::default();
    }
    if s.sound.hit != before && s.sound.hit != HitSound::Off {
        b.wants.push(Want::Ring(s.sound.hit, s.sound.kill));
    }
}
