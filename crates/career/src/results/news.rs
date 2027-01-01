//! What was earned with this match: medals under the coins, one after another, and what it opened on
//! the Top Shelf. `src/screens/results/Feats.tsx`, `ShelfNews.tsx`.

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{YELLOW, big, symbols, words};

use super::on_scene;
use super::pays::place;
use crate::art::{MEDAL_HIGH, medal_of};
use crate::card::medal;
use crate::juice::{self, Air, CHIPS, LAND_HIT, land_in, part, pop_in, slide_in};
use crate::known::known;

/// From one medal to the next.
const STEP: f32 = 0.5;
const DROP: f32 = 0.42;
/// So long one of them stands before it has been seen.
const SEEN: f64 = 0.8;
const SIZE: f32 = 46.0;
/// Under the coins, and under the medals.
const TOPS: [f32; 2] = [98.0, 164.0];

#[derive(Default)]
pub struct News {
    /// Which, when it began to come, and whether it has been heard.
    feats: Vec<(String, f64, bool)>,
    shelf: Option<(Vec<String>, f64, bool)>,
}

impl News {
    /// What nobody has seen yet: more of them come after those that are there. Gives back what has stood
    /// long enough by now, with `room` places for them; the rest are a number.
    pub fn feats(&mut self, ids: &[String], now: f64, room: usize) -> Vec<String> {
        for id in ids {
            if self.feats.iter().any(|f| f.0 == *id) {
                continue;
            }
            let at = self.feats.last().map_or(now, |f| now.max(f.1 + f64::from(STEP)));
            self.feats.push((id.clone(), at, false));
        }
        let stands = |i: usize| self.feats.get(i.min(room)).is_some_and(|f| now - f.1 >= SEEN);
        let all = self.feats.iter().enumerate();
        all.filter(|(i, f)| ids.contains(&f.0) && stands(*i)).map(|(_, f)| f.0.clone()).collect()
    }

    pub fn shelf(&mut self, ids: &[String], now: f64) {
        if self.shelf.is_none() && !ids.is_empty() {
            self.shelf = Some((ids.to_vec(), now, false));
        }
    }

    /// `room`: how many medals there is a place for.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, air: &mut Air, edge: f32, room: usize) {
        let n = self.feats.len();
        let (now, calm) = (cx.now, cx.calm);
        let time = |at: f64| if calm { f32::MAX } else { (now - at) as f32 };
        for (i, (id, at, heard)) in self.feats.iter_mut().enumerate().take(room) {
            let t = time(*at);
            if t < DROP {
                ui.keep_animating();
            }
            if *heard || t < DROP * LAND_HIT {
                continue;
            }
            *heard = true;
            if i == 0 {
                cx.sound("achievement");
                cx.sound("say/achievement");
            }
            // Whoever comes back later has missed it.
            if t < 1.0 {
                cx.sound("stamp");
                if let Some(r) = ui.rect_of(place(id)) {
                    let chips = juice::Burst { n: 12, spread: 16.0, speed: [120.0, 380.0], size: [4.0, 7.0], ..CHIPS };
                    air.burst(chips, r.center(), &[YELLOW, ig_shell::kit::CREAM, Color::hex(0xFFD95C)], cx);
                }
            }
        }
        if n > 0 {
            let line = row().inset(Len::Auto, TOPS[0], edge, Len::Auto).height(SIZE * MEDAL_HIGH).gap(22.0);
            line.show(ui, |ui| {
                for (id, at, _) in self.feats.iter().take(room) {
                    self.feat(ui, id, time(*at), n == 1);
                }
                if let Some((_, at, _)) = self.feats.get(room) {
                    let t = time(*at);
                    if t < 0.3 {
                        ui.keep_animating();
                    }
                    let rest = format!("+{}", n - room);
                    pop_in(part(t, 0.0, 0.24)).on(row()).show(ui, |ui| on_scene(&rest, big(38.0)).show(ui));
                }
            });
        }
        if let Some((ids, _, heard)) = &mut self.shelf {
            if !std::mem::replace(heard, true) && n == 0 {
                cx.sound("achievement");
            }
            let name = ids.first().and_then(|id| ig_items::item(id)).map_or("", |i| i.name.as_str());
            let name = if ids.len() > 1 { format!("{name} +{}", ids.len() - 1) } else { name.into() };
            let line = row().inset(Len::Auto, TOPS[usize::from(n > 0)], edge, Len::Auto).height(49.0).gap(10.0);
            line.show(ui, |ui| {
                icon(symbols::CROWN.0[3], 43.0).color(YELLOW).show(ui);
                two(ui, &name, Some("New on the Top Shelf"));
            });
        }
    }

    fn feat(&self, ui: &mut Ui, id: &str, t: f32, alone: bool) {
        let (Some(feat), Some(art)) = (known().feat(id), medal_of(id, true)) else { return };
        row().key(id).gap(10.0).rigid().show(ui, |ui| {
            // Only the medal drops: the name before it is being read.
            land_in(part(t, 0.0, DROP), 1.8).on(row().id(place(id))).show(ui, |ui| medal(ui, art, SIZE));
            let pose = slide_in(part(t, DROP * LAND_HIT, 0.2), vec2(-12.0, 0.0));
            pose.on(row()).show(ui, |ui| two(ui, &feat.name, alone.then_some(&feat.how)));
        });
    }
}

fn two(ui: &mut Ui, name: &str, how: Option<&str>) {
    col().gap(2.0).rigid().show(ui, |ui| {
        on_scene(name, words(21.0).line_height(1.1)).show(ui);
        if let Some(how) = how {
            on_scene(how, words(17.2).line_height(1.1)).show(ui);
        }
    });
}
