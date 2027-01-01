//! The window at a car: at the bottom, like the trade window, with the open trunk above it. At
//! somebody's it has what they sell, and us at the right with it on; at our own what we sell, what we
//! could, and which car it is. Everything on sale is on sale in the Market, and stays there when we
//! drive off. `screens/plaza/Booth.tsx`, `booth.css`.

mod price;
mod theirs;
mod yours;

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::{Desk, Method, Ticket};
use ig_items::{Loadout, Slot};
use ig_shell::kit::{self, slab};
use ig_shell::{Ask, Cx, Doll, Shown};
use serde::Deserialize;
use serde_json::{Value, json};

use super::bits::{Hands, coins, eased, light, since};
use super::data::{self, Inventory, Shelf};
use super::dialog::reason;
use super::goods::{Good, Pile};
use super::known::{INK, PAPER_LIP, lip, tier_word};
use super::stand::art;
use super::trade::Who;
use crate::cars::Cars;
use crate::talk::Talk;
use crate::wire::{ForSale, Gate};

/// Seconds a slab waits for the second press, and somebody's thing may be away before it is gone.
const SURE: f64 = 3.0;
const GONE: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Sale,
    Bag,
    Car,
}

/// Any answer that says only that it worked.
#[derive(Debug, Deserialize)]
struct Done {}

/// What was sent and is not answered yet. One at a time: nothing is sent twice.
#[derive(Debug)]
enum Sent {
    Buy {
        ticket: Ticket,
        thing: Box<Good>,
    },
    /// Taken off, to be put up again for this much.
    Off {
        ticket: Ticket,
        uid: String,
        name: String,
        price: u32,
    },
    Put {
        ticket: Ticket,
        name: String,
    },
    Back {
        ticket: Ticket,
    },
    Drive {
        ticket: Ticket,
    },
}

#[derive(Debug)]
pub struct Window {
    pub place: usize,
    hands: Hands,
    /// The chosen one, by its uid.
    pick: Option<String>,
    tab: Option<Tab>,
    sent: Option<Sent>,
    /// A slab was pressed once: for which listing, and when.
    sure: Option<(i64, f64)>,
    /// What we looked at, for when it goes; and since when it is gone.
    seen: Option<(Good, Option<f64>)>,
    /// What we have bought ourselves is not "gone".
    bought: Option<String>,
    shelf: Shelf,
    price: price::Typed,
}

/// Everything a page of it needs to know.
#[derive(Clone, Copy)]
struct Here<'a> {
    us: Who<'a>,
    inv: Option<&'a Inventory>,
    things: Option<&'a [ForSale]>,
}

impl Window {
    pub fn new(place: usize, now: f64) -> Window {
        Window {
            place,
            hands: Hands::fresh(now),
            pick: None,
            tab: None,
            sent: None,
            sure: None,
            seen: None,
            bought: None,
            shelf: Shelf::default(),
            price: price::Typed::default(),
        }
    }

