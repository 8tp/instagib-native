//! One side's counter: the coins, what is on it, its free places. `screens/plaza/Counter.tsx`.

use std::collections::HashMap;

use aim_ui::prelude::*;
use ig_items::Instance;
use ig_shell::{Cx, kit};

use super::{Part, Who, Window};
use crate::pages::bits::{COIN, coins, heap, shake, struck};
use crate::pages::goods::{Good, shadows_of};
use crate::pages::hold::{Feel, Plate, plate};
use crate::pages::known::{INK, RED};
use crate::pages::purse::{BIG, STEP, wheel, why};
use crate::pages::stand::{Form, Stand, State, title};
use crate::tables::tables;
use crate::talk::Talk;
use crate::words::number as written;

/// So many places are always there.
pub const FEW: usize = 4;
const STAT: TextStyle = kit::words(22.0).line_height(1.0);

/// The number we can type.
pub fn number_id() -> Id {
    Id::global("coins we give")
}

pub struct Side<'a> {
    pub title: &'static str,
    /// Whose things they are: their head beside the title, wherever they stand in the picture.
    pub who: Who<'a>,
    pub things: &'a [Good],
    pub coins: i64,
    /// So many they have been, and are not now; and just now.
    pub was: Option<i64>,
    pub fell: bool,
    pub ready: bool,
    /// Their shadows stay.
    pub taken: &'a [Instance],
    pub fresh: &'a [String],
    /// By uid: what lay there before it.
    pub better: Option<&'a HashMap<String, Good>>,
    /// Ours: what lies there can be taken out, and the number set.
    pub mine: bool,
    pub you: &'a str,
}

impl Side<'_> {
    /// The uid of what is to be taken out. `off`: when Ready was taken back.
    pub fn show(
        self,
        ui: &mut Ui,
        off: Option<f64>,
        field: impl FnOnce(&mut Ui),
        looked: &mut Option<Good>,
    ) -> Option<String> {
        let most = tables().most_things;
        let n = self.things.len();
        let room = most.saturating_sub(n).min(FEW.saturating_sub(n).max(2));
        let shadows = shadows_of(self.taken, room);
        let all = n + shadows.len();
        let many = all > FEW;
        let form = if many { Form::MANY } else { Form::COUNTER };
        let mut out = None;
        let el = row().key(self.title).min_width(0.0).height(139.0).gap(4.0).align(Align::End);
        el.pads(10.0, 6.0, 10.0, 13.0).round(8.0).fill(INK.alpha(0.88)).show(ui, |ui| {
            block().size(152.0, 120.0).rigid().show(ui, |ui| {
                block().at(0.0, -2.0).show(ui, |ui| {
                    title(ui, (self.who.name, self.who.looks), self.title, 31.0, kit::CREAM, self.ready);
                });
                let coins = self.coins;
                ui.canvas(block().at(0.0, 38.0).size(152.0, 38.0), |p, size| heap(p, size, coins, 0.8));
                let sum = block().at(0.0, 76.0).size(152.0, 44.0);
                sum.show(ui, |ui| if self.mine && !self.ready { field(ui) } else { self.sum(ui) });
            });
            let places = if many { &[Track::Fr(1.0); 8][..] } else { &[Track::Fr(1.0); FEW][..] };
            grid(places).expand(1.0).min_width(0.0).gap(4.0).align(Align::End).show(ui, |ui| {
                for (i, g) in self.things.iter().enumerate() {
                    let id = Id::global((self.title, &g.uid));
                    let was = self.better.and_then(|b| b.get(&g.uid));
                    let state = if self.fresh.contains(&g.uid) { State::Fresh } else { State::Plain };
                    let one = Stand { was, paper: self.ready, state, press: true, ..Stand::new(id, g, form, self.you) };
                    ui.scope(i, |ui| {
                        let r = one.show(ui);
                        if r.hovered || r.focus_visible {
                            *looked = Some(g.clone());
                        }
                        if r.clicked && self.mine {
                            out = Some(g.uid.clone());
                        }
                    });
                }
                for g in &shadows {
                    let id = Id::global((self.title, "gone", &g.uid));
                    Stand { state: State::Gone, ..Stand::new(id, g, form, self.you) }.show(ui);
                }
                for i in all..FEW {
                    let free = block().key(("free", i)).height(50.0).corners(kit::ROUND).fill(INK.alpha(0.5));
                    free.border(2.0, kit::CREAM.alpha(0.07)).leaf(ui);
                }
            });
            if let Some(t) = off {
                flash(ui, (ui.now() - t) as f32);
            }
        });
        out
    }

    fn sum(&self, ui: &mut Ui) {
        let (ready, was, fell) = (self.ready, self.was, self.fell);
        let now = ui.now();
        // Red four times while nobody can be ready.
        let red = if fell && !ui.reduced_motion() {
            ui.keep_animating();
            let t = (now / 0.7).rem_euclid(2.0) as f32;
            1.0 - (1.0 - t).abs()
        } else {
            0.0
        };
        let on = Plate::of(if ready { kit::Tone::Paper } else { kit::Tone::Plum });
        let lip = if was.is_some() { RED } else { on.2 };
        let on = Plate(on.0.mix(RED, red), on.1, lip, on.3.mix(Color::WHITE, red));
        ui.canvas(block().cover(), |p, size| plate(p, size, on, Feel { lip: 6.0, ..Feel::default() }));
        row().cover().center().show(ui, |ui| coins(ui, self.coins, STAT, on.3, false));
        if let Some(was) = was {
            let el = row().at(0.0, -20.0).width(pct(100.0)).justify(Justify::Center);
            el.show(ui, |ui| {
                row().pads(8.0, 4.0, 8.0, 4.0).round(5.0).fill(RED).show(ui, |ui| {
                    struck(ui, &written(was), kit::words(19.0), Color::WHITE);
                });
            });
        }
    }
}

