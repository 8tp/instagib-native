//! Somebody's card as it is shown beside them: the picture of it with its effect, border and medals, and
//! the name plate under that (`src/screens/plaza`). What it is made of is [`ig_shell::card`]'s.

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::card::{MEDAL_HIGH, Plate, art, medal};
use ig_shell::kit;

use super::data::Card;
use super::known::color_of;

const PLUM: Color = Color::hex(0x35214A);
const DIM: Color = Color::hex(0xCDBFD6);
/// So many medals are on a card at most.
const PINS: usize = 3;

/// Somebody, as far as the line has told us.
#[derive(Clone, Copy, Debug)]
pub struct Star<'a> {
    pub name: &'a str,
    pub looks: &'a Loadout,
    pub admin: bool,
    pub verified: bool,
    /// Aims with a controller.
    pub pad: bool,
}

/// "emblem.skull" as on the paper of a sign. None: there is nothing of it to see.
#[cfg_attr(not(feature = "world"), allow(dead_code))]
pub fn emblem(id: &str) -> Option<Icon> {
    ig_shell::card::emblem(id, true)
}

/// 34 of `one` wide and 19.4 high. `between` is drawn before its plate.
pub fn card(ui: &mut Ui, star: Star, card: Option<&Card>, one: f32, between: impl FnOnce(&mut Ui)) {
    let e = |n: f32| n * one;
    let color = color_of(star.name, star.looks);
    block().size(e(34.0), e(19.4)).rigid().show(ui, |ui| {
        ui.canvas(block().at(0.0, 0.0).size(e(34.0), e(14.8)), |p, size| {
            let shade = Shadow { offset: vec2(0.0, e(0.4)), ..Shadow::glow(e(1.2), Color::hex(0x1E0E2A).alpha(0.45)) };
            p.shadow(size.to_rect(), Corners::round(e(0.5)), shade);
            art(p, size.to_rect(), Corners::round(4.5), card, color);
        });
        let pins = card.map_or(&[][..], |c| &c.pins);
        row().inset(Len::Auto, e(1.4), e(1.4), Len::Auto).gap(e(0.64)).show(ui, |ui| {
            for art in pins.iter().filter_map(|id| medal(id)).take(PINS) {
                let el = block().key(art.name).size(e(4.0), e(4.0 * MEDAL_HIGH)).rigid();
                ui.canvas(el, |p, size| p.icon(art, size.to_rect(), kit::CREAM));
            }
        });
        between(ui);
        let plate = Plate {
            name: star.name,
            color,
            card,
            marks: [star.admin, star.verified, star.pad],
            count: None,
            under: card.and_then(|c| c.title.as_deref()),
            inks: [card.and_then(Card::ink).unwrap_or(kit::CREAM), kit::CREAM, DIM],
            on_match: false,
            away: 0.0,
        };
        let foot = Corners([Corner::Square, Corner::Square, Corner::Round(e(0.5)), Corner::Round(e(0.5))]);
        plate.show(ui, row().inset(0.0, Len::Auto, 0.0, 0.0).corners(foot).fill(PLUM), one);
    });
}
