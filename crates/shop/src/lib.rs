//! What one owns and buys: the locker, the market, cases, the Top Shelf, trades.

use aim_ui::prelude::*;
use ig_shell::{Ask, Cx, Page, Pages};
use serde_json::Value;

use crate::cases::Cases;
use crate::counter::Counter;
use crate::locker::{Door, Locker};
use crate::market::{Market, Side};
use crate::reason::reason;
use crate::till::Done;
use crate::trades::Trades;
use crate::wire::{CASES, INVENTORY, TRADES};

mod bits;
mod cases;
mod counter;
mod face;
mod known;
mod locker;
mod market;
mod medals;
mod reason;
mod search;
mod sell;
mod shelf;
mod stand;
mod thing;
mod tile;
mod till;
#[cfg(test)]
mod town;
mod trades;
mod wall;
mod wire;

/// The game draws the robots and things of our pages. With `false` flat pictures of them stand there, or
/// nobody does.
pub const DOLLS: bool = true;

#[derive(Default)]
pub struct Shop {
    counter: Counter,
    market: Market,
    locker: Locker,
    cases: Cases,
    trades: Trades,
    /// What the next page is opened with.
    door: Option<Door>,
    /// Whom the next offer is to.
    to: Option<String>,
    /// Whose things these are: `Desk::turn`.
    turn: u32,
}

impl Shop {
    /// Somebody else signed in, or nobody is any more: nothing of what was there is ours.
    fn whose(&mut self, cx: &Cx) {
        if self.turn != cx.desk.turn() {
            *self = Shop { turn: cx.desk.turn(), ..Shop::default() };
        }
    }

    fn done(&mut self, done: &Done, cx: &mut Cx) {
        if self.cases.done(done) {
            return;
        }
        if let Err(t) = &done.result {
            cx.ask(Ask::Tell(reason(t)));
            cx.sound("uiError");
        }
        self.market.done(done, cx);
        self.trades.done(done, cx);
    }

    fn go(&mut self, door: Door, cx: &mut Cx) {
        cx.open(match door {
            Door::Cases(_) => Page::Cases,
            Door::Market(Side::Shelf, _) => Page::Shelf,
            Door::Market(..) => Page::Market,
            Door::Trades(_) => Page::Trades,
        });
        self.door = Some(door);
    }
}

/// What one has may have changed elsewhere.
fn ask_again(cx: &mut Cx) {
    for path in [INVENTORY, CASES, TRADES] {
        cx.desk.refresh(path);
    }
}

impl Pages for Shop {
    fn has(&self, page: Page) -> bool {
        matches!(page, Page::Locker | Page::Market | Page::Shelf | Page::Cases | Page::Trades)
    }

    fn view(&mut self, page: Page, ui: &mut Ui, cx: &mut Cx) {
        self.whose(cx);
        self.counter.look(cx);
        match page {
            Page::Market | Page::Shelf => self.market.view(ui, cx, &mut self.counter),
            Page::Locker => {
                if let Some(door) = self.locker.view(ui, cx, &mut self.counter) {
                    self.go(door, cx);
                }
            }
            Page::Cases => self.cases.view(ui, cx, &mut self.counter),
            Page::Trades => self.trades.view(ui, cx, &mut self.counter),
            _ => {}
        }
    }

    fn opened(&mut self, page: Page, cx: &mut Cx) {
        self.locker.left(cx);
        self.cases.left();
        let (door, to) = (self.door.take(), self.to.take());
        if !self.has(page) {
            return;
        }
        self.whose(cx);
        ask_again(cx);
        match page {
            Page::Market => {
                let (side, sell) = match door {
                    Some(Door::Market(side, uid)) => (side, uid),
                    _ => (Side::Buy, None),
                };
                self.market.opened(cx, side, sell, self.counter.inv.as_deref());
            }
            Page::Shelf => self.market.opened(cx, Side::Shelf, None, self.counter.inv.as_deref()),
            Page::Locker => self.locker.opened(cx),
            Page::Cases => {
                let kind = if let Some(Door::Cases(kind)) = door { kind } else { None };
                self.cases.opened(cx, kind);
            }
            Page::Trades => {
                let uid = if let Some(Door::Trades(uid)) = door { uid } else { None };
                self.trades.opened(cx, uid, to);
            }
            _ => {}
        }
    }

    fn trade(&mut self, name: &str) {
        self.to = Some(name.into());
    }

    fn holds(&self) -> bool {
        self.cases.holds()
    }

    fn heard(&mut self, kind: &str, _message: &Value, cx: &mut Cx) {
        // A match earned something, or a trade at a stand in the Plaza moved something.
        if matches!(kind, "progression" | "hub-trade-end" | "hub-sold") {
            ask_again(cx);
        }
    }

    fn step(&mut self, _dt: f32, cx: &mut Cx) {
        if let Some(done) = self.counter.till.step(cx.desk) {
            self.done(&done, cx);
        }
        self.locker.step(cx);
        self.cases.step(cx);
    }
}
