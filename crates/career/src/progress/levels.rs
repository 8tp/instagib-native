//! The levels in a row, and what each brings standing on it.

use aim_ui::prelude::*;
use ig_items::{Loadout, Look, Slot, count};
use ig_shell::kit::{self, CREAM, LABEL, big, symbols, words};
use ig_shell::names;

use crate::art::emblem;
use crate::card::paint_picture;
use crate::known::{Reward, Step, color, known};
use crate::parts::{INK, bar, coin};
use crate::wire::Profile;

/// How wide a level is, and how far the next one from it.
const WIDE: f32 = 214.0;
const STEP: f32 = WIDE + 12.0;

/// The robot beside the rewards tries on what the next level brings. None: nothing to wear.
pub fn try_on(looks: &Loadout, level: u32) -> Option<Loadout> {
    use Slot::{Card, CardBorder, CardFx, Emblem, NameColor, NameFont, Title};
    let next = known().road().iter().find(|s| s.level > level)?;
    let item = next.rewards.iter().find_map(|r| match r {
        Reward::Cosmetic { id } => ig_items::item(id)
            .filter(|i| !matches!(i.slot, Card | CardBorder | CardFx | Emblem | NameColor | NameFont | Title)),
        _ => None,
    })?;
    let mut all = looks.clone();
    all.set(item.slot, Some(Look { id: item.id.clone(), ..Look::default() }));
    Some(all)
}

/// `high`: from the top of the page's main part to the foot of the window.
pub fn view(ui: &mut Ui, p: &Profile, you: &str, road_at: &mut Option<u32>, high: f32) {
    let edge = kit::room(ui).edge;
    row().height(76.0).align(Align::End).show(ui, |ui| {
        kit::on_picture(&format!("Level {}", p.level), big(76.0)).show(ui);
        spring(ui);
        let words = if p.xp_for_next > 0 {
            format!("{} of {} XP", count(p.xp_into_level), count(p.xp_for_next))
        } else {
            "Top level".into()
        };
        kit::on_picture(&words, LABEL).show(ui);
    });
    let at = if p.xp_for_next == 0 { 1.0 } else { p.xp_into_level as f32 / p.xp_for_next as f32 };
    bar(ui, block().height(16.0).margin_top(12.0), at);

    let all = known().road();
    let next = all.iter().position(|s| s.level > p.level);
    let tall = (high - 104.0 - 36.0 - 18.0).clamp(200.0, 560.0);
    let id = Id::global("career-road");
    let s = ui.scroll_state(id);
    if *road_at != Some(p.level) && s.max.x > 0.0 {
        // At the next one, with the last one we got still in sight.
        let x = next.unwrap_or(all.len()) as f32 * STEP - 1.2 * WIDE;
        ui.scroll_to(id, vec2(x.clamp(0.0, s.max.x), 0.0), false);
        *road_at = Some(p.level);
        ui.again();
    }
    if ui.focused() == Some(id) {
        let mut by = 0.0;
        ui.take_key(|k| {
            by = match () {
                () if k.is(NamedKey::ArrowLeft) => -STEP,
                () if k.is(NamedKey::ArrowRight) => STEP,
                () => return false,
            };
            true
        });
        if by != 0.0 {
            ui.scroll_to(id, vec2((s.offset.x + by).clamp(0.0, s.max.x), 0.0), true);
        }
    }
    let wide = ui.window().x;
    // Its bar stands below the levels, and the row ends where the window does.
    let el = block().id(id).height(tall).margin_top(36.0).margin_x(0.0).scroll_x().focusable();
    el.width(wide - (edge + 300.0)).show(ui, |ui| {
        let size = vec2(all.len() as f32 * STEP - 12.0 + edge, tall - 20.0);
        block().size(size.x, size.y).rigid().show(ui, |ui| {
            for (i, step) in all.iter().enumerate() {
                let x = i as f32 * STEP;
                if x + WIDE < s.offset.x - 300.0 || x > s.offset.x + wide + 300.0 {
                    continue;
                }
                one(ui, step, x, size.y, step.level <= p.level, next == Some(i), you);
            }
        });
    });
}

