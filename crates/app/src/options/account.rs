//! Who we are, all settings at once, and what Discord shows of us.

use aim_ui::prelude::*;

use super::rows::switch;
use super::{Book, Col, Want, acts, ask, codes, reset, small};
use crate::kit::{self, Tone, symbols};
use crate::menu::Page;
use crate::settings::Settings;

/// "Reset every setting?" is asked.
#[derive(Default)]
struct Asks(bool);

pub fn view(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    b.group(ui, Col::Left, "You", |ui, b| {
        let words = "player name account username guest sign in register log out mail letters gift code redeem email \
                     password delete";
        b.row(ui, "name", words, |ui, b| {
            kit::on_picture(b.around.name.unwrap_or("Guest"), kit::words(40.0)).margin_top(6.0).show(ui);
            acts(ui, 16.0, |ui| {
                let signed = b.around.account;
                // What belongs to an account has a page of its own here.
                let one = if signed { small("Account") } else { small("Sign in").tone(Tone::Yellow) };
                if one.sym(symbols::PERSON).show(ui).clicked {
                    b.wants.push(Want::Open(Page::Account));
                }
                if signed && small("Mail").sym(symbols::MAIL).show(ui).clicked {
                    b.wants.push(Want::Open(Page::Mail));
                }
            });
        });
        b.row(ui, "feedback", "feedback bug report contact help privacy terms data legal", |ui, b| {
            acts(ui, 14.0, |ui| {
                if small("Feedback").sym(symbols::CHAT).show(ui).clicked {
                    b.wants.push(Want::Feedback);
                }
                for (words, path) in [("Privacy", "privacy"), ("Terms", "terms")] {
                    if small(words).key(path).show(ui).clicked {
                        b.wants.push(Want::Browse(format!("{}/{path}", site(&s.server))));
                    }
                }
            });
        });
    });
    b.group(ui, Col::Right, "All settings", |ui, b| {
        b.row(ui, "settings-code", "settings code backup copy paste import export move transfer browser", |ui, _| {
            let code = s.code();
            codes::codes(ui, 6.0, || code, |text| s.with_code(text).map(|new| *s = new).is_some());
        });
        b.row(ui, "reset-all", "reset all settings defaults", |ui, _| {
            let id = Id::global("reset all");
            acts(ui, 10.0, |ui| {
                if small("Reset all").sym(symbols::UNDO).show(ui).clicked {
                    ui.memory::<Asks>(id).0 = true;
                }
            });
            if ui.memory::<Asks>(id).0
                && let Some(yes) = ask(ui, "Reset every setting?", "Reset")
            {
                ui.memory::<Asks>(id).0 = false;
                if yes {
                    reset::all(s);
                }
            }
        });
    });
}

/// The web game of the server we play on.
fn site(server: &str) -> String {
    let host = server.split("://").nth(1).and_then(|s| s.split('/').next()).unwrap_or("instagib.win");
    format!("{}://{host}", if server.starts_with("ws://") { "http" } else { "https" })
}

pub fn discord(ui: &mut Ui, b: &mut Book, s: &mut Settings) {
    let new = Settings::first().discord;
    let shows = &mut s.discord;
    b.group(ui, Col::Left, "On your profile", |ui, b| {
        b.row(ui, "discord-on", "show what you play discord status profile presence", |ui, _| {
            switch(ui, "Show what you play", "", &mut shows.on, new.on, false);
        });
        if shows.on {
            b.row(ui, "discord-game", "mode map and score", |ui, _| {
                switch(ui, "Mode, map and score", "", &mut shows.game, new.game, false);
            });
            b.row(ui, "discord-name", "your name", |ui, _| {
                switch(ui, "Your name", "", &mut shows.name, new.name, false);
            });
            b.row(ui, "discord-join", "friends can join invite", |ui, _| {
                switch(ui, "Friends can join", "", &mut shows.join, new.join, false);
            });
            if shows.join {
                b.row(ui, "discord-private", "private matches too", |ui, _| {
                    switch(ui, "Private matches, too", "", &mut shows.private, new.private, false);
                });
            }
        }
        if b.here() {
            let words = "Join on your profile brings a friend into your match. Never into a ranked one.";
            text(words, kit::TEXT).color(kit::palette().soft).margin_top(8.0).show(ui);
        }
    });
    if b.here() {
        b.group(ui, Col::Right, "What others see", |ui, b| crate::discord::sample(ui, *shows, b.around.name));
    }
}
