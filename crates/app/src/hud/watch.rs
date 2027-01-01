//! Watching a match: whose eyes we see through, the clock and the kills, and at the bottom everybody
//! one can change to. `src/screens/live/WatchHud.tsx`.

use super::*;
use crate::kit::Tone;
use crate::menu::{Ask, Page};

impl Hud {
    /// Their crosshair, as long as they have sent one.
    fn theirs(&mut self, game: &Game) -> Option<&Crosshair> {
        let id = game.watch.as_ref()?.who?;
        let code = game.line.as_ref()?.profiles.get(&id)?.crosshair.as_str();
        if self.crosshair.0 != code {
            self.crosshair = (code.to_owned(), Crosshair::from_code(code));
        }
        self.crosshair.1.as_ref()
    }

    pub(super) fn watching(&mut self, ui: &mut Ui, game: &mut Game, seen: &Seen, asks: &mut Vec<Ask>) {
        let time = self.time(game);
        // Beside everything else a click goes on to the next one.
        let picture = block().cover().id(Id::global("the picture"));
        if !seen.quiet && picture.clickable_only().leaf(ui).clicked {
            game.watch_next(false);
        }
        if game.alive() && !seen.quiet {
            let look = self.theirs(game).unwrap_or(&seen.settings.crosshair).clone();
            let scale = ui.scale();
            ui.canvas(block().cover().inert(), |p, size| {
                cross_at(p, vec2(size.x / 2.0, size.y / 2.0), &look, seen.dpr, scale);
            });
        }
        if self.scores || seen.quiet {
            block().cover().fill(NIGHT.alpha(if seen.quiet { 0.55 } else { kit::veil() })).inert().leaf(ui);
            self.accused = board::view(ui, game, &self.lines, time, (seen.paused, seen.settings.hud.ping), asks)
                .or(self.accused.take());
        } else {
            self.top(ui, game, time.as_deref());
            if game.alive() {
                self.hill.way(ui, game, &seen.view);
            }
            if seen.settings.hud.feed {
                self.fallen(ui);
            }
            self.talk(ui, game, seen, 150.0);
            if seen.settings.captions {
                self.notes.captions(ui, game);
            }
        }
        if !seen.quiet {
            self.bar(ui, game, asks);
        }
    }

    fn bar(&mut self, ui: &mut Ui, game: &mut Game, asks: &mut Vec<Ask>) {
        let Some(watch) = &game.watch else { return };
        let at = kit::room_in_match(ui);
        let none = watch.all.is_empty();
        let (mut next, mut nth) = (None, None);
        let bar = row().inset(at.edge, Len::Auto, at.edge, 26.0).justify(Justify::Center).wrap().gap(10.0);
        bar.show(ui, |ui| {
            if slab("").key("before").sym(symbols::BACK).small().off(none).show(ui).clicked {
                next = Some(true);
            }
            for (i, id) in watch.all.iter().enumerate() {
                let tone = if watch.who == Some(*id) { Tone::Paper } else { Tone::Plum };
                if slab(game.name_of(Who::Peer(*id))).key(id.as_str()).small().tone(tone).show(ui).clicked {
                    nth = Some(i);
                }
            }
            if slab("").key("after").sym(symbols::NEXT).small().off(none).show(ui).clicked {
                next = Some(false);
            }
            block().width(24.0).leaf(ui);
            let tone = if self.scores { Tone::Paper } else { Tone::Plum };
            if slab("Scores").sym(symbols::BARS).small().tone(tone).show(ui).clicked {
                self.scores ^= true;
            }
            if slab("Settings").sym(symbols::SETTINGS).small().show(ui).clicked {
                asks.push(Ask::Open(Page::Settings));
            }
            if slab("Leave").sym(symbols::LEAVE).small().show(ui).clicked {
                asks.push(Ask::Leave);
            }
        });
        if let Some(back) = next {
            game.watch_next(back);
        }
        if let Some(i) = nth {
            game.watch_nth(i);
        }
    }

    /// A key while watching. False when it means nothing there.
    pub fn watch_key(&mut self, game: &mut Game, code: aim_ui::input::Code) -> bool {
        use aim_ui::input::Code::*;
        const DIGITS: [aim_ui::input::Code; 9] =
            [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9];
        match code {
            ArrowRight | KeyD | BracketRight => game.watch_next(false),
            ArrowLeft | KeyA | BracketLeft => game.watch_next(true),
            Tab => self.scores ^= true,
            _ => match DIGITS.iter().position(|d| *d == code) {
                Some(i) => game.watch_nth(i),
                None => return false,
            },
        }
        true
    }
}
