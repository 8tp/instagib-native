//! What somebody sells from their car.

use aim_ui::prelude::*;
use ig_shell::kit::{self, Tone, slab, symbols};
use ig_shell::{Ask, Cx};

use super::{GONE, Here, SURE, Window, one, shelf, sum};
use crate::cars::Cars;
use crate::pages::bits::coins;
use crate::pages::goods::Good;
use crate::pages::stand::{Form, Stand, title};
use crate::pages::trade::Who;
use crate::talk::Talk;
use crate::wire::{ForSale, Gate, Kind};
use crate::words::{gate_no, number as written};

impl Window {
    pub(super) fn theirs(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        (cars, talk): (&mut Cars, &mut Talk),
        here: Here,
        (them, gate): (Who, &Gate),
    ) {
        let Here { us, inv, things } = here;
        let all = things.unwrap_or(&[]);
        let found = all.iter().position(|x| Some(&x.item.uid) == self.pick.as_ref());
        let chosen = all.get(found.unwrap_or(0));
        self.notice(cx, things, chosen);
        let no = gate_no(gate);
        col().expand(1.0).min_width(0.0).gap(10.0).show(ui, |ui| {
            row().min_height(44.0).gap(20.0).align(Align::Center).justify(Justify::Between).show(ui, |ui| {
                title(ui, (them.name, them.looks), them.name, 38.0, kit::CREAM, false);
                Window::purse(ui, inv);
            });
            let empty = things.filter(|t| t.is_empty()).map(|_| "Nothing on sale");
            shelf(ui, "theirs", empty, |ui| {
                for x in all {
                    let good = Good::of(&x.item);
                    let on = chosen.is_some_and(|c| c.item.uid == x.item.uid);
                    let id = Id::global(("sells", &x.item.uid));
                    let new = Stand::new(id, &good, Form::CAR, us.name);
                    let stand = Stand { price: Some(x.price), paper: on, press: true, ..new };
                    ui.scope(&x.item.uid, |ui| {
                        if stand.show(ui).clicked {
                            cx.sound("equip");
                            self.pick = Some(x.item.uid.clone());
                            self.sure = None;
                        }
                    });
                }
            });
            row().min_height(54.0).gap(12.0).show(ui, |ui| {
                let who = cars.cars.get(&self.place).map(|c| c.who.clone()).unwrap_or_default();
                let p = talk.people.get(&who).filter(|p| p.trades && no.is_none());
                if let Some(busy) = p.map(|p| p.busy) {
                    let asked = talk.asked.iter().any(|a| a.to == who);
                    let words = if asked { "Asked" } else { "Ask for a trade" };
                    let sign = if asked { symbols::CHECK } else { symbols::TRADES };
                    let one = slab(words).key("ask").sym(sign).off(asked || busy).center().min_width(150.0);
                    if one.show(ui).clicked {
                        cx.sound("uiClick");
                        talk.ask(&who, Kind::Trade, Some(self.place));
                    }
                }
                Window::leave(ui, cx, cars);
            });
        });
        let Some(x) = chosen else {
            block().width(330.0).rigid().leaf(ui);
            return;
        };
        let good = Good::of(&x.item);
        one(ui, cx, &good, us, true, |ui, cx| {
            if let Some(usual) = x.usual {
                sum(ui, "Usual price", usual.round() as i64, false);
            }
            if let Some(no) = &no {
                let style = kit::MID.line_height(1.1);
                text(no, style).color(kit::CREAM).margin_top(12.0).margin_bottom(4.0).show(ui);
            } else if let Some(inv) = inv {
                self.buys(ui, cx, x, inv.credits);
            }
        });
    }

    /// Asked once more for how much, on the same slab.
    fn buys(&mut self, ui: &mut Ui, cx: &mut Cx, x: &ForSale, purse: i64) {
        let (poor, busy, now) = (purse < x.price, self.busy(), ui.now());
        let sure = self.sure.is_some_and(|(id, at)| id == x.id && now - at < SURE);
        if let Some((_, at)) = self.sure.filter(|_| sure) {
            ui.wake_at(at + SURE);
        }
        let words = format!("Buy for {}?", written(x.price));
        // (With a new price it is another listing, and another button.)
        let one = slab(if sure { &words } else { "" }).id(Id::global(("buy", x.id))).center().style(kit::MID);
        let tone = if poor { Tone::Plum } else { Tone::Yellow };
        let one = one.tone(tone).off(poor).busy(busy).min_height(54.0).margin_top(6.0);
        let r = one.holding(ui, |ui, cloth| {
            if !sure {
                row().gap(14.0).align(Align::Center).show(ui, |ui| {
                    line("Buy", kit::MID).color(cloth.ink).show(ui);
                    coins(ui, x.price, kit::MID, cloth.ink, false);
                });
            }
        });
        if !r.clicked {
            return;
        }
        cx.sound("uiClick");
        if sure {
            self.sure = None;
            self.buy(cx.desk, x);
        } else {
            self.sure = Some((x.id, now));
        }
    }

    /// Somebody was faster, or the owner took it back: said once, and never about what we just bought.
    /// A new price takes it off for a moment, so it waits a little.
    fn notice(&mut self, cx: &mut Cx, things: Option<&[ForSale]>, chosen: Option<&ForSale>) {
        let Some(things) = things else { return };
        if let Some((good, since)) = &mut self.seen {
            if things.iter().any(|x| x.item.uid == good.uid) {
                *since = None;
            } else if self.bought.as_ref() == Some(&good.uid) {
                self.seen = None;
            } else {
                if cx.now - *since.get_or_insert(cx.now) < GONE {
                    return;
                }
                cx.ask(Ask::Tell(format!("{} is gone", good.name)));
                self.seen = None;
            }
        }
        if let Some(x) = chosen
            && self.seen.as_ref().is_none_or(|(g, _)| g.uid != x.item.uid)
        {
            self.seen = Some((Good::of(&x.item), None));
        }
    }
}
