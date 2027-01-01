//! The locker: our robot at the left with what was picked on it, one tab for each kind of thing, and
//! the things on their slabs. A slab says what it is by its colour: ours plum, the chosen one paper,
//! what we wear our own colour. Its lip is the rarity. `src/screens/Locker.tsx`, `LockerPage.tsx`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::Trouble;
use ig_items::{Slot, all};
use ig_shell::kit::{self, Room, slab, symbols};
use ig_shell::portrait::Person;
use ig_shell::{Ask, Cx, Page};

use crate::bits::{self, Coins, LOCKER, Tabs, dot as news, long, waiting};
use crate::counter::{Counter, refuse, same};
use crate::known::known;
use crate::locker::card::{Book, CARD};
use crate::locker::shelves::{Have, Shape, Shelf, Spares, Tab, shelves};
use crate::locker::tile::{Press, Who, case, dot, item};
use crate::locker::wear::Wear;
use crate::market::Side;
use crate::reason::reason;
use crate::stand::{Picked, stand};
use crate::thing::{Kind, Thing, in_order};
use crate::tile::{flat, slab_color};
use crate::till::Order;
use crate::wall::{Laid, Wall};
use crate::wire::{Inventory, TRADES, Trades};

pub mod card;
mod dialog;
mod name;
pub mod shelves;
mod tile;
pub mod wear;

/// How wide four tiles are, and where they begin.
const WIDE: f32 = 772.0;
/// The copies already seen, by account.
const SEEN: &str = "locker-seen";

/// Where a press leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Door {
    Cases(Option<String>),
    /// A side of the market, and the copy that is to be put up.
    Market(Side, Option<String>),
    Trades(Option<String>),
}

/// Which thing stands at a place of the wall: its shelf and its number there. None: the case.
type Spot = (usize, Option<usize>);

#[derive(Default)]
pub struct Locker {
    tab: Tab,
    /// The open shelf, where they are shown one at a time.
    part: usize,
    chosen: Option<String>,
    shelves: HashMap<Tab, Vec<Shelf>>,
    spares: Option<Spares>,
    from: Option<Arc<Inventory>>,
    book: Book,
    wear: Wear,
    /// Copies that came since the last visit, and whose locker that was read for.
    fresh: HashSet<String>,
    seen_for: Option<String>,
    /// Where each thing stood when the tab was opened: nothing moves about while one is here.
    places: HashMap<String, usize>,
    spots: Vec<Spot>,
    laid: Laid,
    asking: bool,
    /// Since when the coins shake, because there are too few.
    shake: Option<f64>,
    /// The chosen one is to be brought into view, in so many frames.
    reveal: u8,
    turn: f32,
    /// When the chosen one was picked: what can be played is played then, and once more when it is picked
    /// again.
    picked: Picked,
    /// It is the page that is shown.
    here: bool,
}

/// What a press on the page asks for.
enum Act {
    Tile(Press, String),
    Dot(String),
    Door(Door),
}

impl Locker {
    pub fn opened(&mut self, cx: &mut Cx) {
        let turn = self.turn;
        *self = Locker { turn, here: true, ..Locker::default() };
        cx.desk.refresh(CARD);
    }

    /// Another page is shown: everything here has been seen.
    pub fn left(&mut self, cx: &mut Cx) {
        if std::mem::take(&mut self.here) {
            self.saw(cx);
        }
    }

    fn saw(&mut self, cx: &mut Cx) {
        let (Some(who), Some(inv)) = (&self.seen_for, &self.from) else { return };
        if inv.items.is_empty() {
            return;
        }
        let mut all: HashMap<String, Vec<String>> = cx.keep.read(SEEN);
        all.insert(who.clone(), inv.items.iter().map(|i| i.uid.clone()).collect());
        cx.keep.write(SEEN, &all);
    }

    fn look(&mut self, cx: &mut Cx, counter: &Counter) {
        let changed = self.book.step(cx.desk);
        let new = !same(&counter.inv, &self.from);
        if !(changed || new) {
            return;
        }
        self.from = counter.inv.clone();
        if let Some(inv) = &self.from
            && self.seen_for.is_none()
            && cx.desk.me().signed_in()
        {
            let all: HashMap<String, Vec<String>> = cx.keep.read(SEEN);
            // The first visit ever: nothing is called new.
            if let Some(seen) = all.get(&counter.name) {
                let new = inv.items.iter().map(|i| &i.uid).filter(|uid| !seen.contains(uid));
                self.fresh = new.cloned().collect();
            }
            self.seen_for = Some(counter.name.clone());
        }
        self.fill(&counter.name);
    }

