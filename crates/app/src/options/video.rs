//! The picture: three looks to start from, the map's colours, the screen and the effects.

use aim_ui::prelude::*;

use super::color::color_row;
use super::rows::{Row, flip, named, pick, slide, switch, track, way};
use super::{Book, Col, Pass, columns, list_id, live, own, percent, picks, scroll};
use crate::settings::{Frames, Settings};

/// The street stays at the top while the rows beside and under it go by, so that a change is seen.
pub fn page(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    const GAP: f32 = 24.0;
    const TOP: f32 = 12.0;
    let (looks, left) = (Id::global("video looks"), Id::global("video left"));
    let gone = ui.scroll_state(list_id()).offset.y;
    let above = ui.rect_of(looks).map_or(127.0, |r| r.h) + GAP;
    let wide = ui.rect_of(left).map_or(500.0, |r| r.w);
    let high = wide * 9.0 / 16.0;
    scroll(ui, |ui| {
        b.pass = Pass::Draw(Col::Both);
        col().id(looks).margin_bottom(GAP).show(ui, |ui| view(ui, b, s));
        columns(ui, [500.0, 516.0], 84.0, |ui, at| {
            b.pass = Pass::Draw(at);
            if at == Col::Right {
                return view(ui, b, s);
            }
            block().id(left).height(high).leaf(ui);
            // What is under the street by now is not there: neither seen nor pressed.
            let under = (gone - above).max(0.0);
            let soft = if under > 0.0 { 22.0 } else { 0.0 };
            col().offset(0.0, under).fade_edges(0.0, soft, 0.0, 0.0).show(ui, |ui| {
                col().offset(0.0, -under).gap(26.0).show(ui, |ui| view(ui, b, s));
            });
        });
    });
    let y = (TOP + above - gone).max(TOP);
    let over = col().at(16.0, y).width(wide).inert();
    over.show(ui, |ui| live::street(ui, b, s));
}

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = &s.first_here();
    b.group(ui, Col::Both, "", |ui, b| {
        let words = "look preset pretty clean fast quality lag slow fps performance low spec potato best competitive";
        b.row(ui, "looks", words, |ui, _| picks::looks(ui, s));
    });
    b.group(ui, Col::Left, "Map", |ui, b| {
        let words = "colors colours flat painted solid plain textures walls floor own ink paper clay frost chalk iris \
                     too bright dark cant see enemies ratz fullbright";
        b.row(ui, "map-colors", words, |ui, _| picks::maps(ui, s));
        if s.walls.flat {
            if s.walls.colors == "own" {
                b.row(ui, "map-own", "own colors walls floor ceiling edges", |ui, _| own::view(ui, s));
            }
            b.row(ui, "map-light", "light and shade shadow too dark bright", |ui, _| {
                let one = slide("Light and shade", way(0.0, 1.0, 0.05), new.walls.light).show(percent);
                one.draw(ui, &mut s.walls.light);
            });
        } else {
            b.row(ui, "map-bright", "brightness world light too dark bright gamma fullbright", |ui, _| {
                let one = slide("Brightness", way(0.0, 1.0, 0.05), new.walls.bright).show(percent);
                one.draw(ui, &mut s.walls.bright);
            });
            b.row(ui, "map-tint", "tint world color colour", |ui, _| {
                color_row(ui, named("Tint"), &mut s.walls.tint, &new.walls.tint);
            });
        }
    });
    b.group(ui, Col::Right, "Screen", |ui, b| screen(ui, b, s, new));
    b.group(ui, Col::Right, "Effects", |ui, b| effects(ui, b, s, new));
}