/// They are not ready any more.
fn flash(ui: &mut Ui, t: f32) {
    let share = t / 1.1;
    if share >= 1.0 {
        return;
    }
    ui.keep_animating();
    ui.canvas(block().inset(-4.0, -4.0, -4.0, -4.0), |p, size| {
        let r = size.to_rect();
        if share < 0.25 {
            let white = Color::hex(0xFFFAF0).alpha(0.8 * (1.0 - share / 0.25));
            p.shape(r, Corners::round(9.0), white, None);
        }
        let seen = if share < 0.25 { share / 0.25 } else { 1.0 - (share - 0.25) / 0.75 };
        let edge = Border { width: 5.0, color: RED.alpha(seen) };
        p.shape(r, Corners::round(9.0), Fill::None, Some(edge));
    });
}

/// The number in what is typed.
fn number_in(words: &str) -> i64 {
    words.chars().filter(char::is_ascii_digit).take(6).collect::<String>().parse().unwrap_or(0)
}

impl Window {
    /// What is typed is what we give. Once the server has lowered that, or has not taken it, its number is
    /// the one to be read there.
    pub(super) fn agrees(&mut self, talk: &Talk) {
        let other = |words: &String| number_in(words) != talk.half().1;
        if talk.mine.is_none() && self.typed.as_ref().is_some_and(other) {
            self.typed = None;
        }
    }

    /// Our number: typed, turned with the wheel over it, or with the arrows.
    pub(super) fn field(&mut self, ui: &mut Ui, cx: &mut Cx, talk: &mut Talk) {
        let id = number_id();
        let (now, (most, by_day)) = (talk.half().1, talk.most());
        let typing = ui.focused() == Some(id);
        let mut by = 0;
        if typing {
            ui.take_key(|k| {
                let big = if k.shift() { BIG } else { STEP };
                by = match () {
                    () if k.is(NamedKey::ArrowUp) => big,
                    () if k.is(NamedKey::ArrowDown) => -big,
                    () if k.is(NamedKey::PageUp) => BIG,
                    () if k.is(NamedKey::PageDown) => -BIG,
                    () => return false,
                };
                true
            });
            if ui.take_key(|k| k.is(NamedKey::Enter) || k.is(NamedKey::Escape)) {
                ui.blur();
            }
        } else {
            self.typed = None;
        }
        let shown = || if now > 0 { written(now) } else { String::new() };
        let mut words = self.typed.clone().unwrap_or_else(shown);
        let full = most > 0 && now >= most;
        let plum = Plate::of(kit::Tone::Plum);
        let (mut changed, mut entered) = (false, false);
        by += wheel(ui, block().cover(), id, |ui| {
            ui.canvas(block().cover(), |p, size| {
                plate(p, size, plum, Feel { lip: 6.0, ..Feel::default() });
                let hole = size.to_rect().inset(6.0);
                p.shape(hole, Corners::round(3.0), kit::palette().slot, None);
                if typing {
                    let edge = Border { width: 4.0, color: kit::CREAM };
                    p.shape(size.to_rect().inset(-7.0), Corners::round(12.0), Fill::None, Some(edge));
                }
            });
            row().cover().pads(9.0, 0.0, 14.0, 0.0).gap(3.0).align(Align::Center).show(ui, |ui| {
                block().height(44.0).expand(1.0).min_width(0.0).clip().show(ui, |ui| {
                    if words.is_empty() {
                        row().cover().justify(Justify::End).align(Align::Center).show(ui, |ui| {
                            line("0", STAT).color(kit::palette().soft).show(ui);
                        });
                    }
                    let digits = |c: char| c.is_ascii_digit() || c == ',';
                    let f = field(&mut words).id(id).style(STAT).plain().right().max_chars(8).accept(digits);
                    let r = f.with(|e| e.at(0.0, -3.0).size(pct(100.0), 50.0).pad_x(0.0)).show(ui);
                    kit::place::field(ui, id, "0", kit::place::Takes::Numbers);
                    (changed, entered) = (r.changed, r.focused && !typing);
                });
                icon(COIN, 23.0).show(ui);
            });
        });
        if entered {
            // Its page lies on the shelf from now on.
            (self.theirs, self.part) = (false, Part::Coins);
        }
        if by != 0 {
            self.typed = None;
            self.purse.add(talk, by, cx);
        } else if changed {
            let n = number_in(&words);
            self.typed = Some(if n > 0 { written(n.min(most)) } else { String::new() });
            self.purse.set(talk, n, cx);
        }
        if full {
            let (bumped, often) = self.purse.bump;
            let x = if often > 0 { shake(ui, (cx.now - bumped) as f32, 320.0) } else { 0.0 };
            let el = row().at(x, -13.0).width(pct(100.0)).justify(Justify::Center);
            el.show(ui, |ui| {
                row().pads(8.0, 4.0, 8.0, 4.0).round(5.0).fill(kit::YELLOW).show(ui, |ui| {
                    line(why(by_day), kit::words(15.0).line_height(1.0)).color(INK).show(ui);
                });
            });
        }
    }
}