    /// The shelves anew.
    fn fill(&mut self, name: &str) {
        let Some(inv) = &self.from else { return };
        let you = Person::of(name, &inv.looks);
        let have = Have { inv, fresh: &self.fresh, sheet: self.book.sheet.as_deref(), you: &you };
        let first = self.shelves.is_empty();
        (self.shelves, self.spares) = shelves(&have);
        if first {
            self.place();
        }
        self.arrange();
    }

    /// Another tab: everything stands in its order again.
    fn place(&mut self) {
        self.places.clear();
        for shelf in self.shelves.get_mut(&self.tab).into_iter().flatten() {
            if !shelf.as_is {
                in_order(&mut shelf.things);
            }
            self.places.extend(shelf.things.iter().enumerate().map(|(i, t)| (t.key.clone(), i)));
        }
    }

    fn open(&mut self, ui: &mut Ui, tab: Tab) {
        (self.tab, self.part, self.chosen) = (tab, 0, None);
        ui.scroll_to(scroll(), Vec2::ZERO, false);
        self.place();
        self.arrange();
    }

    /// The labels of the shelves that are shown one at a time.
    fn parts(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.shelves.get(&self.tab).into_iter().flatten().filter_map(|s| s.label)
    }

    fn arrange(&mut self) {
        let one = (self.parts().count() > 1).then_some(self.part);
        let Some(all) = self.shelves.get_mut(&self.tab) else { return };
        for shelf in all.iter_mut() {
            shelf.things.sort_by_key(|t| self.places.get(&t.key).copied().unwrap_or(usize::MAX));
        }
        (self.spots, self.laid) = (Vec::new(), Laid::default());
        let mut before = None;
        for (i, shelf) in all.iter().enumerate().filter(|(i, _)| one.is_none_or(|one| one == *i)) {
            let things = (0..shelf.things.len()).map(Some).chain(shelf.case.map(|_| None));
            self.spots.extend(things.map(|t| (i, t)));
            let high = shelf.things.iter().map(|t| shelf.shape.high(t)).chain(shelf.case.map(|_| 214.0));
            let (columns, gap) = match shelf.shape {
                Shape::Wide => (1, 0.0),
                Shape::Dot => (10, 12.0),
                Shape::Paint => (6, 11.5),
                _ => (4, 11.9),
            };
            let under = Laid::rows(columns, shelf.shape.form().wide, gap, high);
            let gap = match (before, shelf.shape) {
                (Some(Shape::Tall), Shape::Dot) => -12.0,
                (Some(Shape::Dot), _) => 30.0,
                (Some(Shape::Wide), _) => 10.0,
                (_, Shape::Paint) => 16.0,
                _ => 18.0,
            };
            self.laid.add(under, gap);
            before = Some(shelf.shape);
        }
    }

    fn thing(&self, key: &str) -> Option<&Thing> {
        self.shelves.get(&self.tab)?.iter().flat_map(|s| &s.things).find(|t| t.key == key)
    }

