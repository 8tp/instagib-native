//! The till: whatever costs or moves something goes through here, one at a time.
//!
//! While one order is on its way no other is taken, so a second click buys nothing twice. When an
//! answer gets lost nobody guesses: the inventory (or the list of offers) is asked for again, until
//! it says whether the thing happened, and only then the till is free again.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ig_desk::{Desk, Method, Ticket, Trouble};
use ig_items::Instance;
use serde_json::{Value, json};

use crate::reason::unsure;
use crate::wire::{CASES, INVENTORY, Inventory, Listing, MINE, Offer, Receipt, SHELF, State, TRADES, Trades};

/// How long between two questions about the same lost answer.
const AGAIN: Duration = Duration::from_millis(if cfg!(test) { 30 } else { 3000 });

/// What a case is paid with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pay {
    Daily,
    Roll,
    Credits,
}

impl Pay {
    fn name(self) -> &'static str {
        match self {
            Pay::Daily => "daily",
            Pay::Roll => "roll",
            Pay::Credits => "credits",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// From the market, and off it again.
    Buy(Listing),
    Unlist(Listing),
    Sell {
        item: Instance,
        price: u32,
    },
    /// From the Top Shelf, by its kind.
    Shelf(String),
    /// Outright, by its kind.
    Item(String),
    /// Copies into coins.
    Salvage(Vec<String>),
    Open {
        case: String,
        pay: Pay,
    },
    Offer(Offer),
    Accept(u64),
    Decline(u64),
    Cancel(u64),
}

impl Order {
    fn question(&self) -> (String, Value) {
        match self {
            Order::Buy(l) => ("/market/buy".into(), json!({ "id": l.id })),
            Order::Unlist(l) => ("/market/unlist".into(), json!({ "id": l.id })),
            Order::Sell { item, price } => ("/market/list".into(), json!({ "uid": item.uid, "price": price })),
            Order::Shelf(id) => ("/shelf/buy".into(), json!({ "id": id })),
            Order::Item(def) => ("/items/buy".into(), json!({ "def": def })),
            Order::Salvage(uids) => ("/inventory/salvage".into(), json!({ "uids": uids })),
            Order::Open { case, pay } => ("/cases/open".into(), json!({ "caseId": case, "pay": pay.name() })),
            Order::Offer(offer) => ("/trades/offer".into(), serde_json::to_value(offer).unwrap_or_default()),
            Order::Accept(id) => (format!("/trades/{id}/accept"), json!({})),
            Order::Decline(id) => (format!("/trades/{id}/decline"), json!({})),
            Order::Cancel(id) => (format!("/trades/{id}/cancel"), json!({})),
        }
    }

    /// It is about an offer, and the list of those knows how it went.
    fn trade(&self) -> bool {
        matches!(self, Order::Offer(_) | Order::Accept(_) | Order::Decline(_) | Order::Cancel(_))
    }

    /// After a lost answer: what the inventory says now. None: it did not happen.
    fn proof(&self, had: &HashSet<String>, now: &Inventory) -> Option<Receipt> {
        let state = |uid: &str, state: &str| now.item(uid).filter(|i| i.state == state).cloned();
        // A copy that was not there before.
        let came = |ok: &dyn Fn(&Instance) -> bool| now.items.iter().find(|i| !had.contains(&i.uid) && ok(i)).cloned();
        let item = match self {
            Order::Buy(l) | Order::Unlist(l) => Some(state(&l.item.uid, "owned")?),
            // It may have been sold already.
            Order::Sell { item, .. } if now.item(&item.uid).is_none() => None,
            Order::Sell { item, .. } => Some(state(&item.uid, "listed")?),
            Order::Shelf(def) | Order::Item(def) => Some(came(&|i| i.def == *def)?),
            // A copy out of a case does not say out of which, nor what was paid: one that was opened
            // somewhere else meanwhile looks just like it. Whatever it was lies in the locker.
            Order::Open { .. } => return None,
            Order::Salvage(uids) if uids.iter().all(|uid| now.item(uid).is_none()) => None,
            _ => return None,
        };
        let removed = if let Order::Salvage(uids) = self { uids.clone() } else { Vec::new() };
        let tier = item.as_ref().map(Instance::tier);
        Some(Receipt {
            credits: Some(now.credits),
            free_rolls: Some(now.free_rolls),
            item,
            removed,
            tier,
            ..Receipt::default()
        })
    }