    pub fn view(
        &mut self,
        ui: &mut Ui,
        cx: &mut Cx,
        (cars, talk): (&mut Cars, &mut Talk),
        (us, gate): (Who, &Gate),
        them: Who,
    ) {
        self.answers(cx);
        let Some(look) = cars.look.as_ref().filter(|l| l.place == self.place) else { return };
        let (things, mine) = (look.things.clone(), cars.mine == Some(self.place));
        let inv = data::ours(cx.desk);
        self.shelf.ours(cx.desk);
        self.hands.keys(ui);
        // A field has its own Escape.
        if !ui.typing() && ui.take_key(|k| k.is(NamedKey::Escape) && !k.repeat) {
            cx.sound("uiBack");
            return cars.open(None);
        }
        let room = kit::room(ui);
        let box_ = block().inset(0.0, Len::Auto, 0.0, 0.0).height(super::trade::HIGH).id(Id::global("booth"));
        let here = Here { us, inv: inv.as_deref(), things: things.as_deref() };
        box_.show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let shade = |at: f32, a: f32| (at, kit::SHADE.alpha(a));
                let dark = [shade(0.0, 0.0), shade(0.3, 0.62), shade(1.0, 0.9)];
                p.gradient(size.to_rect(), Corners::SQUARE, 180.0, &dark);
            });
            let inner = row().inset(room.edge, Len::Auto, room.edge, 24.0).gap(26.0).align(Align::End);
            inner.show(ui, |ui| {
                if !mine {
                    self.theirs(ui, cx, (cars, talk), here, (them, gate));
                } else if things.is_some() && inv.is_some() {
                    self.yours(ui, cx, cars, here);
                }
            });
        });
        self.hands.cover(ui);
    }

    /// Coins on the right of the header, if they are known.
    fn purse(ui: &mut Ui, inv: Option<&Inventory>) {
        if let Some(inv) = inv {
            coins(ui, inv.credits, kit::MID, kit::CREAM, false);
        }
    }

    fn leave(ui: &mut Ui, cx: &mut Cx, cars: &mut Cars) {
        let leave = slab("Leave").sym(kit::symbols::LEAVE).center().min_width(150.0);
        let r = leave.show(ui);
        kit::place::back(r.id);
        if r.clicked {
            cx.sound("uiBack");
            cars.open(None);
        }
    }

    // --- over the Market

    fn post<T: serde::de::DeserializeOwned + Send + Sync + 'static>(
        desk: &mut Desk,
        path: &str,
        body: &Value,
    ) -> Ticket {
        desk.send::<T>(Method::Post, path, body)
    }

    fn buy(&mut self, desk: &mut Desk, x: &ForSale) {
        if self.sent.is_none() {
            let thing = Box::new(Good::of(&x.item));
            self.bought = Some(thing.uid.clone());
            self.sent =
                Some(Sent::Buy { ticket: Self::post::<Done>(desk, "/market/buy", &json!({ "id": x.id })), thing });
        }
    }

    /// For so much, or for another price: then it is taken off and put up again.
    fn put(&mut self, desk: &mut Desk, good: &Good, sale: Option<&ForSale>, price: u32) {
        if self.sent.is_some() {
            return;
        }
        let (uid, name) = (good.uid.clone(), good.name.clone());
        self.sent = Some(match sale {
            Some(x) => {
                let ticket = Self::post::<Done>(desk, "/market/unlist", &json!({ "id": x.id }));
                Sent::Off { ticket, uid, name, price }
            }
            None => Sent::Put { ticket: Self::list(desk, &uid, price), name },
        });
    }

    fn list(desk: &mut Desk, uid: &str, price: u32) -> Ticket {
        Self::post::<Done>(desk, "/market/list", &json!({ "uid": uid, "price": price }))
    }

    fn take_back(&mut self, desk: &mut Desk, x: &ForSale) {
        if self.sent.is_none() {
            let ticket = Self::post::<Done>(desk, "/market/unlist", &json!({ "id": x.id }));
            self.sent = Some(Sent::Back { ticket });
        }
    }

    fn drive(&mut self, desk: &mut Desk, token: &str) {
        if self.sent.is_none() {
            let body = json!({ "slot": Slot::Car.name(), "uid": token });
            self.sent = Some(Sent::Drive { ticket: Self::post::<Done>(desk, "/inventory/equip", &body) });
        }
    }

    fn answers(&mut self, cx: &mut Cx) {
        let Some(sent) = self.sent.take() else { return };
        let (Sent::Buy { ticket, .. }
        | Sent::Off { ticket, .. }
        | Sent::Put { ticket, .. }
        | Sent::Back { ticket }
        | Sent::Drive { ticket }) = sent;
        let Some(answer) = cx.desk.answer::<Done>(ticket) else {
            self.sent = Some(sent);
            return;
        };
        let worked: Result<Arc<Done>, String> = answer.map_err(|t| reason(&t));
        let uids: Vec<String> = match &sent {
            Sent::Buy { thing, .. } => vec![thing.uid.clone()],
            _ => Vec::new(),
        };
        data::moved(cx.desk, uids.iter().map(String::as_str));
        if let Err(words) = worked {
            cx.ask(Ask::Tell(words));
            cx.sound("uiError");
            if let Sent::Buy { .. } = sent {
                // If it was gone, that has been said.
                self.seen = None;
            }
            return;
        }
        match sent {
            Sent::Buy { thing, .. } => {
                cx.ask(Ask::Tell(format!("{} is yours", thing.name)));
                cx.sound("purchase");
            }
            Sent::Off { uid, name, price, .. } => {
                self.sent = Some(Sent::Put { ticket: Self::list(cx.desk, &uid, price), name });
            }
            Sent::Put { name, .. } => {
                cx.ask(Ask::Tell(format!("{name} is on sale")));
                cx.sound("purchase");
                (self.pick, self.price) = (None, price::Typed::default());
            }
            Sent::Back { .. } => (self.pick, self.price) = (None, price::Typed::default()),
            Sent::Drive { .. } => cx.ask(Ask::Loadout),
        }
    }

    fn busy(&self) -> bool {
        self.sent.as_ref().is_some_and(|s| !matches!(s, Sent::Drive { .. }))
    }
}

/// What somebody would look like with it on. None: it is nothing one wears.
fn tried(worn: &Loadout, good: &Good) -> Option<Loadout> {
    use Slot::*;
    let slot = good.slot.filter(|s| matches!(s, Hat | Face | Back | Dye | Finish | Mark | Body))?;
    let mut looks = worn.clone();
    looks.set(slot, Some(good.look.clone()));
    Some(looks)
}