    // --- the page

    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter) -> Option<Door> {
        self.look(cx, counter);
        let Room { w, h, edge } = kit::room(ui);
        bits::backdrop(ui, &LOCKER);
        let now = self.chosen.as_deref().and_then(|key| self.thing(key)).cloned();
        let worn = counter.inv.as_ref().map(|i| i.looks.clone()).unwrap_or_default();
        let on = now.as_ref().filter(|t| !flat(t.slot()));
        let (turn, foot) = ((&mut self.turn, &mut self.picked), vec2(edge + 203.0, 740.0));
        if stand(ui, cx, (foot, 458.0), &counter.name, &worn, on, turn) {
            return None;
        }
        if kit::top_bar(ui, "Locker") {
            cx.ask(Ask::Back);
        }
        if self.shelves.is_empty() {
            bits::purse(ui, counter.credits(), 26.0, 0.0);
            col().at(w - edge - WIDE, 112.0).show(ui, |ui| {
                if counter.trouble.is_some() && waiting(ui, counter.trouble.as_ref()) {
                    cx.desk.refresh(crate::wire::INVENTORY);
                }
            });
            return None;
        }

        let seen = cx.desk.get::<Trades>(TRADES);
        let trades = self.may_trade(seen.now.as_deref(), seen.trouble.as_ref());
        let mut act = self.doors(ui, w - edge - WIDE, trades);
        self.purse(ui, cx, counter.credits(), edge);
        let dyed = worn.get(Slot::Dye).and_then(|d| all().item(&d.id)?.look.get("hex")?.as_str());
        let skin = dyed.unwrap_or_else(|| known().skin_hex(known().skin(&counter.name)));
        let name = counter.name.clone();
        let who =
            Who { name: &name, color: slab_color(skin), coins: counter.coins(), trades, busy: counter.till.busy() };
        if name::tag(ui, edge, &name, name::written(&worn, now.as_ref())) {
            self.open(ui, Tab::Name);
        }
        self.tabs(ui, cx, w - edge - WIDE - 162.0, &name);

        let el = col().at(w - edge - WIDE - 16.0, 100.0).size(WIDE + 40.0, h - 100.0).pads(16.0, 12.0, 24.0, 40.0);
        long(ui, scroll(), el, 96.0, |ui| {
            let mut top = 12.0;
            if self.tab == Tab::Card {
                top += self.card(ui, &name, &worn, now.as_ref());
            }
            act = self.things(ui, top, who).or(act.take());
            if self.tab == Tab::Name {
                name::in_match(ui, &name, &worn, name::written(&worn, now.as_ref()));
            }
        });
        bar(ui, w - edge + 16.0, h);
        let door = act.and_then(|act| self.act(act, ui, cx, counter));
        if self.asking {
            self.ask(ui, cx, counter);
        }
        door
    }

    /// The market and trades are worth showing to somebody who may trade and has something for it, or
    /// has offers or things on sale. Hidden while nobody knows: a new player shall not see them flash by.
    fn may_trade(&self, trades: Option<&Trades>, trouble: Option<&Trouble>) -> bool {
        let Some(inv) = &self.from else { return false };
        let (gate, offers) = match (trades, trouble) {
            (Some(t), _) => (t.gate.ok, t.incoming.len() + t.outgoing.len() > 0),
            (None, Some(_)) => (true, false),
            (None, None) => return false,
        };
        let any = |state: &str, trade: bool| inv.items.iter().any(|i| i.state == state && (i.tradable || !trade));
        offers || any("listed", false) || (gate && any("owned", true))
    }

    fn doors(&self, ui: &mut Ui, x: f32, trades: bool) -> Option<Act> {
        let shelf = self.from.as_ref().and_then(|i| i.shelf);
        let mut door = None;
        row().at(x, 32.0).gap(12.0).show(ui, |ui| {
            if slab("Cases").sym(symbols::CRATE).show(ui).clicked {
                door = Some(Door::Cases(None));
            }
            // What they have earned stands there, whether they may trade yet or not.
            if trades || shelf.is_some() {
                let new = shelf.is_some_and(|n| n > 0);
                let one = slab("Market").sym(symbols::TAG).holding(ui, |ui, _| {
                    if new {
                        news(ui);
                    }
                });
                if one.clicked {
                    door = Some(Door::Market(if new || !trades { Side::Shelf } else { Side::Buy }, None));
                }
            }
            if trades && slab("Trades").sym(symbols::TRADES).show(ui).clicked {
                door = Some(Door::Trades(None));
            }
        });
        door.map(Act::Door)
    }

    fn purse(&mut self, ui: &mut Ui, cx: &Cx, credits: Option<u64>, edge: f32) {
        // Three pixels to and fro, five times in a fifth of a second.
        const WAY: [f32; 6] = [0.0, -3.0, 3.0, -3.0, 3.0, 0.0];
        let at = self.shake.map_or(1.0, |since| (ui.now() - since) as f32 / 0.2);
        let mut shake = 0.0;
        if at < 1.0 && !cx.calm {
            let (i, part) = ((at * 5.0) as usize, (at * 5.0).fract());
            shake = WAY[i] + (WAY[i + 1] - WAY[i]) * part;
            ui.keep_animating();
        } else {
            self.shake = None;
        }
        row().inset(Len::Auto, 32.0, edge, Len::Auto).height(46.0).gap(28.0).show(ui, |ui| {
            if let Some(spares) = &self.spares {
                let one = slab("Spares").small().min_height(40.0);
                let one = one.holding(ui, |ui, cloth| Coins::on(spares.coins, kit::LABEL, cloth.ink).gain().show(ui));
                self.asking |= one.clicked;
            }
            if let Some(credits) = credits {
                block().offset(shake, -3.0).show(ui, |ui| Coins::bare(credits, kit::MID).show(ui));
            }
        });
    }

    fn tabs(&mut self, ui: &mut Ui, cx: &mut Cx, x: f32, name: &str) {
        let new = |tab: Tab| self.shelves[&tab].iter().flat_map(|s| &s.things).any(|t| t.fresh && !t.on);
        let (mut tab, mut any) = (self.tab, false);
        let tabs = Tab::ALL.map(|id| {
            let (sym, label) = id.face();
            let new = new(id);
            any |= new;
            bits::Tab { id, sym, label, count: 0, gap: matches!(id, Tab::Hat | Tab::Gun | Tab::Spawn), new }
        });
        block().at(x, 112.0).show(ui, |ui| {
            if Tabs::LOCKER.show(ui, &mut tab, &tabs) {
                self.open(ui, tab);
            }
        });
        let all = slab("Mark all seen").small().center().pad(6.0).size(138.0, 48.0).at(x, 32.0);
        if any && all.show(ui).clicked {
            self.saw(cx);
            self.fresh.clear();
            self.fill(name);
        }
    }

    /// Our card with the chosen thing on it, and which part of it is shown. How high it is.
    fn card(&mut self, ui: &mut Ui, name: &str, looks: &ig_items::Loadout, now: Option<&Thing>) -> f32 {
        let face = self.book.face(name, looks, now);
        let parts: Vec<&str> = self.parts().collect();
        row().height(150.0).margin_bottom(26.0).gap(24.0).align(Align::Start).rigid().show(ui, |ui| {
            crate::face::show(ui, block().size(340.0, 148.0), &face);
            let mut part = self.part;
            row().width(WIDE - 364.0).wrap().gaps(10.0, 16.0).show(ui, |ui| {
                let (before, mut triggers) = (part, kit::Shoulders::default());
                for (i, label) in parts.iter().enumerate() {
                    let r = slab(label).key(i).small().pad(13.0).min_height(42.0).chosen(i == before).show(ui);
                    if r.clicked {
                        part = i;
                    }
                    triggers.one(r.id, i == before);
                }
                if let Some(to) = triggers.lead(ui, false) {
                    part = to;
                }
            });
            if part != self.part {
                (self.part, self.chosen) = (part, None);
                self.arrange();
            }
        });
        176.0
    }

    fn things(&mut self, ui: &mut Ui, top: f32, who: Who) -> Option<Act> {
        let all = self.shelves.get(&self.tab)?;
        let id = |key: &str| Id::global(("locker", key));
        let of = |spot: Spot| Some(&all[spot.0].things[spot.1?]);
        let chosen = self.chosen.as_deref();
        let open = self.spots.iter().position(|s| {
            // What cannot be taken off has nothing to open.
            of(*s).is_some_and(|t| Some(t.key.as_str()) == chosen && !(t.on && t.keep))
        });
        let open = open.and_then(|i| Some((i, id(&of(self.spots[i])?.key))));
        let mut act = None;
        let wall = Wall { scroll: scroll(), top, laid: &self.laid, open };
        wall.show(ui, |ui, i, at| {
            let (shelf, n) = (&all[self.spots[i].0], self.spots[i].1);
            let Some(t) = n.map(|n| &shelf.things[n]) else {
                let Some(c) = shelf.case else { return };
                if case(ui, (Id::global(("locker-case", &c.id)), at), c) {
                    act = Some(Act::Door(Door::Cases(Some(c.id.clone()))));
                }
                return;
            };
            if shelf.shape == Shape::Dot {
                if dot(ui, (id(&t.key), at), t) {
                    act = Some(Act::Dot(t.key.clone()));
                }
                return;
            }
            let press = item(ui, (id(&t.key), at), t, shelf.shape, open.is_some_and(|(o, _)| o == i), who);
            if let Some(press) = press {
                act = Some(Act::Tile(press, t.key.clone()));
            }
        });
        // Its buttons stand clear of the foot of the list, once they have been laid out.
        if let (Some((i, id)), true) = (open, self.reveal > 0) {
            self.reveal -= 1;
            ui.again();
            if self.reveal == 0 {
                let (at, tall) = (self.laid.spots[i], ui.rect_of(id).map_or(0.0, |r| r.h));
                ui.scroll_to_show(scroll(), rect(0.0, top + at.y, 1.0, tall), 40.0);
            }
        }
        act
    }

    // --- what comes of it

    fn act(&mut self, act: Act, ui: &mut Ui, cx: &mut Cx, counter: &mut Counter) -> Option<Door> {
        ui.again();
        let (press, key) = match act {
            Act::Door(door) => return Some(door),
            Act::Dot(key) => {
                self.chosen = None;
                (Press::Equip, key)
            }
            Act::Tile(press, key) => (press, key),
        };
        let t = self.thing(&key)?.clone();
        match press {
            Press::Pick => (self.chosen, self.reveal, self.picked) = (Some(key), 3, Picked::at(cx.now)),
            Press::Equip | Press::TakeOff => {
                if press == Press::Equip {
                    cx.sound("equip");
                }
                if matches!(t.kind, Kind::Pin | Kind::Stat) {
                    self.book.toggle(cx.desk, &t);
                    self.fill(&counter.name);
                } else {
                    self.wear.put(cx.desk, &t, t.token.as_deref().filter(|_| press == Press::Equip));
                }
            }
            Press::Poor => {
                self.shake = Some(ui.now());
                cx.sound("uiError");
            }
            Press::Buy => _ = counter.till.send(cx.desk, Order::Item(t.id)),
            Press::Salvage => _ = counter.till.send(cx.desk, Order::Salvage(t.spare.into_iter().collect())),
            Press::Sell => return Some(Door::Market(Side::Sell, t.sells)),
            Press::Trade => return Some(Door::Trades(t.sells)),
        }
        None
    }

    /// Once a frame, whatever page is shown.
    pub fn step(&mut self, cx: &mut Cx) {
        if self.book.saved(cx.desk) {
            cx.ask(Ask::Loadout);
        }
        let Some(answer) = self.wear.step(cx.desk) else { return };
        match answer {
            Ok(()) => cx.ask(Ask::Loadout),
            Err(t) if t.error == "guest" || t.status == 401 => cx.open(Page::Account),
            Err(t) => refuse(cx, &reason(&t)),
        }
    }
}

