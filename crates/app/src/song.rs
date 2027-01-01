//! What is playing: three small buttons and its name, on the first page and in the pause, and in a match
//! only the name for three seconds. `src/music/NowPlaying.tsx`.

use aim_ui::prelude::*;
use ig_audio::Playing;

use crate::kit::{self, Symbol, slab, symbols};
use crate::menu::Page;

/// Seconds the name of a new song stays in a match, and in how many it goes.
const STAYS: f32 = 3.0;
const GOES: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Last,
    StopOrPlay,
    Next,
}

/// In its place on this page, if it has one there. `plays`: a match goes on, and nobody waits in it.
pub fn view(ui: &mut Ui, page: Page, now: &Playing, plays: bool, still: bool) -> Option<Press> {
    let place = match page {
        // Below the doors to the modes, which the web game has not got there.
        Page::Home => row().at(kit::room(ui).edge, 214.0),
        Page::Pause if plays => row().inset(kit::room_in_match(ui).edge, Len::Auto, Len::Auto, 82.0),
        Page::Match if plays => {
            title(ui, now, still);
            return None;
        }
        _ => return None,
    };
    let mut press = None;
    place.show(ui, |ui| press = control(ui, now, still));
    press
}

/// The three buttons and the name. `still`: nothing dances.
fn control(ui: &mut Ui, now: &Playing, still: bool) -> Option<Press> {
    let mut press = None;
    row().key("song").gap(8.0).align(Align::Center).show(ui, |ui| {
        let middle = if now.on { symbols::PAUSE } else { symbols::PLAY };
        for (key, sym, what) in [
            ("last", symbols::BEFORE, Press::Last),
            ("stop", middle, Press::StopOrPlay),
            ("next", symbols::AFTER, Press::Next),
        ] {
            if button(ui, key, sym) {
                press = Some(what);
            }
        }
        block().width(6.0).leaf(ui);
        name(ui, now, still);
    });
    press
}

fn button(ui: &mut Ui, key: &str, sym: Symbol) -> bool {
    let one = slab("").key(key).small().center().size(44.0, 38.0);
    one.holding(ui, |ui, cloth| kit::sym(ui, sym, 19.0, cloth)).clicked
}

/// Three bars that dance to nothing in particular, and what it is called.
fn name(ui: &mut Ui, now: &Playing, still: bool) {
    let style = TextStyle { line_height: 1.0, ..kit::CONTROL };
    let em = style.size;
    let dances = now.on && !still;
    let t = ui.now() as f32;
    row().gap(0.45 * em).align(Align::End).show(ui, |ui| {
        ui.canvas(block().size(0.84 * em, 0.78 * em), |p, size| {
            let bars = [(0.35, 0.62, 0.0), (0.8, 0.47, 0.21), (0.55, 0.54, 0.09)];
            for (i, (rests, takes, ahead)) in bars.into_iter().enumerate() {
                // To and fro, as `alternate` goes.
                let k = ((t + ahead) / takes).rem_euclid(2.0);
                let k = Curve::IN_OUT.at(if k > 1.0 { 2.0 - k } else { k });
                let high = size.y * if dances { 0.25 + 0.75 * k } else { rests };
                p.fill(rect(i as f32 * 0.32 * em, size.y - high, 0.2 * em, high), kit::YELLOW);
            }
        });
        // It comes in from the left.
        let come = if still { 1.0 } else { (now.since / 0.26).clamp(0.0, 1.0) };
        let k = Curve::Bezier(0.2, 1.4, 0.4, 1.0).at(come);
        let el = block().key(&now.name).offset(-0.6 * em * (1.0 - k), 0.0).opacity(come);
        el.show(ui, |ui| _ = kit::on_picture(&now.name, style).show(ui));
    });
    if dances {
        ui.keep_animating();
    }
}

/// In a match, as a song begins: between the speed and the chat.
fn title(ui: &mut Ui, now: &Playing, still: bool) {
    if !now.on || now.since >= STAYS {
        return;
    }
    let seen = ((STAYS - now.since) / GOES).min(1.0);
    row().inset(36.0, Len::Auto, Len::Auto, 108.0).opacity(seen).inert().show(ui, |ui| name(ui, now, still));
}
