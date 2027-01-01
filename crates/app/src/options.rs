//! The settings: tabs down the side, two columns beside them, and everything takes effect at once.

use aim_ui::prelude::*;
use ig_sim::constants::M_YAW_DEG;

use crate::hud::crosshair;
use crate::kit::{self, slab, symbols};
use crate::settings::{Action, Frames, Settings};
use crate::ship::{Press, State};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Controls,
    Crosshair,
    Video,
    Hud,
    Sound,
    Discord,
    About,
}

/// Degrees for one count at a sensitivity of 1 in other games. `src/settings/other-games.ts`.
const GAMES: [(usize, &str); 4] = [(0, "CS2, Apex, Quake"), (1, "Valorant"), (2, "Overwatch, CoD"), (3, "Fortnite")];
const TURNS: [f64; 4] = [0.022, 0.07, 0.0066, 0.005555];

const COLORS: [u32; 9] = [0x00FF88, 0xFFFFFF, 0xFFE14A, 0xFF9A2E, 0xFF4D2E, 0xFF5AD1, 0xB98CFF, 0x4AD7FF, 0x0C0C0E];

/// `name`: ours, as others know it.
pub fn view(
    ui: &mut Ui,
    tab: &mut Tab,
    s: &mut Settings,
    mouse_hz: Option<f64>,
    name: Option<&str>,
    ship: &State,
) -> Option<Press> {
    let at = kit::room(ui);
    let tabs = [
        (Tab::Controls, symbols::MOUSE, "Controls"),
        (Tab::Crosshair, symbols::CROSS, "Crosshair"),
        (Tab::Video, symbols::SCREEN, "Video"),
        (Tab::Hud, symbols::BRUSH, "HUD"),
        (Tab::Sound, symbols::SOUND, "Sound"),
        (Tab::Discord, symbols::PEOPLE, "Discord"),
        (Tab::About, symbols::TAG, "About"),
    ];
    let mut pressed = None;
    block().at(at.edge, 112.0).show(ui, |ui| _ = kit::side_tabs(ui, tab, &tabs));
    let foot = row().inset(at.edge, Len::Auto, Len::Auto, 44.0);
    foot.show(ui, |ui| {
        if slab("Reset page").small().style(kit::CONTROL).min_height(38.0).show(ui).clicked {
            reset(*tab, s);
        }
    });
    let page = col().key(*tab).inset(at.edge + 252.0, 98.0, at.edge - 14.0, 0.0);
    page.scroll_y().fade_edges(0.0, 14.0, 0.0, 96.0).pads(0.0, 14.0, 14.0, 100.0).show(ui, |ui| {
        grid(&[Track::Fr(500.0), Track::Fr(516.0)]).gaps(84.0, 26.0).show(ui, |ui| match tab {
            Tab::Controls => controls(ui, s, mouse_hz),
            Tab::Crosshair => cross(ui, s),
            Tab::Video => video(ui, s),
            Tab::Hud => hud(ui, s),
            Tab::Sound => sound(ui, s),
            Tab::Discord => discord(ui, s, name),
            Tab::About => pressed = about(ui, s, ship),
        });
    });
    pressed
}

fn reset(tab: Tab, s: &mut Settings) {
    let new = Settings::default();
    match tab {
        Tab::Controls => {
            (s.sensitivity, s.vertical, s.flip, s.dpi) = (new.sensitivity, new.vertical, new.flip, new.dpi);
            (s.zoom_sensitivity, s.hop, s.keys) = (new.zoom_sensitivity, new.hop, new.keys);
        }
        Tab::Crosshair => s.crosshair = new.crosshair,
        Tab::Video => {
            (s.fov, s.zoom_fov, s.frames, s.limit) = (new.fov, new.zoom_fov, new.frames, new.limit);
            (s.fine, s.calm, s.fullscreen) = (new.fine, new.calm, new.fullscreen);
        }
        Tab::Hud => (s.names, s.speed, s.numbers) = (new.names, new.speed, new.numbers),
        Tab::Sound => {
            (s.volume, s.effects, s.announcer, s.captions) = (new.volume, new.effects, new.announcer, new.captions);
        }
        Tab::Discord => s.discord = new.discord,
        Tab::About => s.updates = new.updates,
    }
}

fn group(ui: &mut Ui, name: &str, rows: impl FnOnce(&mut Ui)) {
    col().key(name).show(ui, |ui| {
        kit::on_picture(name, kit::GROUP).margin_bottom(9.0).show(ui);
        rows(ui);
    });
}

fn note(ui: &mut Ui, words: &str) {
    text(words, kit::TEXT).color(kit::palette().soft).margin_top(8.0).show(ui);
}