fn screen(ui: &mut Ui, b: &mut Book, s: &mut Settings, new: &Settings) {
    b.row(ui, "scale", "resolution render scale quality sharp blurry pixelated lag slow fps", |ui, _| {
        let one = slide("Resolution", way(0.5, 2.0, 0.05), new.picture.scale).show(percent);
        one.draw(ui, &mut s.picture.scale);
    });
    b.row(ui, "fullscreen", "full screen window", |ui, _| {
        switch(ui, "Full screen", "", &mut s.fullscreen, new.fullscreen, false);
    });
    // The browser has a list of limits. What a screen and a card can do is ours.
    b.row(ui, "frames", "frames frame limit rate fps vsync gsync freesync unlimited cap tearing", |ui, _| {
        let all = [(Frames::Free, "All"), (Frames::Screen, "G-Sync"), (Frames::VSync, "V-Sync")];
        pick(ui, named("Frames"), &mut s.frames, new.frames, &all);
    });
    if s.frames == Frames::Free {
        b.row(ui, "limit", "frame limit rate fps at most cap unlimited", |ui, _| {
            let most = |v: f64| if v < 30.0 { "No limit".into() } else { format!("{v:.0} fps") };
            slide("At most", way(0.0, 1000.0, 10.0), new.limit).show(most).draw(ui, &mut s.limit);
        });
    }
}

fn effects(ui: &mut Ui, b: &mut Book, s: &mut Settings, new: &Settings) {
    b.row(ui, "auto", "automatic quality graphics performance fps", |ui, _| {
        let was = s.automatic();
        let mut on = was;
        switch(ui, "Automatic quality", "", &mut on, was, false);
        match on {
            true if !was => s.automate(),
            false if was => s.picture.auto = Some(false),
            _ => {}
        }
    });
    let simple = !s.fine;
    b.row(
        ui,
        "simple",
        "simple graphics fast mode low spec performance slow computer laptop lag stutter choppy fps",
        |ui, _| {
            let mut on = simple;
            switch(ui, "Simple graphics", "", &mut on, !new.fine, false);
            s.fine = !on;
        },
    );
    let (p, first, flat) = (&mut s.picture, &new.picture, s.walls.flat);
    if simple {
        b.row(ui, "plain-water", "plain water pool no graphics chip performance slow computer lag", |ui, _| {
            switch(ui, "Plain water", "", &mut p.plain_water, first.plain_water, false);
        });
    }
    b.row(ui, "shadows", "shadows lag", |ui, _| {
        switch(ui, "Shadows", "", &mut p.shadows, first.shadows, simple);
    });
    b.row(ui, "smooth", "smooth edges anti-aliasing antialiasing smaa jagged pixels", |ui, _| {
        switch(ui, "Smooth edges", "", &mut p.smooth, first.smooth, simple);
    });
    b.row(ui, "corners", "dark corners vignette", |ui, _| {
        switch(ui, "Dark corners", "", &mut p.corners, first.corners, simple || flat);
    });
    b.row(ui, "bloom", "bloom glow intensity strength too bright lag", |ui, _| {
        let (on, strength) = (ui.id("on"), ui.id("strength"));
        let changed = (p.bloom, p.bloom_strength) != (first.bloom, first.bloom_strength);
        let one: Row = named("Bloom").off(simple).changed(changed);
        let reset = one.show(ui, |ui| {
            if p.bloom && !simple {
                row().width(180.0).rigid().show(ui, |ui| {
                    track(ui, strength, way(0.0, 1.5, 0.05), &mut p.bloom_strength, false);
                });
            }
            flip(ui, on, &mut p.bloom, simple);
        });
        if reset {
            (p.bloom, p.bloom_strength) = (first.bloom, first.bloom_strength);
        }
    });
    let amount = [(false, "All"), (true, "Less")];
    b.row(ui, "others-shots", "shots of others other players beams effects distracting lag", |ui, _| {
        pick(ui, named("Shots of others"), &mut p.less_shots, first.less_shots, &amount);
    });
    b.row(ui, "kill-effects", "kill effects kills explosion sparks parts paint blood gibs distracting lag", |ui, _| {
        pick(ui, named("Kill effects"), &mut p.less_kills, first.less_kills, &amount);
    });
}
