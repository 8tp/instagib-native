//! What other players sell, what one could sell, and what one has on sale: `live/pages/Market.tsx`.
//! Our robot at the left has on what was picked.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_items::count;
use ig_shell::kit::{self, Tone, slab, symbols};
use ig_shell::{Ask, Cx, Page};

use crate::bits::{self, Coins, SIDE, Sure, Tab, Tabs, Typed, buy_face, long, nothing, sure, waiting};
use crate::counter::{Counter, bought, refuse, same};
use crate::reason::reason;
use crate::search::{KINDS, ORDERS, Row, Search, laid, rarities};
use crate::sell::{self, Sell, sales_path};
use crate::shelf::{self, Shelf};
use crate::stand::{Picked, stand};
use crate::thing::{Thing, precious};
use crate::tile::{Form, Looks, NOTE, note, note_words, ware};
use crate::till::{Done, Order};
use crate::wall::{Laid, Wall};
use crate::wire::{Inventory, Listing, MINE, Mine, SHELF, Sales};

/// From here on a price is asked about again.
pub const SURE_FROM: u32 = 800;
/// How wide four tiles are, and where they begin.
const WIDE: f32 = 772.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Buy,
    Sell,
    Mine,
    Shelf,
}

#[derive(Default)]
pub struct Market {
    side: Side,
    search: Search,
    shelf: Shelf,
    /// What we could sell, and from which answer that is.
    owned: Vec<Thing>,
    owned_laid: Laid,
    inv: Option<Arc<Inventory>>,
    mine: Option<Vec<Row>>,
    mine_laid: Laid,
    mine_from: Option<Arc<Mine>>,
    mine_trouble: Option<Trouble>,
    /// A copy's uid, or an id on the Top Shelf.
    picked: Option<String>,
    sell: Option<Sell>,
    turn: f32,
    /// When that was.
    picked_at: Picked,
}

/// What was pressed on a page.
enum Act {
    Pick(String),
    Buy(Listing),
    TakeBack(Listing),
    /// Put this copy up.
    Sell(String),
    Shelf(shelf::Act),
    SignIn,
    Poor,
}

/// Who looks, and what they can pay.
#[derive(Clone, Copy)]
struct Who<'a> {
    name: &'a str,
    known: bool,
    coins: u64,
    busy: bool,
}

impl Market {
    /// `sell`: this copy is to be put up at once.
    pub fn opened(&mut self, cx: &mut Cx, side: Side, sell: Option<String>, inv: Option<&Inventory>) {
        *self = Market { side, turn: self.turn, ..Market::default() };
        self.sell = sell.and_then(|uid| Some(Sell::new(inv?.item(&uid)?)));
        cx.desk.refresh(MINE);
        cx.desk.refresh(SHELF);
        cx.desk.forget("/market/history/");
        self.search.ask(cx.desk);
    }

