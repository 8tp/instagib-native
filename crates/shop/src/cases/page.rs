//! The page over the street: which kind, what was in it, and what to do next.

use aim_ui::prelude::*;
use ig_shell::kit::{self, Room, Symbol, Tone, slab, symbols};
use ig_shell::{Cx, Page};

use super::chances::chances;
use super::robot::{beam_ink, skin};
use super::spring::{back, part};
use super::stage::lip;
use super::{Cases, Phase};
use crate::bits::{Coins, meant, waiting};
use crate::counter::Counter;
use crate::till::Pay;
use crate::wire::CASES;

/// What a press on the page asks for.
#[derive(Clone, Copy, PartialEq)]
enum Act {
    Open,
    All,
    Equip,
    Locker,
    Chances,
}

fn symbol(id: &str) -> Symbol {
    match id {
        "hat" => symbols::HAT,
        "weapon" => symbols::GUN,
        "accessory" => symbols::WINGS,
        "taunt" => symbols::TAUNT,
        "vault" => symbols::VAULT,
        _ => symbols::CRATE,
    }
}

impl Cases {
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter) {
        let trouble = self.look(cx);
        self.stage.calm = cx.calm;
        self.stage.fine = cx.fine;
        let inv = counter.inv.clone();
        let worn = inv.as_ref().map(|i| &i.looks);
        let mut colour = String::new();
        if let Some(looks) = worn {
            self.stage.ink = beam_ink(looks);
            colour = skin(looks, &counter.name);
        } else if counter.trouble.is_some() || !cx.desk.me().signed_in() {
            colour = skin(&ig_items::Loadout::default(), &counter.name);
        }

        // The pictures of what may come are asked for before anything turns.
        let images = &mut ui.res.images;
        let mut seen = |c: super::Card| {
            let id = images.get(&format!("items/{}", c.id));
            images.state(id) != ImageState::Loading || c.slot == ig_items::Slot::NameColor
        };
        if self.opening.is_none() && self.phase != Phase::Busy {
            self.deck.iter().for_each(|c| _ = seen(c));
        }
        self.work(cx, counter, seen);

        let dt = (cx.now - self.before.unwrap_or(cx.now)) as f32;
        self.before = Some(cx.now);
        self.stage.step(dt, ui.window(), &mut self.say);
        if cx.calm && self.stage.busy() {
            self.stage.skip(&mut self.say);
        }
        if let (true, Some(looks)) = (crate::DOLLS, worn) {
            self.stage.dolls(cx, looks, crate::known::known().skin(&counter.name));
        }
        self.stage.show(ui, &colour);
        ui.keep_animating();
        ui.canvas(block().cover().inert(), |p, size| {
            let shade = |a: f32| kit::SHADE.alpha(a);
            p.gradient(size.to_rect(), Corners::SQUARE, 0.0, &[(0.0, shade(0.5)), (0.26, shade(0.0))]);
            p.gradient(size.to_rect(), Corners::SQUARE, 90.0, &[(0.0, shade(0.5)), (0.4, shade(0.0))]);
        });
        self.keys(ui);
        self.told(cx);

        if kit::top_bar(ui, "Cases") {
            return cx.ask(ig_shell::Ask::Back);
        }
        self.purse(ui, cx, counter);
        let at = kit::room(ui);
        if self.told.is_none() {
            row().inset(at.edge, Len::Auto, Len::Auto, 44.0).show(ui, |ui| {
                if waiting(ui, trouble.as_ref()) {
                    cx.desk.refresh(CASES);
                }
            });
            return;
        }
        self.kinds(ui, at);
        self.words(ui, cx, at);
        self.names(ui);
        match self.acts(ui, at) {
            Some(Act::Open) => self.open(cx, false),
            Some(Act::All) => self.open(cx, true),
            Some(Act::Equip) => self.equip(cx),
            Some(Act::Locker) => cx.open(Page::Locker),
            Some(Act::Chances) => self.chances = true,
            None => {}
        }
        if self.chances
            && let Some(kind) = self.kind()
        {
            self.chances = chances(ui, kind);
        }
    }

    /// While a case opens the page itself listens: a click, Enter or the space bar skips.
    fn keys(&mut self, ui: &mut Ui) {
        if self.phase != Phase::Busy && !self.stage.busy() {
            return;
        }
        let behind = block().cover().clickable_only().cursor(Cursor::Arrow).leaf(ui).clicked;
        let key = self.phase == Phase::Busy && (ui.shortcut(NamedKey::Enter) || ui.shortcut(" "));
        if behind || key {
            self.stage.skip(&mut self.say);
        }
    }

    fn purse(&mut self, ui: &mut Ui, cx: &Cx, counter: &Counter) {
        let Some(n) = self.count.now(counter.credits(), cx.now, cx.calm) else { return };
        let shake = self.shake.map_or(0.0, |t| {
            let t = (cx.now - t) as f32;
            if cx.calm { 0.0 } else { 9.0 * (-9.8 * t).exp() * (t * 36.0).sin() }
        });
        crate::bits::purse(ui, Some(n), 24.0, shake);
        // Where coins leave from: the coin in front of it.
        let at = kit::room(ui);
        let words = ig_items::count(n);
        let id = ui.res.text.shape(&[(&words, kit::words(24.0))]);
        let wide = ui.res.text.measure(id, f32::INFINITY, 0).x;
        self.count.at = vec2(at.w - at.edge - wide - 22.0, 51.0);
    }

    fn kinds(&mut self, ui: &mut Ui, at: Room) {
        let Some(told) = self.told.clone() else { return };
        let busy = self.phase == Phase::Busy;
        let seen = ui.animate(Id::global("case-kinds"), if busy { 0.0 } else { 1.0 }, Motion::linear(180.0));
        if seen < 0.01 {
            return;
        }
        let mut chosen = None;
        let el = row().at(at.edge, 112.0).gap(10.0).opacity(seen);
        (if busy { el.inert() } else { el }).show(ui, |ui| {
            let mut shoulders = kit::Shoulders::default();
            for (i, k) in told.cases.iter().enumerate() {
                let name = k.name.strip_suffix(" Case").unwrap_or(&k.name);
                let here = k.id == self.id;
                let one = slab("").key(i).small().chosen(here).pad(13.0).min_height(42.0);
                let r = one.holding(ui, |ui, cloth| {
                    let sym = symbol(&k.id).0[if here { 2 } else { 0 }];
                    icon(sym, 23.0).color(cloth.ink).show(ui);
                    line(name, kit::LABEL).color(cloth.ink).show(ui);
                });
                if r.clicked {
                    chosen = Some(k.id.clone());
                }
                shoulders.one(r.id, here);
            }
            if let Some(to) = shoulders.lead(ui, false) {
                chosen = Some(told.cases[to].id.clone());
            }
        });
        if let Some(id) = chosen
            && self.phase != Phase::Busy
            && self.opening.is_none()
        {
            if self.stage.busy() {
                self.stage.skip(&mut Vec::new());
            }
            self.count.free();
            self.up(id);
        }
    }

    /// What was in it, popping in.
    fn words(&mut self, ui: &mut Ui, cx: &Cx, at: Room) {
        let (Some(since), Some(item), true) = (self.words, self.got.first(), self.phase != Phase::Shelf) else {
            return;
        };
        let k = if cx.calm { 1.0 } else { part((cx.now - since) as f32, 0.0, 0.32) };
        let (name, style) = kit::name_big(&item.full_name(), 66.0);
        let style = TextStyle { line_height: 0.95, tracking: -0.03, ..style };
        let tier = item.tier();
        col().at(at.edge, 184.0).gap(12.0).width(at.w * 0.42 - at.edge * 0.42).show(ui, |ui| {
            let size = if k < 1.0 { back(k).max(0.0) } else { 1.0 };
            // It grows from its left edge.
            let id = ui.res.text.shape(&[(&name, style)]);
            let wide = ui.res.text.measure(id, at.w * 0.42, 0).x;
            let el = row().opacity((k * 4.0).min(1.0)).scale(size).offset((size - 1.0) * wide / 2.0, 0.0);
            el.width(wide + 2.0).show(ui, |ui| kit::on_picture(&name, style).max_lines(3).show(ui));
            let late = (1.0 - k).powi(5);
            row().opacity((k * 2.4).min(1.0)).offset(-20.0 * late, 0.0).show(ui, |ui| {
                kit::on_picture(crate::known::known().word(tier), kit::words(32.0)).color(lip(tier)).show(ui);
            });
        });
    }

    /// Under each one on the shelf.
    fn names(&mut self, ui: &mut Ui) {
        if self.phase != Phase::Shelf {
            return;
        }
        let all: Vec<_> = self.stage.spots().collect();
        let gap = if let [a, b, ..] = &all[..] { b.1.x - a.1.x } else { 216.0 };
        let wide = (gap - 6.0).min(216.0);
        for (i, (card, at)) in all.iter().enumerate() {
            let el = row().key(("spot", i)).at(at.x - wide / 2.0, at.y).width(wide).justify(Justify::Center);
            el.show(ui, |ui| {
                let style = TextStyle { line_height: 1.1, ..kit::words(if gap < 120.0 { 18.0 } else { 24.0 }) };
                kit::on_picture(&card.name, style).max_lines(3).center().show(ui);
            });
        }
    }

    fn acts(&mut self, ui: &mut Ui, at: Room) -> Option<Act> {
        let (phase, kind) = (self.phase, self.kind()?);
        if phase == Phase::Busy {
            return None;
        }
        let left = self.purse.waiting(kind);
        let price = (self.purse.pays(kind) == Pay::Credits).then_some(u64::from(kind.cost));
        let many = left.to_string();
        // What a case is paid with may change under somebody's finger.
        let pays = (self.purse.pays(kind) as u8, price, left > 0);
        let all = ("all", pays, left);
        let equipped = self.equipped;
        let mut act = None;
        row().inset(at.edge, Len::Auto, Len::Auto, 44.0).gap(20.0).align(Align::End).show(ui, |ui| {
            let mut press = |clicked: bool, what: Act| {
                if clicked {
                    act = Some(what);
                }
            };
            let first = Id::global("case-main");
            let main = |words, tone| {
                let one = slab(words).id(first).tone(tone).center().style(kit::words(32.0)).pad(18.0);
                one.min_width(200.0).min_height(76.0)
            };
            let more = |words| slab(words).key(words).min_height(56.0);
            let number = |ui: &mut Ui, ink: Color| {
                line(&many, kit::TEXT).color(ink.fade(0.85)).margin_left(7.2).show(ui);
            };
            match phase {
                Phase::Wait => {
                    let r = main("Open", Tone::Yellow).holding(ui, |ui, cloth| {
                        if let Some(price) = price {
                            Coins::on(price, kit::words(32.0), cloth.ink).show(ui);
                        }
                    });
                    press(meant(ui, &r, ("open", pays)), Act::Open);
                    if left > 1 {
                        let r = more("Open all").holding(ui, |ui, cloth| number(ui, cloth.ink));
                        press(meant(ui, &r, all), Act::All);
                    }
                }
                Phase::Shelf => {
                    let r = main("Locker", Tone::Yellow).show(ui);
                    press(meant(ui, &r, "locker"), Act::Locker);
                }
                _ => {
                    if equipped {
                        let r = main("Equipped", Tone::Paper).sym(symbols::CHECK).show(ui);
                        meant(ui, &r, "equipped");
                    } else {
                        let r = main("Equip", Tone::Yellow).show(ui);
                        press(meant(ui, &r, "equip"), Act::Equip);
                    }
                    let r = more("Open another").holding(ui, |ui, cloth| {
                        if left > 0 {
                            number(ui, cloth.ink);
                        } else if let Some(price) = price {
                            Coins::on(price, kit::LABEL, cloth.ink).show(ui);
                        }
                    });
                    press(meant(ui, &r, ("open", pays)), Act::Open);
                    if left > 1 {
                        let r = more("Open all").show(ui);
                        press(meant(ui, &r, all), Act::All);
                    }
                }
            }
            press(more("Chances").small().show(ui).clicked, Act::Chances);
            if ui.focused().is_none() && !self.chances {
                ui.focus_quietly(first);
            }
        });
        act
    }
}
