//! For how much? What it costs to put up, and what comes back when it sells: `Sell` of
//! `live/pages/Market.tsx` with `live/price.ts`.

use aim_ui::prelude::*;
use ig_desk::Desk;
use ig_items::{Instance, all, count};
use ig_shell::kit::{self, Tone, slab};

use crate::bits::{Coins, Typed, WRONG, coin, question};
use crate::thing::Thing;
use crate::tile::{Form, Looks, ware};
use crate::wire::Sales;

/// What was paid for things of this kind.
pub fn sales_path(def: &str) -> String {
    format!("/market/history/{def}")
}

pub struct Sell {
    pub item: Instance,
    thing: Thing,
    path: String,
    /// The price as it stands in the field, and whether somebody typed it.
    text: String,
    typed: bool,
    usual: Option<u32>,
    last: Option<u32>,
    opened: bool,
}

/// What the dialog asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Act {
    Close,
    /// For this much.
    List(u32),
}

impl Sell {
    pub fn new(item: &Instance) -> Sell {
        let thing = Thing::copy(item);
        let mut s = Sell {
            path: sales_path(&item.def),
            item: item.clone(),
            thing,
            text: String::new(),
            typed: false,
            usual: None,
            last: None,
            opened: false,
        };
        s.text = s.first().to_string();
        s
    }

    fn floor(&self) -> u32 {
        all().market().floor(self.thing.tier)
    }

    /// What it would cost if nobody said anything.
    fn first(&self) -> u32 {
        self.floor().max(self.usual.unwrap_or(self.floor() * 2))
    }

    fn hear(&mut self, sales: &Sales) {
        let usual = sales.usual();
        self.last = sales.last_like(&self.item);
        if usual != self.usual {
            self.usual = usual;
            if !self.typed {
                self.text = self.first().to_string();
            }
        }
    }

    fn price(&self) -> u32 {
        self.text.parse().unwrap_or(0)
    }

    fn wrong(&self, coins: u64) -> Option<String> {
        let (n, rules) = (self.price(), all().market());
        match n {
            n if n < self.floor() => Some(format!("At least {}", count(self.floor().into()))),
            n if n > rules.max_price => Some(format!("At most {}", count(rules.max_price.into()))),
            n if coins < rules.fee(n).into() => Some("Not enough coins for the fee".into()),
            _ => None,
        }
    }

    pub fn view(&mut self, ui: &mut Ui, desk: &mut Desk, you: &str, coins: u64, busy: bool) -> Option<Act> {
        if let Some(sales) = desk.get::<Sales>(&self.path).now {
            self.hear(&sales);
        }
        let mut act = None;
        let wrong = self.wrong(coins);
        let (n, rules) = (self.price(), all().market());
        let open = question(ui, "sell", 620.0, |ui| {
            line("Sell", kit::big(52.0)).color(kit::CREAM).show(ui);
            row().gap(30.0).align(Align::End).show(ui, |ui| {
                block().size(184.0, Form::for_slot(self.thing.slot()).high).rigid().show(ui, |ui| {
                    let form = Form::for_slot(self.thing.slot());
                    let looks = Looks::plain(&self.thing, form, false, you);
                    ware(ui, (Id::global("sell-tile"), Vec2::ZERO), &self.thing, looks, |_, _| {});
                });
                col().gap(16.0).expand(1.0).show(ui, |ui| {
                    if self.field(ui, wrong.as_deref().filter(|_| self.typed)) && !busy && wrong.is_none() {
                        act = Some(Act::List(n));
                    }
                    if let Some(usual) = self.usual.filter(|u| *u != n) {
                        let words = format!("Usual price {}", count(usual.into()));
                        row().show(ui, |ui| {
                            if slab(&words).key("usual").small().show(ui).clicked {
                                (self.text, self.typed) = (self.floor().max(usual).to_string(), true);
                            }
                        });
                    }
                    col().gap(9.0).show(ui, |ui| {
                        if let Some(last) = self.last {
                            sum(ui, "Last sold", Coins::on(last.into(), kit::LABEL, kit::CREAM));
                        }
                        sum(ui, "Fee now", Coins::on(rules.fee(n).into(), kit::LABEL, kit::CREAM));
                        sum(ui, "You get", Coins::on(rules.net(n).into(), kit::MID, kit::CREAM).gain());
                    });
                });
            });
            row().gap(14.0).margin_bottom(7.0).show(ui, |ui| {
                let go = slab("Sell").key("do").tone(Tone::Yellow).center().busy(busy).off(wrong.is_some());
                if go.show(ui).clicked {
                    act = Some(Act::List(n));
                }
                if slab("Cancel").center().show(ui).clicked {
                    act = Some(Act::Close);
                }
            });
        });
        if open { act } else { Some(Act::Close) }
    }

    /// True: Enter was pressed in it.
    fn field(&mut self, ui: &mut Ui, wrong: Option<&str>) -> bool {
        let id = Id::global("sell-price");
        let mut enter = false;
        col().gap(8.0).show(ui, |ui| {
            line("Price", kit::LABEL).color(kit::CREAM).show(ui);
            let typed = Typed {
                id,
                hint: "",
                most: 7,
                accept: |c| c.is_ascii_digit(),
                wrong: wrong.is_some(),
                right: false,
                high: 46.0,
            };
            let r = typed.show(ui, row(), &mut self.text, |ui| coin(ui, 24.0));
            self.typed |= r.changed;
            enter = r.submitted;
            if let Some(words) = wrong {
                line(words, kit::TEXT).color(WRONG).show(ui);
            }
        });
        if !std::mem::replace(&mut self.opened, true) {
            ui.focus(id);
        }
        enter
    }
}

fn sum(ui: &mut Ui, words: &str, coins: Coins) {
    let high = if coins.gain { 39.0 } else { 23.5 };
    row().key(words).min_height(high).justify(Justify::Between).align(Align::Center).show(ui, |ui| {
        line(words, coins.style).color(kit::CREAM).show(ui);
        coins.show(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_price_is_checked_before_it_is_sent() {
        // A legendary hat.
        let item = r#"{ "uid": "u1", "def": "hat.tophat", "tradable": true, "state": "owned" }"#;
        let mut s = Sell::new(&serde_json::from_str(item).unwrap());
        let floor = s.floor();
        assert_eq!(s.text, (floor * 2).to_string());
        assert_eq!(s.wrong(1_000_000), None);
        assert_eq!(s.wrong(0).as_deref(), Some("Not enough coins for the fee"));

        // What the server said of "hat.tophat" after two sales.
        let sales = r#"{ "def": "hat.tophat", "sales": [
            { "price": 900, "soldAt": 2, "quality": ["unusual"], "effect": "fx.x" },
            { "price": 410, "soldAt": 1, "quality": [], "effect": null }], "suggested": 655.5 }"#;
        s.hear(&serde_json::from_str(sales).unwrap());
        assert_eq!((s.text.as_str(), s.last, s.usual), ("656", Some(410), Some(656)));

        // What somebody typed stays.
        (s.text, s.typed) = ("5".into(), true);
        s.hear(&Sales { suggested: Some(700.0), ..Sales::default() });
        assert_eq!(s.text, "5");
        assert_eq!(s.wrong(1_000_000), Some(format!("At least {floor}")));
        s.text = "9999999".into();
        assert_eq!(s.wrong(u64::MAX).as_deref(), Some("At most 1,000,000"));
    }
}
