//! Volumes, music and the announcer.

use aim_ui::prelude::*;
use ig_audio::Mode;

use super::rows::{Way, list, named, select, slide, switch, way};
use super::{Book, Col, Want, percent, small};
use crate::kit::symbols;
use crate::settings::Settings;

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    let hundred = way(0.0, 1.0, 0.01);
    b.group(ui, Col::Left, "Volume", |ui, b| {
        b.row(ui, "volume", "everything master volume loud quiet mute sound", |ui, _| {
            slide("Everything", hundred, new.volume).show(percent).draw(ui, &mut s.volume);
        });
        b.row(ui, "effects", "game sounds sfx effects volume loud quiet mute", |ui, _| {
            slide("Game sounds", hundred, new.effects).show(percent).draw(ui, &mut s.effects);
        });
        b.row(ui, "kill-volume", "your kills kill sound volume loud quiet explosion burst", |ui, _| {
            let one = slide("Your kills", Way::of("killVolume", 0.05), new.sound.kill).show(percent);
            one.draw(ui, &mut s.sound.kill);
        });
        b.row(ui, "announcer-volume", "announcer voice volume loud quiet mute", |ui, _| {
            let one = slide("Announcer", hundred, new.announcer).show(percent);
            one.off(!s.speaks).draw(ui, &mut s.announcer);
        });
        b.row(ui, "menu-sounds", "menu sounds ui click hover interface", |ui, _| {
            switch(ui, "Menu sounds", "", &mut s.sound.pages, new.sound.pages, false);
        });
    });
    b.group(ui, Col::Right, "Music", |ui, b| {
        b.row(ui, "music", "songs soundtrack on off everywhere menus match", |ui, _| {
            let all = [(Mode::All, "Everywhere"), (Mode::Menu, "Menus"), (Mode::Off, "Off")];
            list(ui, named("Songs"), &mut s.sound.music, new.sound.music, &all);
        });
        let off = s.sound.music == Mode::Off;
        b.row(ui, "music-volume", "volume songs loud quiet", |ui, _| {
            let one = slide("Volume", hundred, new.sound.music_volume).show(percent);
            one.off(off).draw(ui, &mut s.sound.music_volume);
        });
        b.row(ui, "shuffle", "shuffle songs random order", |ui, _| {
            switch(ui, "Shuffle", "", &mut s.sound.shuffle, new.sound.shuffle, off);
        });
        b.row(ui, "tunes", "win and lose tunes match end victory defeat", |ui, _| {
            let off = s.sound.music != Mode::All;
            switch(ui, "Win and lose tunes", "", &mut s.sound.tunes, new.sound.tunes, off);
        });
    });
    b.group(ui, Col::Right, "Announcer", |ui, b| {
        b.row(ui, "voice", "voice pack on off mute", |ui, b| voice(ui, b, s));
        b.row(ui, "captions", "show the words captions subtitles deaf text", |ui, _| {
            switch(ui, "Show the words", "", &mut s.captions, new.captions, false);
        });
    });
}

#[derive(serde::Deserialize)]
struct Voice {
    id: String,
    name: String,
}

static VOICES: std::sync::LazyLock<Vec<Voice>> = std::sync::LazyLock::new(|| crate::settings::content("voices"));

fn voice(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    // Those that are there; all there are where nobody says so.
    let own: Vec<(&str, &str)> = match b.around.voices {
        [] => VOICES.iter().map(|v| (v.id.as_str(), v.name.as_str())).collect(),
        some => some.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect(),
    };
    const OFF: usize = usize::MAX;
    let choices: Vec<(usize, &str)> = own.iter().enumerate().map(|(i, v)| (i, v.1)).chain([(OFF, "Off")]).collect();
    // One there is no more stands for the first.
    let now = own.iter().position(|v| v.0 == s.sound.voice).unwrap_or(0);
    let mut chosen = if s.speaks { now } else { OFF };
    let (before, id) = (chosen, ui.id("list"));
    let changed = !s.speaks || s.sound.voice != new.sound.voice;
    let reset = named("Voice").changed(changed).show(ui, |ui| {
        if small("").key("hear").pad(10.0).sym(symbols::PLAY).off(!s.speaks).show(ui).clicked {
            b.wants.push(Want::Taste(s.sound.voice.clone()));
        }
        select(ui, id, &mut chosen, &choices);
    });
    if reset {
        s.speaks = new.speaks;
        s.sound.voice.clone_from(&new.sound.voice);
    } else if chosen != before {
        s.speaks = chosen != OFF;
        if let Some(v) = own.get(chosen) {
            s.sound.voice = v.0.to_owned();
        }
    }
}