/// Which game the number is for.
#[derive(Default)]
struct Other(usize);

fn controls(ui: &mut Ui, s: &mut Settings, mouse_hz: Option<f64>) {
    group(ui, "Mouse", |ui| {
        let cm = format!("{:.0} cm per turn", s.cm_for_a_turn());
        let two = |v: f64| format!("{v:.2}");
        kit::slide("Sensitivity", 0.1..=10.0).step(0.01).words(two).note(cm).show(ui, &mut s.sensitivity);
        kit::set_row(ui, "Same as in", 51.0, |ui| {
            let id = Id::global("other game");
            let mut game = ui.memory::<Other>(id).0;
            kit::select(ui, id, 210.0, &mut game, &GAMES);
            ui.memory::<Other>(id).0 = game;
            let k = M_YAW_DEG / TURNS[game];
            let mut there = s.sensitivity * k;
            let shown = format!("{:.3}", there);
            let shown = shown.trim_end_matches('0').trim_end_matches('.');
            let range = 0.1 * k..=10.0 * k;
            if kit::typed(ui, id.child("there"), (118.0, 38.0, true), &mut there, &range, shown) {
                s.sensitivity = (there / k * 1000.0).round() / 1000.0;
            }
        });
        let times = |v: f64| format!("{v:.2}x");
        kit::slide("Up and down", 0.3..=2.0).step(0.01).words(times).show(ui, &mut s.vertical);
        kit::slide("While zoomed", 0.3..=2.0).step(0.01).words(times).show(ui, &mut s.zoom_sensitivity);
        kit::switch(ui, "Flip up and down", &mut s.flip);
        kit::set_row(ui, "Mouse DPI", 51.0, |ui| {
            let shown = format!("{:.0}", s.dpi);
            kit::typed(ui, Id::global("dpi"), (118.0, 38.0, true), &mut s.dpi, &(100.0..=36_000.0), &shown);
        });
        kit::set_row(ui, "Polling rate", 51.0, |ui| {
            let words = mouse_hz.map_or("Move the mouse".into(), |hz| format!("{hz:.0} Hz"));
            let ink = if mouse_hz.is_some() { kit::palette().cream } else { kit::palette().soft };
            kit::on_picture(&words, kit::LABEL).color(ink).show(ui);
        });
        note(ui, "Raw input is always on.");
    });
    group(ui, "Keys", |ui| {
        for action in [
            Action::Fire,
            Action::Boost,
            Action::Forward,
            Action::Back,
            Action::Left,
            Action::Right,
            Action::Jump,
            Action::Dash,
            Action::Zoom,
            Action::Scores,
            Action::Chat,
        ] {
            kit::set_row(ui, action.words(), 43.5, |ui| {
                let mut keys = s.keys.0[action as usize];
                row().gap(8.0).show(ui, |ui| {
                    for (nth, bind) in keys.iter_mut().enumerate() {
                        let id = Id::global(("key", action, nth));
                        if kit::key(ui, id, bind) {
                            s.keys.set(action, nth, *bind);
                        }
                    }
                });
            });
            if action == Action::Jump {
                kit::switch_in(ui, "Hold jump to keep hopping", 43.5, &mut s.hop);
            }
        }
    });
}

fn video(ui: &mut Ui, s: &mut Settings) {
    let degrees = |v: f64| format!("{v:.0}°");
    group(ui, "View", |ui| {
        kit::slide("Field of view", 60.0..=110.0).words(degrees).show(ui, &mut s.fov);
        kit::slide("While zoomed", 20.0..=85.0).words(degrees).show(ui, &mut s.zoom_fov);
        kit::switch(ui, "Full screen", &mut s.fullscreen);
    });
    group(ui, "Picture", |ui| {
        kit::set_row(ui, "Frames", 51.0, |ui| {
            let kinds =
                [(Frames::Free, None, "All"), (Frames::Screen, None, "G-Sync"), (Frames::VSync, None, "V-Sync")];
            kit::pick(ui, &mut s.frames, &kinds);
        });
        if s.frames == Frames::Free {
            let most = |v: f64| if v < 30.0 { "No limit".into() } else { format!("{v:.0} fps") };
            kit::slide("At most", 0.0..=1000.0).step(10.0).words(most).show(ui, &mut s.limit);
        }
        kit::switch(ui, "Fine picture", &mut s.fine);
        kit::switch(ui, "Calm effects", &mut s.calm);
        note(ui, "Calm effects: no shake, no kick and no flashes.");
    });
}

