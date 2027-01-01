//! Who got us: their plate at the side with what they have on their card, along which runs the time until
//! we are back. `KillcamInfo` of `src/ui/replay-cards.tsx`.

use aim_ui::input::Code;
use aim_ui::prelude::*;
use aim_ui::widgets::Bind;
use ig_shell::card::{self, MEDAL_HIGH, Plate};

use super::film::{EASE_IN, NAME, SLIDES, STAMP, Star};
use crate::board::team_color;
use crate::kit::{self, Does, What, big, words};
use crate::play::{Death, Game};

/// The plate's unit.
const ONE: f32 = 16.0;
/// Seconds until the plate slides in, its numbers come and the pins are struck.
const PLATE: f32 = 0.95;
const NUMBERS: f32 = 1.08;
const PINS: f32 = 1.1;
/// It leaves for so long.
const LEAVE: f32 = 0.14;
const PIN: f32 = 60.0;
/// How far from the bottom it stands, and how high it is with the numbers.
const FOOT: f32 = 60.0;
const HIGH: f32 = (Plate::HIGH + 2.85 + 1.25) * ONE;

/// What lies over it has to begin so far from the bottom.
pub fn over(star: Option<&Star>) -> f32 {
    let pins = star.is_some_and(|s| !s.card.pins.is_empty());
    FOOT + HIGH + 12.0 + if pins { PIN * MEDAL_HIGH + 8.0 } else { 0.0 }
}

/// `age`: seconds since we were hit. `takes`: how many it takes from there until we are back.
pub fn view(
    ui: &mut Ui,
    game: &Game,
    (star, death): (&Star, &Death),
    (age, takes): (f32, f64),
    (report, calm): (Option<Code>, bool),
) {
    if age < PLATE {
        return;
    }
    let far = 28.0 * ONE + 60.0;
    let gone = (1.0 - death.left as f32 / LEAVE).clamp(0.0, 1.0);
    let comes = |from: f32| SLIDES.at(((age - from) / 0.16).clamp(0.0, 1.0));
    let (away, name, seen) = match calm {
        true => (0.0, 0.0, ((age - PLATE) / 0.1).min(1.0) * (1.0 - gone)),
        false => (-far * (1.0 - comes(PLATE) + EASE_IN.at(gone)), -16.0 * ONE * (1.0 - comes(PLATE + NAME)), 1.0),
    };
    let edge = kit::room_in_match(ui).edge;
    let foot = col().inset(edge, Len::Auto, Len::Auto, FOOT).gap(8.0).align(Align::Start).inert();
    foot.show(ui, |ui| {
        row().gap(0.16 * PIN).opacity(1.0 - gone).show(ui, |ui| {
            for (i, art) in star.card.pins.iter().filter_map(|id| card::medal(id)).take(3).enumerate() {
                let el = row().key(art.name).size(PIN, PIN * MEDAL_HIGH).rigid();
                STAMP.on(el, age - PINS - i as f32 * 0.07, calm).show(ui, |ui| {
                    ui.canvas(block().cover(), |p, size| p.icon(art, size.to_rect(), kit::CREAM));
                });
            }
        });
        row().gap(12.0).align(Align::End).show(ui, |ui| {
            row().offset(away, 0.0).opacity(seen).show(ui, |ui| {
                plate(ui, game, star, death, [name, age, (death.left / takes).clamp(0.0, 1.0) as f32], calm);
            });
            let Some(code) = report.filter(|_| !game.side(death.by).bot) else { return };
            let o = kit::over();
            let there = ((age - 0.42) / 0.1).clamp(0.0, 1.0) * (1.0 - gone);
            let el = row().height(46.0).pad_x(14.0).gap(11.0).round(5.0).fill(o.panel).opacity(there);
            el.align(Align::Center).show(ui, |ui| {
                kit::on_panel("Report", kit::TEXT, o.text).show(ui);
                kit::cap_for(ui, What::Letter(Does::Center), &kit::key_name(Bind::Key(code)), 28.0);
            });
        });
    });
}

fn plate(ui: &mut Ui, game: &Game, star: &Star, death: &Death, [away, age, left]: [f32; 3], calm: bool) {
    let o = kit::over();
    let e = |n: f32| n * ONE;
    let color = color_of(game, star, death);
    let picture = star.card.layers(false)[0].is_some();
    let [admin, verified] = game.marks(death.by);
    let name = game.name(death.by);
    col().round(0.3 * ONE).fill(o.panel).clip().show(ui, |ui| {
        let plate = Plate {
            name: &name,
            color,
            card: Some(&star.card),
            marks: [admin, verified, false],
            count: None,
            under: star.card.title.as_deref(),
            inks: [star.card.ink().map_or(o.text, |c| o.own(c)), o.text, o.dim],
            on_match: true,
            away,
        };
        // The name fades into the picture.
        plate.show(ui, row().pads(0.0, 0.0, if picture { e(13.0) } else { 0.0 }, 0.0), ONE);
        if picture {
            let strip = block().inset(Len::Auto, 0.0, 0.0, 0.0).width(e(15.0)).clip().fade_edges(e(4.0), 0.0, 0.0, 0.0);
            strip.show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    card::art(p, size.to_rect(), Corners::SQUARE, Some(&star.card), color);
                });
            });
        }
        // (They stand on it, if there are many.)
        row().pads(e(1.7), 0.0, e(1.9), e(1.25)).gap(e(2.0)).height(e(2.85 + 1.25)).align(Align::End).show(ui, |ui| {
            for (i, (value, label)) in star.card.numbers(game.tally(death.by)).into_iter().enumerate() {
                let t = ((age - NUMBERS - i as f32 * 0.06) / if calm { 0.1 } else { 0.14 }).clamp(0.0, 1.0);
                let el = row().key(i).gap(e(0.4)).align(Align::End).opacity(t);
                el.offset(0.0, if calm { 0.0 } else { 10.0 * (1.0 - t) }).show(ui, |ui| {
                    kit::on_panel(&value, big(e(2.85)).line_height(1.0), o.text).show(ui);
                    kit::on_panel(&label, words(e(1.5)).line_height(1.0), o.dim).margin_bottom(e(0.3)).show(ui);
                });
            }
        });
        block().inset(0.0, 0.0, Len::Auto, 0.0).width(e(0.4)).fill(card::slab_color(color)).leaf(ui);
        block().inset(0.0, Len::Auto, Len::Auto, 0.0).width(pct(100.0 * left)).height(4.0).fill(o.mark).leaf(ui);
    });
}

/// Of their team, or of their robot.
pub fn color_of(game: &Game, star: &Star, death: &Death) -> Color {
    game.side(death.by).team.map_or(star.color, team_color)
}