    fn proof_of_trade(&self, had: &HashSet<String>, now: &Trades) -> Option<Receipt> {
        let became = |id: &u64, state| now.history.iter().any(|t| t.id == *id && t.state == state);
        let yes = match self {
            Order::Offer(o) => {
                let same = |t: &&crate::wire::Trade| t.to.eq_ignore_ascii_case(&o.to) && o.is(t);
                // It may have been answered already.
                let all = now.outgoing.iter().chain(&now.history);
                all.filter(|t| !had.contains(&t.id.to_string())).any(|t| same(&t))
            }
            Order::Accept(id) => became(id, State::Accepted),
            Order::Decline(id) => became(id, State::Declined),
            Order::Cancel(id) => became(id, State::Cancelled),
            _ => false,
        };
        yes.then(Receipt::default)
    }
}

/// How an order went.
#[derive(Debug)]
pub struct Done {
    pub order: Order,
    pub result: Result<Receipt, Trouble>,
}

#[derive(Debug)]
enum Way {
    Sent(Ticket),
    /// Its answer was lost. What there is now is found out with a question of our own: what the pages
    /// know is written by others, too, and may be as old as the order.
    Lost(Trouble, Asked),
}

#[derive(Debug)]
enum Asked {
    Out(Ticket),
    /// That answer was lost as well, at this moment.
    Lost(Instant),
}

impl Asked {
    fn of(order: &Order, desk: &mut Desk) -> Asked {
        Asked::Out(if order.trade() {
            desk.send::<Trades>(Method::Get, TRADES, &())
        } else {
            desk.send::<Inventory>(Method::Get, INVENTORY, &())
        })
    }
}

#[derive(Debug, Default)]
pub struct Till {
    now: Option<(Order, Way)>,
    /// Who we were when it was sent: [`Desk::turn`].
    turn: u32,
    /// What was there when it was sent: uids, or the numbers of the offers.
    had: HashSet<String>,
}

impl Till {
    pub fn busy(&self) -> bool {
        self.now.is_some()
    }

    /// What is on its way.
    pub fn order(&self) -> Option<&Order> {
        self.now.as_ref().map(|(order, _)| order)
    }

    /// False: something else is on its way, or we do not know yet what there is. Nothing was sent.
    pub fn send(&mut self, desk: &mut Desk, order: Order) -> bool {
        if self.busy() {
            return false;
        }
        // Without knowing what was there before, a lost answer could never be found out.
        let had = if order.trade() {
            let all = |t: Arc<Trades>| t.outgoing.iter().chain(&t.history).map(|t| t.id.to_string()).collect();
            desk.get::<Trades>(TRADES).now.map(all)
        } else {
            desk.get::<Inventory>(INVENTORY).now.map(|i| i.items.iter().map(|i| i.uid.clone()).collect())
        };
        let Some(had) = had else { return false };
        (self.had, self.turn) = (had, desk.turn());
        let (path, body) = order.question();
        let ticket = desk.send::<Receipt>(Method::Post, &path, &body);
        self.now = Some((order, Way::Sent(ticket)));
        true
    }

