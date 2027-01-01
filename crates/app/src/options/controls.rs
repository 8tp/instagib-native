//! Mouse, view and keys.

use aim_ui::prelude::*;
use ig_sim::constants::M_YAW_DEG;

use super::rows::{Way, named, select, slide, switch, switch_in, way};
use super::{Book, Col, degrees, live, times, typing};
use crate::kit;
use crate::settings::{Action, Keys, Settings};

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    b.group(ui, Col::Left, "Mouse", |ui, b| {
        b.row(ui, "sensitivity", "sensitivity sens cm 360 turn mouse too fast slow speed", |ui, _| {
            let cm = s.cm_for_a_turn();
            let note = if cm < 10.0 { format!("{cm:.1} cm per turn") } else { format!("{cm:.0} cm per turn") };
            let one = slide("Sensitivity", Way::of("sensitivity", 0.01), new.sensitivity).note(&note);
            one.draw(ui, &mut s.sensitivity);
        });
        b.row(
            ui,
            "other-game",
            "same as in sensitivity convert converter from another game cs cs2 csgo counter strike valorant apex \
             quake overwatch cod call of duty fortnite",
            |ui, _| other_game(ui, &mut s.sensitivity),
        );
        b.row(ui, "vertical", "up and down vertical sensitivity y axis", |ui, _| {
            slide("Up and down", Way::of("vertScale", 0.05), new.vertical).show(times).draw(ui, &mut s.vertical);
        });
        b.row(ui, "flip", "flip up and down invert inverted mouse y axis look", |ui, _| {
            switch(ui, "Flip up and down", "", &mut s.flip, new.flip, false);
        });
        b.row(ui, "dpi", "mouse dpi", |ui, _| {
            let id = ui.id("typed");
            if named("Mouse DPI").changed(s.dpi != new.dpi).show(ui, |ui| dpi(ui, id, &mut s.dpi)) {
                s.dpi = new.dpi;
            }
        });
        // The browser has a switch for raw input. Here there is nothing else, and this instead.
        b.row(ui, "polling", "polling rate hz raw input mouse acceleration smoothing", |ui, b| {
            named("Polling rate").note("Raw input is always on").show(ui, |ui| {
                let hz = b.around.mouse_hz;
                let words = hz.map_or("Move the mouse".into(), |hz| format!("{hz:.0} Hz"));
                let ink = if hz.is_some() { kit::palette().cream } else { kit::palette().soft };
                kit::on_picture(&words, kit::LABEL).color(ink).show(ui);
            });
        });
    });
    b.group(ui, Col::Left, "View", |ui, b| {
        if b.here() {
            b.row(ui, "live", "", |ui, b| {
                live::street(ui, b, s);
                block().height(10.0).leaf(ui);
            });
        }
        b.row(ui, "fov", "field of view fov see more wide angle zoomed in motion sick dizzy", |ui, _| {
            slide("Field of view", Way::of("fov", 1.0), new.fov).show(degrees).draw(ui, &mut s.fov);
        });
        b.row(ui, "zoom-fov", "zoom view zoom fov ads scope", |ui, _| {
            slide("Zoom view", Way::of("zoomFov", 1.0), new.zoom_fov).show(degrees).draw(ui, &mut s.zoom_fov);
        });
        b.row(ui, "zoom-sensitivity", "zoom sensitivity ads aim", |ui, _| {
            let one = slide("Zoom sensitivity", way(0.1, 2.0, 0.05), new.zoom_sensitivity);
            one.show(times).draw(ui, &mut s.zoom_sensitivity);
        });
    });
    b.group(ui, Col::Right, "Keys", |ui, b| keys(ui, b, s));
}

/// A whole number, typed, or stepped by 50 with the arrow keys.
fn dpi(ui: &mut Ui, id: Id, value: &mut f64) {
    let [least, most] = crate::settings::range("dpi");
    if ui.focused() == Some(id) {
        let mut by = 0.0;
        ui.take_key(|k| {
            by = f64::from(i8::from(k.is(NamedKey::ArrowUp)) - i8::from(k.is(NamedKey::ArrowDown))) * 50.0;
            by != 0.0
        });
        *value = (*value + by).clamp(least, most);
    }
    typing::number(ui, id, (118.0, 38.0, true), value, &(least..=most), &format!("{value:.0}"));
}

