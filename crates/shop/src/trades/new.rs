//! An offer of our own: to whom, a message, and what each of the two puts in.

use std::sync::Arc;

use aim_ui::prelude::*;
use ig_desk::{Desk, Method, Ticket, Trouble};
use ig_items::{Instance, count};
use ig_shell::kit::{self, Tone, slab, symbols};
use serde_json::{Value, json};

use super::WIDE;
use crate::bits::{Typed, WRONG, coin, long, meant, nothing};
use crate::counter::{Counter, same};
use crate::known::known;
use crate::reason::reason;
use crate::search::escaped;
use crate::thing::Thing;
use crate::tile::{Form, Looks, ware};
use crate::till::Order;
use crate::wall::{Laid, Wall};
use crate::wire::{Gate, Inventory, Offer, Theirs};

/// A tile here: its picture is smaller than elsewhere, and two of them stand in a row.
const TILE: f32 = 180.0;
const SMALL: f32 = 0.78;

/// What one of the two puts in.
#[derive(Default)]
struct Half {
    /// What there is to choose from. None: nobody knows yet.
    things: Option<Vec<Thing>>,
    laid: Laid,
    picked: Vec<String>,
    coins: String,
}

impl Half {
    fn hold<'a>(&mut self, all: impl Iterator<Item = &'a Instance>) {
        let things: Vec<Thing> = all.map(Thing::copy).collect();
        let heights = things.iter().map(|t| Form::for_slot(t.slot()).small(SMALL, TILE).high);
        self.laid = Laid::rows(2, TILE, 12.0, heights);
        // What is gone is in no offer.
        self.picked.retain(|uid| things.iter().any(|t| t.key == *uid));
        self.things = Some(things);
    }

    fn credits(&self) -> u64 {
        self.coins.parse().unwrap_or(0)
    }

    fn pick(&mut self, uid: &str) {
        if let Some(i) = self.picked.iter().position(|p| p == uid) {
            self.picked.remove(i);
        } else if self.picked.len() < known().trade.max_items_per_side {
            self.picked.push(uid.into());
        }
    }

    fn view(&mut self, ui: &mut Ui, key: &'static str, title: &str, you: &str, at: Rect) {
        col().key(key).at(at.x, at.y).size(at.w, at.h).gap(12.0).show(ui, |ui| {
            row().height(38.0).gap(12.0).align(Align::Center).rigid().show(ui, |ui| {
                col().expand(1.0).show(ui, |ui| {
                    kit::on_picture(title, TextStyle { line_height: 1.15, ..kit::GROUP }).max_lines(1).show(ui);
                });
                let typed = Typed {
                    id: Id::global(("trade-coins", key)),
                    hint: "0",
                    most: 7,
                    accept: |c| c.is_ascii_digit(),
                    wrong: false,
                    right: true,
                    high: 38.0,
                };
                typed.show(ui, row().width(118.0).rigid(), &mut self.coins, |ui| coin(ui, 24.0));
            });
            let Some(things) = &self.things else { return };
            if things.is_empty() {
                return nothing(ui, "Nothing to trade", |_| {});
            }
            let scroll = Id::global(("trade-wall", key));
            let el = col().expand(1.0).margin_x(-16.0).pads(16.0, 4.0, 16.0, 44.0);
            let mut pressed = None;
            long(ui, scroll, el, 96.0, |ui| {
                let wall = Wall { scroll, top: 4.0, laid: &self.laid, open: None };
                let on = |i: usize| self.picked.contains(&things[i].key);
                wall.with(ui, on, |ui, i, at| {
                    let t = &things[i];
                    let looks = Looks::plain(t, Form::for_slot(t.slot()).small(SMALL, TILE), on(i), you);
                    if ware(ui, (Id::global(("trade", key, &t.key)), at), t, looks, |_, _| {}).clicked {
                        pressed = Some(i);
                    }
                });
            });
            if let Some(uid) = pressed.map(|i| things[i].key.clone()) {
                self.pick(&uid);
                ui.again();
            }
        });
    }
}

#[derive(Default)]
pub struct NewOffer {
    /// The copy this page was opened for: it stands first.
    first: Option<String>,
    who: String,
    /// Why nothing comes of that name.
    wrong: Option<String>,
    them: Option<Arc<Theirs>>,
    finding: Option<Ticket>,
    note: String,
    give: Half,
    get: Half,
    own: Option<Arc<Inventory>>,
}