    /// Once a frame. Each order comes back once.
    pub fn step(&mut self, desk: &mut Desk) -> Option<Done> {
        let (order, way) = self.now.as_mut()?;
        let result = match way {
            Way::Sent(ticket) => match desk.answer::<Receipt>(*ticket)? {
                Ok(receipt) => Ok(Arc::unwrap_or_clone(receipt)),
                Err(t) if unsure(&t) => {
                    *way = Way::Lost(t, Asked::of(order, desk));
                    return None;
                }
                Err(t) => Err(t),
            },
            // What somebody else has says nothing about what we bought.
            Way::Lost(why, _) if self.turn != desk.turn() => Err(why.clone()),
            Way::Lost(_, asked @ Asked::Lost(_)) => {
                if matches!(asked, Asked::Lost(at) if at.elapsed() > AGAIN) {
                    *asked = Asked::of(order, desk);
                }
                return None;
            }
            Way::Lost(why, asked @ Asked::Out(_)) => {
                let Asked::Out(ticket) = *asked else { return None };
                let proof = if order.trade() {
                    desk.answer::<Trades>(ticket)?.map(|now| order.proof_of_trade(&self.had, &now))
                } else {
                    desk.answer::<Inventory>(ticket)?.map(|now| order.proof(&self.had, &now))
                };
                let result = match proof {
                    Ok(receipt) => receipt.ok_or_else(|| why.clone()),
                    // We are nobody any more, and shall not hear about it.
                    Err(no) if no.status == 401 => Err(why.clone()),
                    Err(_) => {
                        *asked = Asked::Lost(Instant::now());
                        return None;
                    }
                };
                desk.refresh(if order.trade() { TRADES } else { INVENTORY });
                result
            }
        };
        let (order, _) = self.now.take()?;
        let done = Done { order, result };
        enter(desk, &done);
        Some(done)
    }
}

/// Writes it into what the pages know, as far as the answer says, and asks for the rest.
fn enter(desk: &mut Desk, done: &Done) {
    let about: &[&str] = match done.order {
        Order::Buy(_) | Order::Unlist(_) | Order::Sell { .. } => &[MINE],
        Order::Shelf(_) => &[SHELF],
        // What a trade moved only the server knows.
        Order::Accept(_) => &[TRADES, INVENTORY],
        Order::Offer(_) | Order::Decline(_) | Order::Cancel(_) => &[TRADES],
        // Whether it went well or nobody knows.
        Order::Open { .. } => &[CASES],
        Order::Item(_) | Order::Salvage(_) => &[],
    };
    if let (Ok(r), false) = (&done.result, done.order.trade())
        && let Some(known) = desk.get::<Inventory>(INVENTORY).now
    {
        desk.put(INVENTORY, after(Inventory::clone(&known), &done.order, r));
        // What was worn is not any more, and only the server knows what is there instead.
        if let Order::Sell { .. } | Order::Salvage(_) = done.order {
            desk.refresh(INVENTORY);
        }
        // What a case costs and what is waiting stands there, too, and the coins on other pages.
        desk.refresh(CASES);
        desk.who();
    }
    if let Order::Accept(_) = done.order {
        desk.refresh(CASES);
        desk.who();
    }
    for path in about {
        desk.refresh(path);
    }
}

fn after(mut inv: Inventory, order: &Order, r: &Receipt) -> Inventory {
    inv.credits = r.credits.unwrap_or(inv.credits);
    inv.free_rolls = r.free_rolls.unwrap_or(inv.free_rolls);
    inv.items.retain(|i| !r.removed.contains(&i.uid));
    match order {
        Order::Sell { item, .. } | Order::Unlist(Listing { item, .. }) => {
            let state = if matches!(order, Order::Unlist(_)) { "owned" } else { "listed" };
            for i in inv.items.iter_mut().filter(|i| i.uid == item.uid) {
                i.state = state.into();
            }
        }
        _ => {
            if let Some(item) = &r.item {
                inv.items.retain(|i| i.uid != item.uid);
                inv.items.push(item.clone());
            }
        }
    }
    inv
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::{Posts, Reply, town, until};

    /// As the town tells of one copy.
    fn copy(uid: &str, def: &str, state: &str, origin: &str) -> Value {
        json!({ "uid": uid, "def": def, "mint": 3, "quality": [], "attrs": {}, "origin": origin,
            "tradable": true, "state": state, "createdAt": 1_766_000_000_000_u64 })
    }

    fn inventory(credits: u64, rolls: u32, items: &[Value]) -> Value {
        json!({ "ok": true, "items": items, "equipped": {}, "looks": {}, "credits": credits, "freeRolls": rolls,
            "entitlements": [] })
    }

    fn listing() -> Listing {
        let item = copy("u-beam", "rail.crimson", "listed", "case");
        serde_json::from_value(json!({ "id": 95, "price": 22, "seller": "orbital_ken135", "item": item })).unwrap()
    }

    /// What the server does when it is told to do something: what one has then, and what it answers.
    type Does = fn(&Value) -> (Value, Reply);

    /// A till at a server where one has `had` until something was done. Afterwards the first
    /// `deaf` questions about the inventory are not answered.
    fn till(had: Value, mut deaf: u32, does: Does) -> (Desk, Posts, Till) {
        let (mut now, mut did) = (had, false);
        let (mut desk, posts) = town(move |path, post| match (path, post) {
            (_, Some(body)) => {
                let (then, reply) = does(body);
                (now, did) = (then, true);
                reply
            }
            (INVENTORY | TRADES, None) if did && deaf > 0 => {
                deaf -= 1;
                Reply::Say(502, json!("<html>"))
            }
            (INVENTORY | TRADES, None) => Reply::Say(200, now.clone()),
            _ => Reply::Say(404, json!({ "ok": false, "error": "not_found" })),
        });
        until(&mut desk, |d| d.get::<Inventory>(INVENTORY).now);
        until(&mut desk, |d| d.get::<Trades>(TRADES).now);
        (desk, posts, Till::default())
    }

    fn finished(desk: &mut Desk, till: &mut Till) -> Done {
        until(desk, |desk| till.step(desk))
    }

    fn bought() -> Value {
        inventory(978, 0, &[copy("u-beam", "rail.crimson", "owned", "market")])
    }

    #[test]
    fn a_second_press_buys_nothing_twice() {
        let (mut desk, posts, mut till) = till(inventory(1000, 0, &[]), 0, |_| {
            let item = copy("u-beam", "rail.crimson", "owned", "market");
            (bought(), Reply::Say(200, json!({ "ok": true, "item": item, "price": 22, "credits": 978 })))
        });
        assert!(till.send(&mut desk, Order::Buy(listing())));
        assert!(!till.send(&mut desk, Order::Buy(listing())));
        assert!(!till.send(&mut desk, Order::Item("hat.tophat".into())));
        assert_eq!(finished(&mut desk, &mut till).result.unwrap().credits, Some(978));
        assert!(!till.busy());
        assert_eq!(*posts.lock().unwrap(), [("/market/buy".to_string(), json!({ "id": 95 }))]);
        // And the pages know it without having asked.
        let inv = desk.get::<Inventory>(INVENTORY).now.unwrap();
        assert_eq!((inv.credits, inv.item("u-beam").map(|i| i.state.as_str())), (978, Some("owned")));
    }

    #[test]
    fn nothing_is_bought_before_we_know_what_we_have() {
        let (mut desk, posts) = town(|_, _| Reply::Lost);
        let mut till = Till::default();
        assert!(!till.send(&mut desk, Order::Shelf("hat.colander".into())));
        assert!(!till.busy() && posts.lock().unwrap().is_empty());
    }

    #[test]
    fn a_lost_answer_is_found_out_and_not_sent_again() {
        // The server cannot be reached for a while after that, either.
        let (mut desk, posts, mut till) = till(inventory(1000, 0, &[]), 3, |_| (bought(), Reply::Lost));
        till.send(&mut desk, Order::Buy(listing()));
        let mut refused = 0;
        let done = until(&mut desk, |desk| {
            let done = till.step(desk);
            if done.is_none() {
                refused += u32::from(!till.send(desk, Order::Buy(listing())));
            }
            done
        });
        let receipt = done.result.unwrap();
        assert_eq!((receipt.credits, receipt.item.unwrap().uid.as_str()), (Some(978), "u-beam"));
        assert!(refused > 0);
        assert_eq!(posts.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_question_that_never_arrived_is_an_error() {
        let (mut desk, posts, mut till) = till(inventory(1000, 0, &[]), 0, |_| (inventory(1000, 0, &[]), Reply::Lost));
        till.send(&mut desk, Order::Buy(listing()));
        let done = finished(&mut desk, &mut till);
        assert_eq!(crate::reason::reason(&done.result.unwrap_err()), "No connection");
        assert!(!till.busy());
        assert_eq!(posts.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_refusal_is_told_as_it_is() {
        let (mut desk, _, mut till) = till(inventory(1000, 0, &[]), 0, |_| {
            (inventory(1000, 0, &[]), Reply::Say(409, json!({ "ok": false, "error": "not_active" })))
        });
        till.send(&mut desk, Order::Buy(listing()));
        let done = finished(&mut desk, &mut till);
        assert_eq!(crate::reason::reason(&done.result.unwrap_err()), "It’s gone");
        assert_eq!(desk.get::<Inventory>(INVENTORY).now.unwrap().credits, 1000);
    }

    #[test]
    fn a_case_whose_answer_was_lost_is_not_guessed_at() {
        let had = [copy("u-old", "hat.cap", "owned", "case")];
        let (mut desk, posts, mut till) = till(inventory(50, 2, &had), 0, |_| {
            let now = [copy("u-old", "hat.cap", "owned", "case"), copy("u-new", "hat.crown", "owned", "case")];
            (inventory(50, 1, &now), Reply::Lost)
        });
        till.send(&mut desk, Order::Open { case: "hat".into(), pay: Pay::Roll });
        // It may have been opened in another window.
        let why = finished(&mut desk, &mut till).result.unwrap_err();
        assert!(unsure(&why) && !till.busy());
        until(&mut desk, |d| d.get::<Inventory>(INVENTORY).now.filter(|i| i.item("u-new").is_some()));
        assert_eq!(*posts.lock().unwrap(), [("/cases/open".to_string(), json!({ "caseId": "hat", "pay": "roll" }))]);
    }

    #[test]
    fn putting_something_on_does_not_look_like_the_end_of_a_purchase() {
        // While a lost answer is found out, something else writes down what one has.
        let (mut desk, posts, mut till) = till(inventory(1000, 0, &[]), 2, |_| (bought(), Reply::Lost));
        till.send(&mut desk, Order::Buy(listing()));
        let done = until(&mut desk, |desk| {
            let done = till.step(desk);
            if done.is_none()
                && let Some(known) = desk.get::<Inventory>(INVENTORY).now
            {
                desk.put(INVENTORY, Inventory::clone(&known));
            }
            done
        });
        assert_eq!(done.result.unwrap().credits, Some(978));
        assert_eq!(posts.lock().unwrap().len(), 1);
    }

    #[test]
    fn what_somebody_else_has_is_no_proof() {
        let (mut desk, _, mut till) = till(inventory(1000, 0, &[]), 0, |_| (bought(), Reply::Lost));
        till.send(&mut desk, Order::Buy(listing()));
        till.turn += 1;
        assert!(finished(&mut desk, &mut till).result.is_err());
        assert!(!till.busy());
    }

    #[test]
    fn spares_are_gone_or_they_are_not() {
        let spare = || copy("u-1", "hat.cap", "owned", "case");
        let order = || Order::Salvage(vec!["u-1".into()]);
        let (mut desk, _, mut till) = till(inventory(0, 0, &[spare()]), 0, |_| (inventory(5, 0, &[]), Reply::Lost));
        till.send(&mut desk, order());
        let receipt = finished(&mut desk, &mut till).result.unwrap();
        assert_eq!((receipt.credits, receipt.removed), (Some(5), vec!["u-1".to_string()]));
        let (mut desk, _, mut till) = self::till(inventory(0, 0, &[spare()]), 0, |_| {
            (inventory(0, 0, &[copy("u-1", "hat.cap", "owned", "case")]), Reply::Lost)
        });
        till.send(&mut desk, order());
        assert!(finished(&mut desk, &mut till).result.is_err());
        assert!(desk.get::<Inventory>(INVENTORY).now.unwrap().item("u-1").is_some());
    }

    fn trades(state: &str, side: &str) -> Value {
        let give = json!({ "items": [copy("u-1", "hat.crown", "owned", "admin")], "credits": 250 });
        let t = json!({ "id": 4, "fromId": "a", "from": "pal", "toId": "b", "to": "tester", "give": give,
            "get": { "items": [], "credits": 0 }, "note": "", "state": state, "createdAt": 1, "expiresAt": 2,
            "resolvedAt": 0 });
        let mut all = json!({ "ok": true, "incoming": [], "outgoing": [], "history": [], "gate": { "ok": true } });
        all[side] = json!([t]);
        all
    }

    #[test]
    fn a_trade_whose_answer_was_lost_is_looked_up_among_the_trades() {
        let (mut desk, posts, mut till) =
            till(trades("pending", "incoming"), 1, |_| (trades("accepted", "history"), Reply::Lost));
        till.send(&mut desk, Order::Accept(4));
        assert!(finished(&mut desk, &mut till).result.is_ok());
        assert_eq!(posts.lock().unwrap().len(), 1);
        // The other one took it back first.
        let (mut desk, _, mut till) =
            self::till(trades("pending", "incoming"), 0, |_| (trades("cancelled", "history"), Reply::Lost));
        till.send(&mut desk, Order::Accept(4));
        assert!(finished(&mut desk, &mut till).result.is_err());
    }

    #[test]
    fn an_offer_whose_answer_was_lost_is_found_by_what_is_in_it() {
        let none = json!({ "ok": true, "incoming": [], "outgoing": [], "history": [], "gate": { "ok": true } });
        let offer =
            || Offer { to: "Tester".into(), give_items: vec!["u-1".into()], give_credits: 250, ..Offer::default() };
        let (mut desk, _, mut till) = till(none, 0, |_| (trades("pending", "outgoing"), Reply::Lost));
        till.send(&mut desk, Order::Offer(offer()));
        assert!(finished(&mut desk, &mut till).result.is_ok());
        // One like it that was there before is no proof.
        let (mut desk, _, mut till) =
            self::till(trades("pending", "outgoing"), 0, |_| (trades("pending", "outgoing"), Reply::Lost));
        till.send(&mut desk, Order::Offer(offer()));
        assert!(finished(&mut desk, &mut till).result.is_err());
    }
}
