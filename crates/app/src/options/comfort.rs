//! What makes it easier on the eyes and the stomach, and how others look.

use aim_ui::prelude::*;

use super::color::color_row;
use super::rows::{Way, named, slide, switch};
use super::{Book, Col, live};
use crate::settings::Settings;

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    b.group(ui, Col::Left, "Motion", |ui, b| {
        b.row(ui, "calm", "reduced effects shake flash explosions epilepsy sick dizzy", |ui, _| {
            switch(ui, "Reduced effects", "No shake, no flashes", &mut s.calm, new.calm, false);
        });
    });
    b.group(ui, Col::Left, "Drive-in", |ui, b| {
        b.row(ui, "hall", "games hall plaza machines slots casino gambling cards hide close", |ui, _| {
            switch(ui, "Games hall", "Off: its shutters are down", &mut s.hall, new.hall, false);
        });
    });
    b.group(ui, Col::Right, "Other players", |ui, b| {
        b.row(ui, "enemy-picture", "enemy outline preview", |ui, _| live::enemy(ui, s));
        let (o, first) = (&mut s.others, &new.others);
        b.row(
            ui,
            "enemy-bright",
            "one bright color enemy enemies glow colorblind colour blind visibility cant see find spot",
            |ui, _| switch(ui, "One bright color", "", &mut o.bright, first.bright, false),
        );
        b.row(ui, "enemy-color", "their color enemy enemies colour", |ui, _| {
            color_row(ui, named("Their color").off(!o.bright), &mut o.color, &first.color);
        });
        b.row(ui, "enemy-outline", "outline enemy enemies visibility colorblind cant see find spot", |ui, _| {
            switch(ui, "Outline", "", &mut o.outline, first.outline, false);
        });
        b.row(ui, "enemy-outline-color", "outline color enemy enemies colour", |ui, _| {
            color_row(ui, named("Outline color").off(!o.outline), &mut o.outline_color, &first.outline_color);
        });
        b.row(ui, "enemy-outline-width", "outline width enemy enemies thickness", |ui, _| {
            let one = slide("Outline width", Way::of("enemyOutlineWidth", 0.5), first.outline_width);
            one.off(!o.outline).draw(ui, &mut o.outline_width);
        });
        b.row(ui, "parting", "parting shots shot killcam death screen effect cosmetic killed kill crack", |ui, _| {
            switch(ui, "Parting Shots", "Off: a red edge", &mut o.parting, first.parting, s.calm)
        });
    });
}
