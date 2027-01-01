//! "Reset page": what each tab sets, as the game comes.

use ig_pads::{Kind, Setup};

use super::Tab;
use crate::settings::Settings;

pub fn tab(tab: Tab, s: &mut Settings, kind: Kind) {
    let new = Settings::first();
    match tab {
        Tab::Controls => {
            (s.sensitivity, s.vertical, s.flip, s.dpi) = (new.sensitivity, new.vertical, new.flip, new.dpi);
            (s.fov, s.zoom_fov, s.zoom_sensitivity) = (new.fov, new.zoom_fov, new.zoom_sensitivity);
            (s.hop, s.keys) = (new.hop, new.keys);
        }
        // Only the kind that is in the hands.
        Tab::Pad => s.pad = Setup::save(&s.pad, kind, None),
        Tab::Crosshair => {
            s.crosshair.clone_from(&new.crosshair);
            s.hit.clone_from(&new.hit);
            s.sound.hit = new.sound.hit;
        }
        Tab::Video => {
            (s.frames, s.limit, s.fullscreen) = (new.frames, new.limit, new.fullscreen);
            // What the game has picked by itself stays as it picked it.
            let (here, auto) = (s.first_here(), s.picture.auto.filter(|auto| *auto));
            (s.fine, s.picture) = (here.fine, here.picture);
            s.picture.auto = auto;
            // Our own colours stay, for the next time.
            (s.walls.flat, s.walls.light, s.walls.bright) = (new.walls.flat, new.walls.light, new.walls.bright);
            s.walls.colors.clone_from(&new.walls.colors);
            s.walls.tint.clone_from(&new.walls.tint);
        }
        Tab::Gun => {
            s.gun.clone_from(&new.gun);
            s.beam.clone_from(&new.beam);
        }
        // Our own themes stay.
        Tab::Hud => {
            let own = std::mem::take(&mut s.hud.own);
            s.hud.clone_from(&new.hud);
            s.hud.own = own;
            (s.names, s.speed, s.numbers) = (new.names, new.speed, new.numbers);
        }
        Tab::Sound => {
            (s.volume, s.effects, s.announcer) = (new.volume, new.effects, new.announcer);
            (s.speaks, s.captions) = (new.speaks, new.captions);
            let (hit, heard) = (s.sound.hit, std::mem::take(&mut s.sound.heard));
            s.sound.clone_from(&new.sound);
            (s.sound.hit, s.sound.heard) = (hit, heard);
        }
        Tab::Comfort => {
            (s.calm, s.hall) = (new.calm, new.hall);
            s.others.clone_from(&new.others);
        }
        Tab::Discord => s.discord = new.discord,
        Tab::Account => {}
        Tab::About => s.updates = new.updates,
    }
}

/// Every setting. What we made ourselves, themes and colours, and what this computer knows of us stays.
pub fn all(s: &mut Settings) {
    let new = Settings::first().clone();
    let heard = std::mem::take(&mut s.sound.heard);
    let (own, colors) = (std::mem::take(&mut s.hud.own), s.walls.own.take());
    *s = Settings {
        server: std::mem::take(&mut s.server),
        begun: s.begun,
        stood: s.stood,
        bots: s.bots,
        skill: s.skill,
        map: std::mem::take(&mut s.map),
        web: std::mem::take(&mut s.web),
        newer: std::mem::take(&mut s.newer),
        ..new
    };
    (s.sound.heard, s.hud.own, s.walls.own) = (heard, own, colors);
}