    fn look(&mut self, cx: &mut Cx, counter: &Counter) {
        if !same(&counter.inv, &self.inv) {
            self.inv = counter.inv.clone();
            let items = self.inv.iter().flat_map(|i| &i.items).filter(|i| i.state == "owned" && i.tradable);
            self.owned = items.map(Thing::copy).collect();
            self.owned_laid = Laid::four(self.owned.iter().map(|t| Form::for_slot(t.slot()).high));
        }
        let mine = cx.desk.get::<Mine>(MINE);
        self.mine_trouble = mine.trouble;
        if !same(&mine.now, &self.mine_from) {
            self.mine = mine.now.as_ref().map(|m| m.listings.iter().map(Row::of).collect());
            self.mine_from = mine.now;
            self.mine_laid = laid(self.mine.as_deref().unwrap_or_default());
        }
        self.shelf.look(cx.desk);
        if self.side == Side::Shelf {
            self.shelf.seen(cx.desk);
        }
        if self.side == Side::Buy && self.search.step(cx.desk, cx.now) {
            self.picked = None;
        }
    }

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter) {
        self.look(cx, counter);
        let kit::Room { w, h, edge } = kit::room(ui);
        bits::backdrop(ui, &SIDE);
        let worn = counter.inv.as_ref().map(|i| i.looks.clone()).unwrap_or_default();
        let on = self.picked.as_deref().and_then(|key| self.thing(key)).cloned();
        let foot = vec2(edge + 250.0, h - 56.0);
        if stand(ui, cx, (foot, 440.0), &counter.name, &worn, on.as_ref(), (&mut self.turn, &mut self.picked_at)) {
            return;
        }
        if kit::top_bar(ui, "Market") {
            cx.ask(Ask::Back);
        }
        bits::purse(ui, counter.credits(), 26.0, 0.0);
        self.tabs(ui, edge);

        let signed = cx.desk.me().signed_in();
        let name = counter.name.clone();
        let who = Who { name: &name, known: signed, coins: counter.coins(), busy: counter.till.busy() };
        let mut act = None;
        col().at(w - edge - WIDE, 104.0).size(WIDE, h - 104.0).show(ui, |ui| {
            act = match self.side {
                Side::Buy => self.buy(ui, cx, who),
                Side::Sell => self.sell(ui, cx, who, counter.inv.is_some()),
                Side::Mine => self.on_sale(ui, cx, who),
                Side::Shelf => self.top_shelf(ui, cx, who),
            };
        });
        if let Some(act) = act {
            self.act(act, cx, counter);
            ui.again();
        }
        self.dialog(ui, cx, counter, who);
    }

    fn tabs(&mut self, ui: &mut Ui, edge: f32) {
        let tab = |id, sym, label| Tab { id, sym, label, count: 0, gap: false, new: false };
        let tabs = [
            tab(Side::Buy, symbols::TAG, "Buy"),
            tab(Side::Sell, symbols::PLUS, "Sell"),
            Tab { count: self.mine.as_ref().map_or(0, Vec::len), ..tab(Side::Mine, symbols::WATCH, "On sale") },
            Tab {
                gap: true,
                new: self.shelf.news() && self.side != Side::Shelf,
                ..tab(Side::Shelf, symbols::CROWN, "Top Shelf")
            },
        ];
        block().at(edge, 112.0).show(ui, |ui| {
            if Tabs::PAGE.show(ui, &mut self.side, &tabs) {
                self.picked = None;
            }
        });
    }

    /// What is picked, wherever it is from.
    fn thing(&self, key: &str) -> Option<&Thing> {
        let rows =
            |rows: &'_ Option<Vec<Row>>| -> Option<usize> { rows.as_ref()?.iter().position(|r| r.thing.key == key) };
        match self.side {
            Side::Buy => rows(&self.search.rows).map(|i| &self.search.rows.as_deref().unwrap_or_default()[i].thing),
            Side::Mine => rows(&self.mine).map(|i| &self.mine.as_deref().unwrap_or_default()[i].thing),
            Side::Sell => self.owned.iter().find(|t| t.key == key),
            Side::Shelf => self.shelf.thing(key),
        }
    }

    // --- what others sell

    fn buy(&mut self, ui: &mut Ui, cx: &mut Cx, who: Who) -> Option<Act> {
        if self.filter(ui, cx) {
            self.picked = None;
            self.search.ask(cx.desk);
        }
        let Some(rows) = &self.search.rows else {
            if waiting(ui, self.search.trouble.as_ref()) {
                self.search.ask(cx.desk);
            }
            return None;
        };
        if rows.is_empty() {
            if self.search.query.narrow() {
                if nothing(ui, "Nothing found", |ui| slab("Show all").two(None).sym(symbols::REDO).show(ui).clicked) {
                    (self.search.text, self.search.query) = Default::default();
                    self.search.ask(cx.desk);
                }
            } else if nothing(ui, "Nothing on sale", sell_slab) {
                self.side = Side::Sell;
            }
            return None;
        }
        let (mut act, mut more) = (None, false);
        scrolled(ui, "buy", |ui, scroll| {
            act = listings(ui, cx, scroll, (rows, &self.search.laid), self.picked.as_deref(), who, false);
            if self.search.has_more() {
                row().margin_top(20.0).show(ui, |ui| {
                    more = slab("More").small().busy(self.search.waiting()).show(ui).clicked;
                });
            }
        });
        if more {
            self.search.more();
        }
        if let Some(t) = self.search.trouble.take() {
            cx.ask(Ask::Tell(reason(&t)));
        }
        act
    }

    /// True: something else is wanted.
    fn filter(&mut self, ui: &mut Ui, cx: &Cx) -> bool {
        let mut other = false;
        row().gap(12.0).height(38.0).margin_bottom(18.0).rigid().show(ui, |ui| {
            let typed = Typed {
                id: Id::global("market-search"),
                hint: "Search",
                most: 40,
                accept: |c| !c.is_control(),
                wrong: false,
                right: false,
                high: 38.0,
            };
            if typed.show(ui, row().expand(1.0), &mut self.search.text, |_| {}).changed {
                self.search.touched = Some(cx.now);
                ui.wake_at(cx.now + 0.3);
            }
            let q = &mut self.search.query;
            other |= kit::select(ui, Id::global("market-kind"), 172.0, &mut q.kind, &KINDS);
            other |= kit::select(ui, Id::global("market-rare"), 172.0, &mut q.rare, rarities());
            other |= kit::select(ui, Id::global("market-order"), 172.0, &mut q.order, &ORDERS);
        });
        other
    }

    // --- what is ours

    fn sell(&mut self, ui: &mut Ui, cx: &mut Cx, who: Who, known: bool) -> Option<Act> {
        if !known {
            waiting(ui, None);
            return None;
        }
        if self.owned.is_empty() {
            let open =
                |ui: &mut Ui| slab("Open a case").two(None).tone(Tone::Yellow).sym(symbols::CRATE).show(ui).clicked;
            if nothing(ui, "Nothing to sell", open) {
                cx.open(Page::Cases);
            }
            return None;
        }
        let mut act = None;
        scrolled(ui, "sell", |ui, scroll| {
            let id = |i: usize| Id::global(("market-own", &self.owned[i].key));
            let open = self.owned.iter().position(|t| self.picked.as_ref() == Some(&t.key)).map(|i| (i, id(i)));
            let wall = Wall { scroll, top: 8.0, laid: &self.owned_laid, open };
            wall.show(ui, |ui, i, at| {
                let t = &self.owned[i];
                let chosen = open.is_some_and(|(o, _)| o == i);
                let looks = Looks::plain(t, Form::for_slot(t.slot()), chosen, who.name);
                let r = ware(ui, (id(i), at), t, looks, |ui, _| {
                    let s = Sure::on_tile(("sell", 0), false, "", Tone::Yellow, false);
                    let words = |ui: &mut Ui, cloth: kit::Cloth| {
                        line("Sell", kit::LABEL).color(cloth.ink).show(ui);
                    };
                    if chosen && sure(ui, id(i).child("sell"), s, words) {
                        act = Some(Act::Sell(t.key.clone()));
                    }
                });
                if r.clicked && act.is_none() {
                    act = Some(Act::Pick(t.key.clone()));
                }
            });
        });
        act
    }

    fn on_sale(&mut self, ui: &mut Ui, cx: &mut Cx, who: Who) -> Option<Act> {
        let Some(rows) = &self.mine else {
            if waiting(ui, self.mine_trouble.as_ref()) {
                cx.desk.refresh(MINE);
            }
            return None;
        };
        if rows.is_empty() {
            if nothing(ui, "Nothing on sale", sell_slab) {
                self.side = Side::Sell;
            }
            return None;
        }
        let mut act = None;
        scrolled(ui, "mine", |ui, scroll| {
            act = listings(ui, cx, scroll, (rows, &self.mine_laid), self.picked.as_deref(), who, true);
        });
        act
    }

    fn top_shelf(&mut self, ui: &mut Ui, cx: &mut Cx, who: Who) -> Option<Act> {
        if self.shelf.rows.is_none() {
            if waiting(ui, self.shelf.trouble.as_ref()) {
                cx.desk.refresh(SHELF);
            }
            return None;
        }
        let mut act = None;
        scrolled(ui, "shelf", |ui, scroll| {
            act = self.shelf.show(ui, scroll, who.name, who.coins, self.picked.as_deref(), who.busy);
        });
        act.map(Act::Shelf)
    }

    // --- what comes of it

    fn act(&mut self, act: Act, cx: &mut Cx, counter: &mut Counter) {
        let signed = cx.desk.me().signed_in();
        match act {
            Act::Pick(key) | Act::Shelf(shelf::Act::Pick(key)) => {
                self.picked = Some(key).filter(|key| self.picked.as_ref() != Some(key));
                self.picked_at = Picked::at(cx.now);
            }
            Act::Buy(l) => _ = counter.till.send(cx.desk, Order::Buy(l)),
            Act::TakeBack(l) => _ = counter.till.send(cx.desk, Order::Unlist(l)),
            Act::Sell(uid) => {
                self.sell = counter.inv.as_ref().and_then(|i| Some(Sell::new(i.item(&uid)?)));
            }
            Act::Shelf(shelf::Act::Buy(_)) if !signed => cx.open(Page::Account),
            Act::Shelf(shelf::Act::Buy(id)) => _ = counter.till.send(cx.desk, Order::Shelf(id)),
            Act::SignIn => cx.open(Page::Account),
            Act::Poor | Act::Shelf(shelf::Act::Poor) => refuse(cx, "Not enough coins"),
        }
    }

    fn dialog(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter, who: Who) {
        let Some(sell) = &mut self.sell else { return };
        match sell.view(ui, cx.desk, who.name, who.coins, who.busy) {
            Some(sell::Act::Close) => self.sell = None,
            Some(sell::Act::List(price)) => {
                let item = sell.item.clone();
                counter.till.send(cx.desk, Order::Sell { item, price });
            }
            None => {}
        }
    }

    /// An order came back.
    pub fn done(&mut self, done: &Done, cx: &mut Cx) {
        match (&done.order, &done.result) {
            (Order::Buy(l), Ok(_)) => {
                cx.desk.forget(&sales_path(&l.item.def));
                bought(cx, format!("{} is yours", l.item.base_name()));
                self.drop(l);
            }
            (Order::Unlist(l), Ok(_)) => self.drop(l),
            // Somebody was faster.
            (Order::Buy(l) | Order::Unlist(l), Err(t)) if t.error == "not_active" => self.drop(l),
            (Order::Sell { item, .. }, Ok(_)) => {
                bought(cx, format!("{} is on sale", item.base_name()));
                (self.sell, self.picked, self.side) = (None, None, Side::Mine);
                self.search.ask(cx.desk);
            }
            (Order::Shelf(id), Ok(_)) => {
                bought(cx, format!("{} is yours", ig_items::item(id).map_or(id.as_str(), |i| &i.name)));
            }
            _ => {}
        }
    }

    fn drop(&mut self, l: &Listing) {
        self.picked = None;
        self.search.drop(l.id);
        if let Some(mine) = &mut self.mine {
            mine.retain(|r| r.listing.id != l.id);
            self.mine_laid = laid(mine);
        }
    }
}

