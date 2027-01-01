//! What we sell from our own car, what we could, and which car it is.

use std::collections::HashSet;

use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::{self, slab, symbols};

use super::{Here, Tab, Window, first, one, shelf};
use crate::cars::Cars;
use crate::pages::bits::coins;
use crate::pages::goods::{Good, Kind};
use crate::pages::stand::{Form, Mark, Stand};
use crate::tables::tables;
use crate::wire::ForSale;

/// One of the cars we have: what the server calls it, if it is not the one everybody has.
struct Own {
    good: Good,
    token: String,
}

fn garage(items: &[ig_items::Instance]) -> Vec<Own> {
    let t = tables();
    let own = |c: &crate::tables::Car| {
        let ours = items.iter().find(|i| i.def == c.id && i.state == "owned").map(|i| i.uid.clone());
        let token = if c.id == t.first_car { format!("def:{}", c.id) } else { ours? };
        let good = Good {
            uid: c.id.clone(),
            id: c.id.clone(),
            slot: Some(ig_items::Slot::Car),
            name: c.name.clone(),
            note: None,
            tier: c.tier,
            kind: Kind::More,
            mint: 0,
            glow: None,
            color: None,
            picture: format!("items/{}", c.id),
            look: Default::default(),
        };
        Some(Own { good, token })
    };
    t.garage.iter().filter_map(own).collect()
}

impl Window {
    pub(super) fn yours(&mut self, ui: &mut Ui, cx: &mut Cx, cars: &mut Cars, here: Here) {
        let (Here { us, .. }, Some(inv), Some(things)) = (here, here.inv, here.things) else { return };
        let Some(car) = cars.cars.get(&self.place).cloned() else { return };
        let shown: Vec<&str> = car.show.iter().map(|x| x.item.uid.as_str()).collect();
        let tab = *self.tab.get_or_insert(if things.is_empty() { Tab::Bag } else { Tab::Sale });
        let all = self.shelf.piles.take();
        let listed: HashSet<&str> = things.iter().map(|x| x.item.uid.as_str()).collect();
        let piles = all.iter().flatten().filter(|p| !listed.contains(first(p)));
        let piles: Vec<_> = piles.collect();
        let pick = self.pick.clone();
        let sale = (tab == Tab::Sale)
            .then(|| things.iter().find(|x| Some(&x.item.uid) == pick.as_ref()).or(things.first()))
            .flatten();
        let pile = (tab == Tab::Bag)
            .then(|| piles.iter().find(|p| Some(first(p)) == pick.as_deref()).or(piles.first()))
            .flatten();
        let most = tables().cars.show;
        col().expand(1.0).min_width(0.0).gap(10.0).show(ui, |ui| {
            row().min_height(44.0).gap(20.0).align(Align::Center).justify(Justify::Between).show(ui, |ui| {
                self.tabs(ui, cx, tab, things.len(), garage(&inv.items).len() > 1);
                coins(ui, inv.credits, kit::MID, kit::CREAM, false);
            });
            match tab {
                Tab::Sale => {
                    let empty = things.is_empty().then_some("Nothing on sale");
                    shelf(ui, "sale", empty, |ui| {
                        for x in things {
                            let on_car = shown.contains(&x.item.uid.as_str()) && things.len() > most;
                            let mark = if on_car { Mark::Car } else { Mark::None };
                            let on = sale.is_some_and(|s| s.item.uid == x.item.uid);
                            self.sells(ui, cx, x, (on, mark), us.name);
                        }
                    });
                }
                Tab::Bag => {
                    let empty = piles.is_empty().then_some("Nothing to sell");
                    shelf(ui, "bag", empty, |ui| {
                        for p in &piles {
                            let on = pile.is_some_and(|s| s.key == p.key);
                            let new = Stand::new(Id::global(("bag", &p.key)), &p.good, Form::CAR, us.name);
                            let stand = Stand { count: p.copies.len(), paper: on, press: true, ..new };
                            ui.scope(&p.key, |ui| {
                                if stand.show(ui).clicked {
                                    cx.sound("uiClick");
                                    self.pick = Some(first(p).into());
                                }
                            });
                        }
                    });
                }
                Tab::Car => shelf(ui, "car", None, |ui| {
                    for own in garage(&inv.items) {
                        let on = own.good.id == car.car;
                        let mark = if on { Mark::Check } else { Mark::None };
                        let new = Stand::new(Id::global(("car", &own.good.id)), &own.good, Form::CAR, us.name);
                        ui.scope(&own.good.id, |ui| {
                            if (Stand { paper: on, mark, press: true, ..new }).show(ui).clicked && !on {
                                cx.sound("equip");
                                self.drive(cx.desk, &own.token);
                            }
                        });
                    }
                }),
            }
            row().min_height(54.0).gap(12.0).show(ui, |ui| {
                if let Some(x) = sale.filter(|x| things.len() > most && !shown.contains(&x.item.uid.as_str())) {
                    let one = slab("Put it on the car").sym(symbols::CAR).center().min_width(150.0);
                    if one.show(ui).clicked {
                        cx.sound("equip");
                        let all = std::iter::once(x.item.uid.as_str()).chain(shown.iter().copied());
                        cars.show(all.map(str::to_owned).collect());
                    }
                }
                if slab("Drive off").center().min_width(150.0).show(ui).clicked {
                    cx.sound("uiBack");
                    cars.open(None);
                    cars.drive_off();
                }
                Window::leave(ui, cx, cars);
            });
        });
        let chosen = sale.map(|x| Good::of(&x.item)).or(pile.map(|p| p.good.clone()));
        let coins = inv.credits;
        match chosen {
            Some(good) => one(ui, cx, &good, us, false, |ui, cx| self.price(ui, cx, &good, sale, coins)),
            None => _ = block().width(330.0).rigid().leaf(ui),
        }
        self.shelf.piles = all;
    }

    fn tabs(&mut self, ui: &mut Ui, cx: &mut Cx, now: Tab, n: usize, cars: bool) {
        let sale = if n > 0 { format!("On sale {n}") } else { "On sale".into() };
        let all = [
            (Tab::Sale, sale.as_str(), symbols::TAG),
            (Tab::Bag, "Sell", symbols::PLUS),
            (Tab::Car, "Car", symbols::CAR),
        ];
        let all = &all[..if cars { 3 } else { 2 }];
        row().gap(8.0).show(ui, |ui| {
            let (mut ids, mut to) = ([Id::global("car-tabs"); 3], None);
            for (i, (tab, words, sign)) in all.iter().enumerate() {
                let one = slab(words).key(tab).sym(*sign).small().pad(13.0).chosen(*tab == now);
                let r = one.min_height(40.0).show(ui);
                ids[i] = r.id;
                if r.clicked {
                    to = Some(i);
                }
            }
            let chosen = all.iter().position(|t| t.0 == now);
            if let Some(to) = kit::place::tabs(ui, chosen, &ids[..all.len()], false).or(to) {
                cx.sound("tabSwitch");
                (self.pick, self.tab) = (None, Some(all[to].0));
            }
        });
    }

    fn sells(&mut self, ui: &mut Ui, cx: &mut Cx, x: &ForSale, (on, mark): (bool, Mark), you: &str) {
        let good = Good::of(&x.item);
        let new = Stand::new(Id::global(("ours", &x.item.uid)), &good, Form::CAR, you);
        let stand = Stand { price: Some(x.price), paper: on, mark, press: true, ..new };
        ui.scope(&x.item.uid, |ui| {
            if stand.show(ui).clicked {
                cx.sound("uiClick");
                self.pick = Some(x.item.uid.clone());
            }
        });
    }
}
