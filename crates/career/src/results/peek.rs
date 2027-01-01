//! Somebody in the row was pressed: their card beside the pointer, and a way to report them.
//! `src/ui/PlayerPeek.tsx`.

use aim_ui::prelude::*;
use aim_ui::ui::{Level, Place};
use ig_shell::Cx;
use ig_shell::kit::{self, slab, symbols};

use super::Stood;
use crate::card::{self, card};
use crate::parts::hopping;
use crate::report::Report;
use crate::wire::CardSaid;

/// The card's unit.
const ONE: f32 = 12.0;
const GAP: f32 = 28.0;
/// The card, and under it the one thing that can be done.
const SIZE: Vec2 = vec2(card::WIDE * ONE, card::HIGH * ONE + 60.0);

#[derive(Default)]
pub struct Peek {
    who: Option<Who>,
}

struct Who {
    name: String,
    path: String,
    me: bool,
    at: Vec2,
}

impl Peek {
    pub fn open(&mut self, who: &Stood, ui: &mut Ui, cx: &mut Cx) {
        if self.who.as_ref().is_some_and(|w| w.name == who.name) {
            return self.shut();
        }
        let window = ui.window();
        let middle = window * 0.5;
        // With a key there is no pointer, or it lies elsewhere.
        let spot = ui.rect_of(Id::global(("career-spot", &who.id)));
        let from = ui.pointer_px().map(|p| p * (1.0 / ui.scale()));
        let from = from.filter(|p| spot.is_none_or(|r| r.contains(*p))).or(spot.map(|r| r.center())).unwrap_or(middle);
        let right = from.x + 2.0 * GAP + SIZE.x <= window.x;
        let x = if right { from.x + GAP } else { (from.x - GAP - SIZE.x).max(GAP) };
        let y = (from.y - SIZE.y / 2.0).min(window.y - SIZE.y - GAP).max(GAP);
        let path = crate::player::card_of(&who.name);
        cx.desk.refresh(&path);
        self.who = Some(Who { name: who.name.clone(), path, me: who.me, at: vec2(x, y) });
        ui.again();
    }

    pub fn shut(&mut self) {
        self.who = None;
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, report: &mut Report) {
        let Some(who) = &self.who else { return };
        let said = cx.desk.get::<CardSaid>(&who.path);
        let (mut shut, mut told) = (false, false);
        ui.float("career-peek", Level::Popover, Place::At(who.at), false, |ui| {
            shut = ui.shortcut(NamedKey::Escape) || ui.pressed_outside();
            let el = col().key(&who.name).width(SIZE.x).gap(12.0).align(Align::Start).block_pointer();
            el.enter(Transition::slide(0.0, 10.0, 140.0)).show(ui, |ui| {
                if let Some(said) = &said.now {
                    card(ui, &said.card, ONE);
                } else {
                    // Somebody without an account has no card, only a name.
                    let plain =
                        row().size(SIZE.x, card::HIGH * ONE).round(0.3 * ONE).fill(kit::NIGHT.alpha(0.9)).center();
                    plain.show(ui, |ui| match said.trouble {
                        Some(_) => _ = line(&who.name, kit::MID).color(kit::CREAM).show(ui),
                        None => hopping(ui, 26.0, kit::CREAM),
                    });
                }
                if !who.me {
                    told = slab("Report").sym(symbols::FLAG).small().show(ui).clicked;
                }
            });
        });
        if told {
            report.about(&who.name);
        }
        if shut || told {
            self.shut();
            ui.again();
        }
    }
}