/// The thing that is chosen: its name, what one can do with it, and how it looks on us.
fn one(ui: &mut Ui, cx: &mut Cx, good: &Good, us: Who, worn: bool, body: impl FnOnce(&mut Ui, &mut Cx)) {
    let under = lip(good.tier).unwrap_or(PAPER_LIP);
    let glow = good.glow.unwrap_or(under);
    block().width(330.0).rigid().show(ui, |ui| {
        if worn {
            let id = Id::global(("on", &good.uid));
            let t = since(ui, id, true).unwrap_or(0.0);
            let k = eased(ui, t, 220.0, Curve::Bezier(0.2, 0.9, 0.3, 1.25));
            let looks = tried(us.looks, good);
            let (high, low) = if looks.is_some() { (300.0, -26.0) } else { (180.0, 6.0) };
            let at = id.child("box");
            let el = block().id(at).inset(0.0, -high - low, 0.0, Len::Auto).height(high);
            el.offset(0.0, 16.0 * (1.0 - k)).opacity(k.clamp(0.0, 1.0)).show(ui, |ui| {
                ui.canvas(block().cover(), |p, size| {
                    let lit = glow.alpha(0.55);
                    let r = rect(size.x / 2.0 - 165.0, size.y - 300.0, 330.0, 300.0);
                    light(p, r, &[(0.0, lit), (1.0, lit.alpha(0.0))]);
                    if looks.is_some() {
                        // Before the window, behind its panel.
                        p.split();
                    }
                });
                match looks {
                    Some(looks) => {
                        let (at, skin) = (ui.rect_of(at), super::known::skin(us.name));
                        if let Some(at) = at {
                            let what = Shown::Robot { looks, skin, doing: None };
                            cx.dolls.push(Doll { at, what, turn: 0.0, near: 1.0 });
                        }
                    }
                    None => art(ui, block().cover(), good, us.name),
                }
            });
        }
        col().width(pct(100.0)).pads(18.0, 15.0, 18.0, 22.0).gap(9.0).show(ui, |ui| {
            ui.canvas(block().cover(), |p, size| {
                let r = size.to_rect();
                p.shape(r, kit::ROUND, INK.alpha(0.86), None);
                let foot = rect(0.0, r.h - 6.0, r.w, 6.0);
                p.clipped(foot, Corners::SQUARE, |p| p.shape(r, kit::ROUND, under, None));
            });
            line(&good.name, kit::GROUP.line_height(1.1)).color(kit::CREAM).min_width(0.0).show(ui);
            let style = kit::CONTROL.line_height(1.1);
            row().gap(0.7 * style.size).show(ui, |ui| {
                line(tier_word(good.tier), style).color(under.mix(Color::WHITE, 0.34)).show(ui);
                if let Some(note) = &good.note {
                    line(note, style).color(glow.mix(Color::WHITE, 0.5)).min_width(0.0).show(ui);
                }
            });
            body(ui, cx);
        });
    });
}

/// Words on the left, coins on the right.
fn sum(ui: &mut Ui, words: &str, value: i64, gain: bool) {
    row().key(words).justify(Justify::Between).align(Align::Center).min_height(23.0).show(ui, |ui| {
        line(words, kit::CONTROL).color(kit::CREAM).show(ui);
        coins(ui, value, kit::CONTROL, kit::CREAM, gain);
    });
}

/// The strip things lie on. It goes along with the wheel.
fn shelf(ui: &mut Ui, key: &'static str, empty: Option<&str>, body: impl FnOnce(&mut Ui)) {
    let under = block().round(8.0).fill(INK.alpha(0.55)).pad_x(8.0);
    under.show(ui, |ui| {
        let id = Id::global(("booth shelf", key));
        let s = ui.scroll_state(id);
        let (before, after) = (s.offset.x.min(6.0), (s.max.x - s.offset.x).clamp(0.0, 34.0));
        let el = row().id(id).height(165.0).margin_x(-4.0).scroll_x().fade_edges(before, 0.0, after, 0.0);
        el.pads(6.0, 13.0, 26.0, 14.0).gap(6.0).align(Align::End).show(ui, |ui| {
            kit::place::content();
            body(ui);
            if let Some(words) = empty {
                row().width(pct(100.0)).height(120.0).center().show(ui, |ui| {
                    line(words, kit::LABEL).color(super::known::OFF_INK).show(ui);
                });
            }
        });
    });
}

/// How a pile is known here: by its first copy.
fn first(p: &Pile) -> &str {
    p.copies.first().map_or("", |c| &c.uid)
}
