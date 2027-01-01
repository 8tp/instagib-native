//! Offers between two players: the ones waiting, the last ones, and a new one.
//! `live/pages/Trades.tsx`.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_shell::kit::{self, Tone, slab, symbols};
use ig_shell::{Ask, Cx};

use crate::bits::{self, SIDE, Tab, Tabs, agreed, asking, long, nothing, waiting};
use crate::counter::{Counter, bought, same};
use crate::stand::{Picked, stand};
use crate::till::{Done, Order};
use crate::wire::{INVENTORY, TRADES, Trades as Told};

mod new;
mod row;

use new::NewOffer;
use row::{Row, line_of};

/// How wide the lists at the right are, and how many of the finished ones are shown.
const WIDE: f32 = 772.0;
const PAST: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
enum Side {
    #[default]
    Offers,
    New,
}

/// What a press on an offer asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Accept(u64),
    Decline(u64),
    Cancel(u64),
}

#[derive(Default)]
pub struct Trades {
    side: Side,
    told: Option<Arc<Told>>,
    trouble: Option<Trouble>,
    rows: Vec<Row>,
    new: NewOffer,
    /// By the server's clock, when the page was opened.
    since: f64,
    turn: f32,
}

impl Trades {
    /// `first`: this copy is to be given away. `who`: to them.
    pub fn opened(&mut self, cx: &mut Cx, first: Option<String>, who: Option<String>) {
        let side = if first.is_some() || who.is_some() { Side::New } else { Side::Offers };
        let new = NewOffer::with(first, who, cx.desk);
        *self = Trades { side, since: cx.clock, turn: self.turn, new, ..Trades::default() };
    }

    fn look(&mut self, cx: &mut Cx, counter: &Counter) {
        let seen = cx.desk.get::<Told>(TRADES);
        self.trouble = seen.trouble;
        if !same(&seen.now, &self.told) {
            self.told = seen.now;
            let t = self.told.as_deref();
            let all =
                t.into_iter().flat_map(|t| t.incoming.iter().chain(&t.outgoing).chain(t.history.iter().take(PAST)));
            self.rows = all.map(|t| Row::of(t, &counter.name, self.since)).collect();
        }
        self.new.look(cx.desk, counter.inv.as_ref());
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter) {
        self.look(cx, counter);
        let kit::Room { w, h, edge } = kit::room(ui);
        bits::backdrop(ui, &SIDE);
        if self.side == Side::Offers {
            let worn = counter.inv.as_ref().map(|i| i.looks.clone()).unwrap_or_default();
            stand(
                ui,
                cx,
                (vec2(edge + 250.0, h - 56.0), 440.0),
                &counter.name,
                &worn,
                None,
                (&mut self.turn, &mut Picked::default()),
            );
        }
        if kit::top_bar(ui, "Trades") {
            cx.ask(Ask::Back);
        }
        bits::purse(ui, counter.credits(), 26.0, 0.0);
        self.tabs(ui, edge);
        let at = rect(w - edge - WIDE, 104.0, WIDE, h - 104.0);
        match self.side {
            Side::Offers => {
                if let Some(act) = self.offers(ui, cx, counter, at) {
                    let order = match act {
                        Act::Accept(id) => Order::Accept(id),
                        Act::Decline(id) => Order::Decline(id),
                        Act::Cancel(id) => Order::Cancel(id),
                    };
                    counter.till.send(cx.desk, order);
                }
            }
            Side::New => {
                let gate = self.told.as_ref().map(|t| &t.gate);
                if let Some(offer) = self.new.view(ui, cx.desk, counter, gate, at) {
                    counter.till.send(cx.desk, Order::Offer(offer));
                }
            }
        }
    }

    fn tabs(&mut self, ui: &mut Ui, edge: f32) {
        let tab = |id, sym, label, count| Tab { id, sym, label, count, gap: false, new: false };
        let waiting = self.told.as_ref().map_or(0, |t| t.incoming.len());
        let tabs =
            [tab(Side::Offers, symbols::TRADES, "Offers", waiting), tab(Side::New, symbols::PLUS, "New offer", 0)];
        block().at(edge, 112.0).show(ui, |ui| Tabs::PAGE.show(ui, &mut self.side, &tabs));
    }

    fn offers(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &Counter, at: Rect) -> Option<Act> {
        let mut act = None;
        col().at(at.x, at.y).size(at.w, at.h).show(ui, |ui| {
            if self.told.is_none() {
                if waiting(ui, self.trouble.as_ref()) {
                    cx.desk.refresh(TRADES);
                    cx.desk.refresh(INVENTORY);
                }
                return;
            }
            if self.rows.is_empty() {
                return nothing(ui, "No offers", |_| {});
            }
            let el = col().expand(1.0).margin_x(-16.0).pads(16.0, 8.0, 24.0, 44.0).gap(10.0);
            long(ui, Id::global("trades-wall"), el, 96.0, |ui| {
                for r in &self.rows {
                    let pressed = line_of(ui, r, &counter.name, counter.coins(), counter.till.busy());
                    act = pressed.or(act);
                }
            });
        });
        act
    }

    /// An order came back.
    pub fn done(&mut self, done: &Done, cx: &mut Cx) {
        match (&done.order, &done.result) {
            (Order::Accept(_), Ok(_)) => bought(cx, "Traded".into()),
            (Order::Offer(o), Ok(_)) => {
                bought(cx, format!("Sent to {}", o.to));
                self.new = NewOffer::default();
                self.side = Side::Offers;
            }
            _ => {}
        }
    }
}

/// "Accept", which asks once more before it does it.
fn accept(ui: &mut Ui, id: Id, off: bool, busy: bool) -> bool {
    let words = if asking(ui, id) { "Trade?" } else { "Accept" };
    let r = slab(words).id(id).small().tone(Tone::Yellow).center().off(off).busy(busy).show(ui);
    r.clicked && agreed(ui, id, true)
}