fn sell_slab(ui: &mut Ui) -> bool {
    slab("Sell").two(None).tone(Tone::Yellow).sym(symbols::PLUS).show(ui).clicked
}

/// Long rows of tiles that fade out at the foot of the window.
fn scrolled(ui: &mut Ui, key: &str, body: impl FnOnce(&mut Ui, Id)) {
    let id = Id::global(("market-wall", key));
    let el = col().expand(1.0).margin_x(-16.0).pads(16.0, 8.0, 24.0, 44.0);
    long(ui, id, el, 96.0, |ui| body(ui, id));
}

fn listings(
    ui: &mut Ui,
    cx: &mut Cx,
    scroll: Id,
    (rows, laid): (&[Row], &Laid),
    picked: Option<&str>,
    who: Who,
    ours: bool,
) -> Option<Act> {
    let id = |i: usize| Id::global(("market", &rows[i].listing.id));
    let open = rows.iter().position(|r| picked == Some(r.thing.key.as_str())).map(|i| (i, id(i)));
    let last = open.and_then(|(i, _)| {
        let item = &rows[i].listing.item;
        cx.desk.get::<Sales>(&sales_path(&item.def)).now?.last_like(item)
    });
    let mut act = None;
    let wall = Wall { scroll, top: 8.0, laid, open };
    wall.show(ui, |ui, i, at| {
        let chosen = open.is_some_and(|(o, _)| o == i);
        let own = ours || (who.known && rows[i].listing.seller == who.name);
        let pressed = listing(ui, (id(i), at), &rows[i], who, own, chosen.then_some(last));
        act = pressed.or(act.take());
    });
    act
}

