//! Which version this is, what is new in it, and what the game keeps and owes.

use std::time::{SystemTime, UNIX_EPOCH};

use aim_ui::prelude::*;

use super::rows::{named, switch};
use super::{Book, Col, Want, small};
use crate::kit;
use crate::settings::Settings;
use crate::ship::Press;

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first().updates;
    b.group(ui, Col::Left, "Version", |ui, b| {
        b.row(ui, "version", "version update new build download", |ui, b| {
            let Some(ship) = b.around.ship else { return };
            let wants = &mut b.wants;
            named(&ship.line).show(ui, |ui| {
                if let Some((press, words)) = ship.press
                    && small(words).show(ui).clicked
                {
                    wants.push(Want::Ship(press));
                }
            });
        });
        b.row(ui, "updates", "automatic updates new versions", |ui, _| {
            switch(ui, "New versions come by themselves", "", &mut s.updates, new, false);
        });
        if b.here()
            && let Some(ship) = b.around.ship
        {
            if let Some(at) = ship.answered {
                let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
                quiet(ui, &format!("Last looked {}", ago(now.saturating_sub(at))));
            }
            for words in &ship.news {
                quiet(ui, words);
            }
        }
    });
    b.group(ui, Col::Right, "This game", |ui, b| {
        for (id, name, seek, press, words) in [
            ("licences", "Whose work is in it", "licences open source credits", Press::Licences, "Licences"),
            ("crashes", "Notes of crashes", "crash log folder bug report", Press::Notes, "Show the folder"),
        ] {
            b.row(ui, id, seek, |ui, b| {
                named(name).show(ui, |ui| {
                    if small(words).show(ui).clicked {
                        b.wants.push(Want::Ship(press));
                    }
                });
            });
        }
        if b.here() {
            quiet(ui, "They stay on this computer. Nothing is sent.");
        }
    });
}

fn ago(seconds: u64) -> String {
    match (seconds / 60, seconds / 3600, seconds / 86400) {
        (0, ..) => "just now".into(),
        (minutes @ ..60, ..) => format!("{minutes} min ago"),
        (_, hours @ ..24, _) => format!("{hours} h ago"),
        (.., 1) => "yesterday".into(),
        (.., days) => format!("{days} days ago"),
    }
}

fn quiet(ui: &mut Ui, words: &str) {
    text(words, kit::TEXT).color(kit::palette().soft).margin_top(8.0).show(ui);
}