impl NewOffer {
    pub fn with(first: Option<String>, who: Option<String>, desk: &mut Desk) -> NewOffer {
        let give = Half { picked: first.iter().cloned().collect(), ..Half::default() };
        let mut new = NewOffer { first, give, who: who.unwrap_or_default(), ..NewOffer::default() };
        new.find(desk, false);
        new
    }

    /// Before the page is built: what we have, and whether they were found.
    pub fn look(&mut self, desk: &mut Desk, inv: Option<&Arc<Inventory>>) {
        if let Some(inv) = inv
            && !same(&self.own, &Some(inv.clone()))
        {
            let mut all: Vec<&Instance> = inv.items.iter().filter(|i| i.state == "owned" && i.tradable).collect();
            all.sort_by_key(|i| Some(&i.uid) != self.first.as_ref());
            self.give.hold(all.into_iter());
            self.own = Some(inv.clone());
        }
        if let Some(found) = self.finding.and_then(|t| desk.answer::<Theirs>(t)) {
            self.finding = None;
            self.found(found);
        }
    }

    fn found(&mut self, found: Result<Arc<Theirs>, Trouble>) {
        self.get.picked.clear();
        self.get.things = None;
        self.wrong = match &found {
            Ok(t) if t.can_trade => None,
            Ok(_) => Some("Can’t trade yet".into()),
            Err(t) if t.status == 404 => Some("Nobody has that name".into()),
            Err(t) => Some(reason(t)),
        };
        self.them = found.ok();
        if let Some(them) = &self.them {
            self.get.hold(them.items.iter());
        }
    }

    /// Another name stands there: what was found was not theirs, and an answer that is still on its way
    /// is not about them either.
    fn somebody_else(&mut self) {
        (self.wrong, self.them, self.finding) = (None, None, None);
        self.get = Half { coins: std::mem::take(&mut self.get.coins), ..Half::default() };
    }

    fn find(&mut self, desk: &mut Desk, busy: bool) {
        let who = self.who.trim();
        if who.is_empty() || busy || self.finding.is_some() {
            return;
        }
        let path = format!("/players/{}/inventory", escaped(who));
        self.finding = Some(desk.send::<Theirs>(Method::Get, &path, &()));
    }

    /// Why it cannot be sent, whatever is in it.
    fn why(&self, signed: bool, gate: Option<&Gate>, coins: Option<u64>) -> Option<String> {
        let no = |status, error: &str, more| Some(reason(&Trouble { status, error: error.into(), more }));
        let most = known().trade.max_credits_per_day;
        match gate {
            _ if !signed => no(401, "guest", Value::Null),
            Some(g) if !g.ok => no(403, &g.reason, json!({ "need": g.need })),
            _ if self.give.credits() > coins.unwrap_or(0) => Some("Not enough coins".into()),
            // The server counts both sides together.
            _ if self.give.credits().saturating_add(self.get.credits()) > most => {
                Some(format!("At most {} coins a day", count(most)))
            }
            _ => None,
        }
    }

    /// What is to be sent. None: there is nobody to send it to, or nothing in it.
    fn offer(&self) -> Option<Offer> {
        let them = self.them.as_ref().filter(|t| t.can_trade)?;
        let offer = Offer {
            to: them.name.clone(),
            give_items: self.give.picked.clone(),
            give_credits: self.give.credits(),
            get_items: self.get.picked.clone(),
            get_credits: self.get.credits(),
            note: self.note.trim().into(),
        };
        let things = offer.give_items.len() + offer.get_items.len();
        (things > 0 || offer.give_credits + offer.get_credits > 0).then_some(offer)
    }