/// One of them. `open`: it is the chosen one, and what the last like it went for.
fn listing(ui: &mut Ui, place: (Id, Vec2), r: &Row, who: Who, own: bool, open: Option<Option<u32>>) -> Option<Act> {
    let (l, t) = (&r.listing, &r.thing);
    let mut act = None;
    let looks = Looks::plain(t, Form::for_slot(t.slot()), open.is_some(), who.name);
    let tile = ware(ui, place, t, looks, |ui, plate| {
        let Some(last) = open else {
            return note(ui, |ui| Coins::on(l.price.into(), NOTE, plate.ink).show(ui));
        };
        note_words(ui, if own { "Yours" } else { &l.seller }, plate.ink);
        if let Some(last) = last {
            note(ui, |ui| {
                line("Last sold", NOTE).color(plate.ink.fade(0.85)).show(ui);
                Coins::on(last.into(), NOTE, plate.ink.fade(0.85)).show(ui);
            });
        }
        let id = place.0.child("do");
        let words = |words: &'static str| {
            move |ui: &mut Ui, cloth: kit::Cloth| _ = line(words, kit::LABEL).color(cloth.ink).show(ui)
        };
        let pressed = if own {
            let back = sure(ui, id, Sure::on_tile(("back", 0), false, "", Tone::Plum, who.busy), words("Take back"));
            back.then(|| Act::TakeBack(l.clone()))
        } else if !who.known {
            sure(ui, id, Sure::on_tile(("sign", 0), false, "", Tone::Plum, false), words("Sign in"))
                .then_some(Act::SignIn)
        } else {
            let poor = who.coins < l.price.into();
            let ask = !poor && (l.price >= SURE_FROM || precious(t.tier));
            let sure_words = format!("Buy for {}?", count(l.price.into()));
            let tone = if poor { Tone::Plum } else { Tone::Yellow };
            let what = (if poor { "poor" } else { "buy" }, l.price);
            let yes = sure(ui, id, Sure::on_tile(what, ask, &sure_words, tone, who.busy), |ui, cloth| {
                buy_face(ui, cloth, l.price, true);
            });
            yes.then(|| if poor { Act::Poor } else { Act::Buy(l.clone()) })
        };
        act = pressed;
    });
    act.or_else(|| tile.clicked.then(|| Act::Pick(t.key.clone())))
}