fn hud(ui: &mut Ui, s: &mut Settings) {
    group(ui, "In a match", |ui| {
        kit::switch(ui, "Names over players", &mut s.names);
        kit::switch(ui, "Your speed", &mut s.speed);
        kit::switch(ui, "Frames and ping", &mut s.numbers);
    });
}

fn sound(ui: &mut Ui, s: &mut Settings) {
    let volume = |ui: &mut Ui, name: &str, value: &mut f64| {
        let mut percent = (*value * 100.0).round();
        let words = |v: f64| if v < 0.5 { "Off".into() } else { format!("{v:.0}%") };
        if kit::slide(name, 0.0..=100.0).words(words).show(ui, &mut percent) {
            *value = percent / 100.0;
        }
    };
    group(ui, "Volume", |ui| {
        volume(ui, "Everything", &mut s.volume);
        volume(ui, "Match", &mut s.effects);
        volume(ui, "Announcer", &mut s.announcer);
        kit::switch(ui, "Show the words", &mut s.captions);
        note(ui, "Without the announcer a short chord tells of a medal.");
    });
}

fn discord(ui: &mut Ui, s: &mut Settings, name: Option<&str>) {
    let shows = &mut s.discord;
    group(ui, "On your profile", |ui| {
        kit::switch(ui, "Show what you play", &mut shows.on);
        if shows.on {
            kit::switch(ui, "Mode, map and score", &mut shows.game);
            kit::switch(ui, "Your name", &mut shows.name);
            kit::switch(ui, "Friends can join", &mut shows.join);
            if shows.join {
                kit::switch(ui, "Private matches, too", &mut shows.private);
            }
        }
        note(ui, "Join on your profile brings a friend into your match. Never into a ranked one.");
    });
    group(ui, "What others see", |ui| crate::discord::sample(ui, *shows, name));
}

/// Which version this is, what is new in it, and what the game keeps and owes.
fn about(ui: &mut Ui, s: &mut Settings, ship: &State) -> Option<Press> {
    let mut pressed = None;
    let mut button = |ui: &mut Ui, row: &str, press: Press, name: &str| {
        kit::set_row(ui, row, 51.0, |ui| {
            if slab(name).small().style(kit::CONTROL).min_height(38.0).show(ui).clicked {
                pressed = Some(press);
            }
        });
    };
    group(ui, "Version", |ui| {
        match ship.press {
            Some((press, name)) => button(ui, &ship.line, press, name),
            None => kit::set_row(ui, &ship.line, 51.0, |_| {}),
        }
        kit::switch(ui, "New versions come by themselves", &mut s.updates);
        for line in &ship.news {
            note(ui, line);
        }
    });
    group(ui, "This game", |ui| {
        button(ui, "Whose work is in it", Press::Licences, "Licences");
        button(ui, "Notes of crashes", Press::Notes, "Show the folder");
        note(ui, "They stay on this computer. Nothing is sent.");
    });
    pressed
}

fn cross(ui: &mut Ui, s: &mut Settings) {
    let c = &mut s.crosshair;
    group(ui, "Crosshair", |ui| {
        // In the size it has in a match, on something bright and something dark.
        col().height(268.0).round(5.0).clip().show(ui, |ui| {
            kit::image(ui, block().cover(), "nuketown");
            ui.canvas(block().cover(), |p, size| {
                crosshair(p, vec2((size.x / 2.0).round(), (size.y / 2.0).round()), c);
            });
        });
    });
    group(ui, "Shape", |ui| {
        kit::set_row(ui, "Colour", 51.0, |ui| {
            row().gap(8.0).show(ui, |ui| {
                for hex in COLORS {
                    let id = Id::global(("colour", hex));
                    let ours = Color::parse(&c.color).is_some_and(|own| own.to_hex() == hex);
                    let around = if ours { kit::CREAM } else { Color::TRANSPARENT };
                    let el = row().id(id).size(38.0, 38.0).round(7.0).center().fill(around).clickable();
                    let r = el.show(ui, |ui| {
                        block().size(30.0, 30.0).round(4.0).fill(Color::hex(hex)).inert().leaf(ui);
                    });
                    if r.clicked {
                        c.color = format!("#{hex:06x}");
                    }
                }
            });
        });
        for (name, value, most) in [
            ("Length", &mut c.size, 30.0),
            ("Thickness", &mut c.thickness, 10.0),
            ("Gap", &mut c.gap, 30.0),
            ("Dot", &mut c.dot, 8.0),
        ] {
            kit::slide(name, 0.0..=most).step(0.5).show(ui, value);
        }
        kit::switch(ui, "Outline", &mut c.outline);
    });
}