    /// `at`: where the two halves are. Gives what is to be sent.
    pub fn view(
        &mut self,
        ui: &mut Ui,
        desk: &mut Desk,
        counter: &Counter,
        gate: Option<&Gate>,
        at: Rect,
    ) -> Option<Offer> {
        let kit::Room { h, edge, .. } = kit::room(ui);
        let why = self.why(desk.me().signed_in(), gate, counter.credits());
        let sending = matches!(counter.till.order(), Some(Order::Offer(_)));
        let mut find = false;
        col().at(edge, 236.0).width(380.0).gap(18.0).show(ui, |ui| {
            find = self.name(ui);
            labelled(ui, "Message", |ui| {
                let typed = Typed {
                    id: Id::global("trade-note"),
                    hint: "",
                    most: known().trade.max_note,
                    accept: |c| !c.is_control(),
                    wrong: false,
                    right: false,
                    high: 46.0,
                };
                typed.show(ui, row(), &mut self.note, |_| {});
            });
            if let Some(why) = &why {
                kit::on_picture(why, TextStyle { line_height: 1.2, ..kit::LABEL }).show(ui);
            }
        });
        if find {
            self.find(desk, counter.till.busy());
        }
        let half = (WIDE - 28.0) / 2.0;
        let side = |x| rect(x, at.y, half, at.h);
        let them = self.them.as_ref().map(|t| format!("{} gives", t.name));
        self.give.view(ui, "give", "You give", &counter.name, side(at.x));
        self.get.view(ui, "get", them.as_deref().unwrap_or("You get"), &counter.name, side(at.x + half + 28.0));

        let offer = self.offer().filter(|_| why.is_none());
        let mut sent = false;
        block().at(edge, h - 156.0).width(380.0).show(ui, |ui| {
            let go = slab("SEND").style(kit::big(76.0)).pad(18.0).width(380.0).min_height(112.0).tone(Tone::Yellow);
            let r = go.off(offer.is_none()).busy(sending || self.finding.is_some()).show(ui);
            // Something in it may be gone by the time the button is let go: that is another offer.
            let all = offer.as_ref().and_then(|o| serde_json::to_string(o).ok());
            sent = meant(ui, &r, all);
        });
        offer.filter(|_| sent && self.finding.is_none() && !counter.till.busy())
    }

    /// Who it goes to. True: look for them.
    fn name(&mut self, ui: &mut Ui) -> bool {
        let mut find = false;
        labelled(ui, "Trade with", |ui| {
            let typed = Typed {
                id: Id::global("trade-with"),
                hint: "Name",
                most: 20,
                accept: |c| !c.is_control(),
                wrong: self.wrong.is_some(),
                right: false,
                high: 46.0,
            };
            let busy = self.finding.is_some();
            let r = typed.show(ui, row(), &mut self.who, |ui| {
                let one = slab("").key("find").sym(symbols::SEARCH).small().busy(busy && self.them.is_none());
                block().margin_x(-1.0).rigid().show(ui, |ui| find = one.show(ui).clicked);
            });
            if r.changed {
                self.somebody_else();
            }
            find |= r.submitted;
            if let Some(words) = &self.wrong {
                line(words, kit::TEXT).color(WRONG).show(ui);
            }
        });
        find
    }
}