fn one(ui: &mut Ui, step: &Step, x: f32, high: f32, got: bool, next: bool, you: &str) {
    let el = col().key(step.level).at(x, 0.0).size(WIDE, high).pad(14.0).gap(14.0).round(4.0);
    el.fill(INK.alpha(if next { 0.8 } else { 0.55 })).show(ui, |ui| {
        line(&step.level.to_string(), big(42.0)).color(CREAM).show(ui);
        let shown = step.rewards.len().min(2);
        let art: f32 = if shown == 2 { 150.0 } else { 200.0 };
        for (i, r) in step.rewards.iter().take(2).enumerate() {
            let all = col().key(i).expand(1.0).center().gap(12.0).opacity(if got { 0.55 } else { 1.0 });
            all.show(ui, |ui| {
                // What is left of the height for it, when the window is low.
                let room = (high - 28.0 - 42.0 - 14.0 * shown as f32) / shown as f32 - 12.0 - 24.0;
                let art = art.min(room.max(40.0));
                row().size(WIDE - 28.0, art).center().show(ui, |ui| picture(ui, r, art, you));
                line(&name(r), LABEL).color(CREAM).center().show(ui);
            });
        }
        if got {
            block().inset(Len::Auto, 18.0, 14.0, Len::Auto).show(ui, |ui| {
                icon(symbols::CHECK.0[0], 24.0).color(kit::palette().fill).show(ui);
            });
        }
        if next {
            block().inset(0.0, Len::Auto, 0.0, 0.0).height(6.0).fill(kit::palette().fill).leaf(ui);
        }
    });
}

fn name(r: &Reward) -> String {
    match r {
        Reward::Credits { amount } => count(*amount),
        Reward::Case { count: 1 } => "Free case".into(),
        Reward::Case { count } => format!("{count} cases"),
        Reward::Cosmetic { id } => ig_items::item(id).map_or_else(|| id.clone(), |i| i.name.clone()),
    }
}

fn picture(ui: &mut Ui, r: &Reward, high: f32, you: &str) {
    let id = match r {
        Reward::Credits { .. } => return coin(ui, 0.58 * high),
        Reward::Case { .. } => {
            return ui_picture(ui, "career/crate", 0.78 * high);
        }
        Reward::Cosmetic { id } => id,
    };
    let Some(item) = ig_items::item(id) else { return };
    art(ui, item, high, you);
}

/// A picture this high, as wide as it is.
fn ui_picture(ui: &mut Ui, name: &str, high: f32) {
    ui.canvas(block().size(WIDE - 28.0, high), |p, size| {
        let id = p.res.images.get(name);
        let (w, h) = p.res.images.size(id);
        let wide = (high * w as f32 / h.max(1) as f32).min(size.x);
        p.image(id, rect((size.x - wide) / 2.0, 0.0, wide, high), Corners::SQUARE, 1.0);
    });
}

/// Anything that can be owned, in a box as wide as a level and this high. `ItemArt.tsx`.
pub fn art(ui: &mut Ui, item: &ig_items::Item, high: f32, you: &str) {
    let wide = WIDE - 28.0;
    let word = |ui: &mut Ui, s: &str, c: Color| _ = text(s, words(30.0)).color(c).center().max_width(wide).show(ui);
    let look = |key: &str| item.look.get(key).and_then(|v| v.as_str());
    match item.slot {
        Slot::NameFont => {
            let style = names::style(&mut ui.res.text, you, names::font(&item.id), words(30.0));
            text(you, style).color(CREAM).center().max_width(wide).show(ui);
        }
        Slot::NameColor => word(ui, you, look("color").map_or(CREAM, color)),
        Slot::Title => word(ui, &item.name, CREAM),
        Slot::Emblem => {
            if let Some(sign) = emblem(&item.id) {
                icon(sign, 76.0).color(CREAM).show(ui);
            }
        }
        Slot::Card | Slot::CardBorder | Slot::CardFx => {
            let bare = ig_items::all().slot(Slot::Card).bare.as_str();
            let (style, border, fx) = match item.slot {
                Slot::Card => (item.id.as_str(), None, None),
                Slot::CardBorder => (bare, Some(item.id.as_str()), None),
                _ => (bare, None, Some(item.id.as_str())),
            };
            // A card at 4.4 to its unit, as the web game has them here.
            ui.canvas(block().size(150.0, 65.0), |p, size| paint_picture(p, size.to_rect(), style, border, fx, 2.6));
        }
        _ => {
            _ = ui.canvas(block().size(wide, high), |p, size| {
                // Nothing on these pictures is less than seven tenths of them high.
                let side = 1.16 * size.y;
                let side = side.min(size.x * 1.16);
                let at = rect((size.x - side) / 2.0, (size.y - side) / 2.0, side, side);
                let id = p.res.images.get(&format!("items/{}", item.id));
                p.image(id, at, Corners::SQUARE, 1.0);
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_robot_tries_on_what_comes_next() {
        let bare = Loadout::default();
        let cap = try_on(&bare, 1).unwrap();
        assert_eq!(cap.iter().map(|(slot, _)| slot).collect::<Vec<_>>(), [Slot::Hat]);
        assert!(try_on(&bare, 2).is_none(), "a colour for the name, and a card's letters");
        assert!(try_on(&cap, 88).is_none(), "coins");
    }
}