#[derive(serde::Deserialize)]
struct Game {
    label: String,
    /// Degrees for one count at a sensitivity of 1.
    turn: f64,
}

static GAMES: std::sync::LazyLock<Vec<Game>> = std::sync::LazyLock::new(|| crate::settings::content("games"));

/// Which game the number is for.
#[derive(Default)]
struct Other(usize);

fn other_game(ui: &mut Ui, sensitivity: &mut f64) {
    let id = Id::global("other game");
    let mut game = ui.memory::<Other>(id).0;
    let [least, most] = crate::settings::range("sensitivity");
    let choices: Vec<(usize, &str)> = GAMES.iter().enumerate().map(|(i, g)| (i, g.label.as_str())).collect();
    let k = M_YAW_DEG / GAMES[game.min(GAMES.len() - 1)].turn;
    named("Same as in").show(ui, |ui| {
        select(ui, id, &mut game, &choices);
        let mut there = *sensitivity * k;
        let shown = format!("{there:.3}");
        let shown = shown.trim_end_matches('0').trim_end_matches('.');
        if typing::number(ui, id.child("there"), (118.0, 38.0, true), &mut there, &(least * k..=most * k), shown) {
            *sensitivity = ((there / k * 1000.0).round() / 1000.0).clamp(least, most);
        }
    });
    ui.memory::<Other>(id).0 = game;
}

/// In the web game's order, with what people call them.
const KEYS: [(Action, &str, &str); 16] = [
    (Action::Fire, "key-fire", "fire shoot click"),
    (Action::Boost, "key-boost", "boost jump rocket click"),
    (Action::Forward, "key-forward", "move forward"),
    (Action::Back, "key-back", "move back"),
    (Action::Left, "key-left", "strafe left"),
    (Action::Right, "key-right", "strafe right"),
    (Action::Jump, "key-jump", "jump"),
    (Action::Dash, "key-dash", "dash"),
    (Action::Zoom, "key-zoom", "zoom hold"),
    (Action::Scores, "key-scores", "scoreboard"),
    (Action::Chat, "key-chat", "chat"),
    (Action::Taunt, "key-taunt", "taunt equipped emote"),
    (Action::Inspect, "key-inspect", "inspect gun weapon"),
    (Action::View, "key-view", "first or third person drive-in"),
    (Action::Restart, "key-restart", "restart drill training again"),
    (Action::NextSong, "key-song", "next song music"),
];

fn keys(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first();
    for (action, id, words) in KEYS {
        b.row(ui, id, &format!("{words} key bind keyboard mouse button"), |ui, _| {
            let i = action as usize;
            let (first, second) = (s.keys.0[i], new.keys.0[i]);
            // A second key for what one has to hit in time. Others show theirs when they have one.
            let two = matches!(action, Action::Fire | Action::Boost) || first[1].is_some();
            let reset = named(action.words()).low().changed(first != second).show(ui, |ui| {
                for nth in 0..if two { 2 } else { 1 } {
                    key(ui, &mut s.keys, action, nth);
                }
            });
            if reset {
                s.keys.0[i][1] = None;
                s.keys.give(action, 0, second[0]);
                s.keys.give(action, 1, second[1]);
            }
        });
        if action == Action::Jump {
            b.row(ui, "hop", "hold jump to keep hopping bunny hop bhop auto space", |ui, _| {
                switch_in(ui, named("Hold jump to keep hopping").low(), &mut s.hop, new.hop);
            });
        }
    }
}

fn key(ui: &mut Ui, keys: &mut Keys, action: Action, nth: usize) {
    let id = Id::global(("key", action, nth));
    let mut bind = keys.0[action as usize][nth];
    if kit::key(ui, id, &mut bind) {
        keys.give(action, nth, bind);
    }
}