fn labelled(ui: &mut Ui, label: &str, body: impl FnOnce(&mut Ui)) {
    col().key(label).gap(8.0).show(ui, |ui| {
        kit::on_picture(label, kit::LABEL).show(ui);
        body(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the town says of pal's things, with fewer of them.
    fn pal(can_trade: bool) -> Theirs {
        let item = |uid: &str, def: &str| {
            json!({ "uid": uid, "def": def, "mint": 1, "quality": [], "attrs": {}, "origin": "admin",
                "tradable": true, "state": "owned", "createdAt": 1 })
        };
        let items = [item("a", "hat.crown"), item("b", "dye.gold")];
        serde_json::from_value(json!({ "name": "pal", "items": items, "canTrade": can_trade })).unwrap()
    }

    fn ours() -> Arc<Inventory> {
        let item = |uid: &str, state: &str, tradable: bool| json!({ "uid": uid, "def": "hat.cap", "quality": [], "attrs": {}, "state": state, "tradable": tradable });
        let items =
            [item("x", "owned", true), item("y", "listed", true), item("z", "owned", false), item("w", "owned", true)];
        Arc::new(serde_json::from_value(json!({ "items": items, "credits": 900 })).unwrap())
    }

    fn keys(h: &Half) -> Vec<&str> {
        h.things.iter().flatten().map(|t| t.key.as_str()).collect()
    }

    #[test]
    fn only_what_can_be_given_away_is_there_and_the_chosen_copy_first() {
        let mut desk = Desk::pretend(Default::default());
        let mut n = NewOffer::with(Some("w".into()), None, &mut desk);
        n.look(&mut desk, Some(&ours()));
        assert_eq!((keys(&n.give), n.give.picked.as_slice()), (vec!["w", "x"], ["w".to_string()].as_slice()));
        // It is sold meanwhile: it does not stay in the offer unseen.
        let mut left = Inventory::clone(&ours());
        left.items.retain(|i| i.uid != "w");
        n.look(&mut desk, Some(&Arc::new(left)));
        assert!(n.give.picked.is_empty() && n.finding.is_none());
    }

    #[test]
    fn whoever_it_is_opened_for_is_looked_for_at_once() {
        let them = json!({ "name": "pal", "canTrade": true, "items": [] });
        let mut desk = Desk::pretend([("/players/pal/inventory".into(), them)].into());
        let mut n = NewOffer::with(None, Some("pal".into()), &mut desk);
        desk.step();
        n.look(&mut desk, None);
        assert_eq!((n.who.as_str(), n.them.as_ref().map(|t| t.name.as_str())), ("pal", Some("pal")));
    }

    #[test]
    fn an_offer_needs_somebody_and_something() {
        let mut n = NewOffer::default();
        n.give.coins = "250".into();
        assert_eq!(n.offer(), None);
        n.found(Ok(Arc::new(pal(false))));
        assert_eq!((n.offer(), n.wrong.as_deref()), (None, Some("Can’t trade yet")));
        n.found(Ok(Arc::new(pal(true))));
        n.get.pick("b");
        n.note = "  please ".into();
        let sent = serde_json::to_value(n.offer().unwrap()).unwrap();
        // The body the web game sends.
        let body = json!({ "to": "pal", "giveItems": [], "giveCredits": 250, "getItems": ["b"], "getCredits": 0,
            "note": "please" });
        assert_eq!(sent, body);
        // Somebody else: what was asked of pal is not asked of them.
        n.found(Ok(Arc::new(Theirs { name: "rookie".into(), ..pal(true) })));
        assert!(n.offer().unwrap().get_items.is_empty());
        // Another name is typed: nobody is found until they are looked for, and the coins stay.
        n.get.coins = "40".into();
        n.somebody_else();
        assert!(n.offer().is_none() && n.get.things.is_none() && n.finding.is_none());
        assert_eq!(n.get.credits(), 40);
        let nobody = Trouble { status: 404, error: "not_found".into(), more: Value::Null };
        n.found(Err(nobody));
        assert_eq!((n.offer(), n.wrong.as_deref()), (None, Some("Nobody has that name")));
        assert!(n.get.things.is_none());
    }

    #[test]
    fn why_it_cannot_be_sent() {
        let most = known().trade.max_credits_per_day;
        let mut both = NewOffer::default();
        (both.give.coins, both.get.coins) = ((most / 2 + 1).to_string(), (most / 2 + 1).to_string());
        assert!(both.why(true, None, Some(most)).unwrap().ends_with("coins a day"));

        let ok = Gate { ok: true, ..Gate::default() };
        // What the town says to rookie.
        let shut: Gate = serde_json::from_str(r#"{ "ok": false, "reason": "level", "need": 5 }"#).unwrap();
        let mut n = NewOffer::default();
        assert_eq!(n.why(true, Some(&shut), Some(900)).as_deref(), Some("From level 5"));
        assert_eq!(n.why(false, None, None).as_deref(), Some("Sign in first"));
        assert_eq!(n.why(true, Some(&ok), Some(900)), None);
        n.give.coins = "901".into();
        assert_eq!(n.why(true, Some(&ok), Some(900)).as_deref(), Some("Not enough coins"));
        n.get.coins = "5001".into();
        assert_eq!(n.why(true, Some(&ok), Some(901)).as_deref(), Some("At most 5,000 coins a day"));
    }

    #[test]
    fn eight_things_on_each_side() {
        let mut h = Half::default();
        for i in 0..10 {
            h.pick(&i.to_string());
        }
        assert_eq!(h.picked.len(), known().trade.max_items_per_side);
        h.pick("3");
        assert!(!h.picked.contains(&"3".to_string()) && h.picked.len() == 7);
    }
}