fn scroll() -> Id {
    Id::global("locker-wall")
}

/// How far down the list one is, beside it.
fn bar(ui: &mut Ui, x: f32, h: f32) {
    let s = ui.scroll_state(scroll());
    let (top, high) = (112.0, h - 112.0 - 64.0);
    let all = s.view.y + s.max.y;
    if s.max.y <= 0.5 || all <= 0.0 {
        return;
    }
    let round = Corners::round(4.0);
    ui.canvas(block().at(x, top).size(8.0, high), |p, size| {
        p.shape(size.to_rect(), round, kit::palette().slot, None);
        let (from, part) = (s.offset.y / all * high, s.view.y / all * high);
        p.shape(rect(0.0, from, 8.0, part), round, kit::CREAM, None);
    });
}

impl Tab {
    fn face(self) -> (kit::Symbol, &'static str) {
        match self {
            Tab::Robot => (symbols::ROBOT, "Robot"),
            Tab::Name => (symbols::NAME, "Name"),
            Tab::Card => (symbols::CARD, "Card"),
            Tab::Hat => (symbols::HAT, "Hat"),
            Tab::Face => (symbols::FACE, "Face"),
            Tab::Back => (symbols::WINGS, "Back"),
            Tab::Gun => (symbols::GUN, "Gun"),
            Tab::Beam => (symbols::BEAM, "Beam"),
            Tab::Finisher => (symbols::FINISHER, "Finisher"),
            Tab::Spawn => (symbols::SPAWN, "Spawn"),
            Tab::Taunt => (symbols::TAUNT, "Taunt"),
            Tab::Intro => (symbols::INTRO, "Intro"),
            Tab::Parting => (symbols::PARTING, "Parting"),
            Tab::Car => (symbols::CAR, "Car"),
        }
    }
}
