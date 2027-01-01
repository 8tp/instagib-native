//! The gun in our hands, and our beam.

use aim_ui::prelude::*;

use super::rows::{Way, named, pick, slide, switch, way};
use super::{Book, Col, live, percent};
use crate::settings::Settings;
use crate::settings::looks::Side;

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    if b.here() {
        b.group(ui, Col::Left, "", |ui, b| {
            b.row(ui, "live", "", |ui, b| live::street(ui, b, s));
        });
    }
    b.group(ui, Col::Left, "Your beam", |ui, b| {
        let all = [
            (
                "beam-width",
                "Width",
                "beamWidth",
                "width rail trail thick thin laser shot",
                &mut s.beam.width,
                new.beam.width,
            ),
            (
                "beam-glow",
                "Strength",
                "beamGlow",
                "strength rail trail bright glow laser shot too bright",
                &mut s.beam.glow,
                new.beam.glow,
            ),
            (
                "beam-time",
                "Time",
                "beamTime",
                "time rail trail how long stays laser shot",
                &mut s.beam.time,
                new.beam.time,
            ),
        ];
        for (id, name, limits, words, value, first) in all {
            b.row(ui, id, words, |ui, _| {
                slide(name, Way::of(limits, 0.05), first).show(percent).draw(ui, value);
            });
        }
        b.row(ui, "push", "shot pushes the view recoil kick shake camera punch motion sick", |ui, _| {
            switch(ui, "Shot pushes the view", "", &mut s.beam.push, new.beam.push, false);
        });
    });
    b.group(ui, Col::Right, "Gun", |ui, b| {
        let (gun, first) = (&mut s.gun, &new.gun);
        let off = gun.hidden;
        b.row(ui, "gun-side", "side hand left handed right middle center centre quake viewmodel weapon", |ui, _| {
            let all = [(Side::Left, "Left"), (Side::Middle, "Middle"), (Side::Right, "Right")];
            pick(ui, named("Side").off(off), &mut gun.side, first.side, &all);
        });
        b.row(ui, "gun-size", "size viewmodel weapon big small scale", |ui, _| {
            let one = slide("Size", Way::of("gunSize", 0.05), first.size).show(percent);
            one.off(off).draw(ui, &mut gun.size);
        });
        b.row(ui, "gun-hidden", "hide gun viewmodel weapon in the way", |ui, _| {
            switch(ui, "Hide gun", "", &mut gun.hidden, first.hidden, false);
        });
        b.row(ui, "gun-hands", "show hands arms viewmodel", |ui, _| {
            switch(ui, "Show hands", "", &mut gun.hands, first.hands, off);
        });
        b.row(ui, "gun-motion", "movement bob bobbing sway motion viewmodel sick", |ui, _| {
            let one = slide("Movement", way(0.0, 1.0, 0.05), first.motion).show(percent);
            one.off(off).draw(ui, &mut gun.motion);
        });
        b.row(ui, "gun-offset", "position offset x y z viewmodel weapon place", |ui, _| {
            place(ui, &mut gun.offset, first.offset, off);
        });
    });
}

/// Three narrow ones under one name.
fn place(ui: &mut Ui, at: &mut [f64; 3], first: [f64; 3], off: bool) {
    if named("Position").off(off).changed(*at != first).show(ui, |_| {}) {
        *at = first;
    }
    grid(&[Track::Fr(1.0); 3]).gaps(22.0, 0.0).show(ui, |ui| {
        for (value, name) in at.iter_mut().zip(["Sideways", "Height", "Depth"]) {
            // "Reset" is the row's above.
            let first = *value;
            let mut one = slide(name, Way::of("viewmodelOffset", 0.01), first).off(off);
            one.small = true;
            one.draw(ui, value);
        }
    });
}
