//! We and one other person: who asked whom, the open trade, what was said. What is offered and who is
//! ready is the server's word; only our own half may be a step ahead of it, for as long as its answer
//! is on the way.

use std::collections::HashMap;

use ig_items::Instance;

use crate::tables::tables;
use crate::wire::{AskNo, Asked, Asks, By, From, Half, Heard, Kind, Person, Say, Side, Trade, TradeEnd, TradeNo, Who};

/// Seconds between two offers: the server reads ten messages a second.
const GAP: f64 = 0.16;
/// After the last step or digit, before coins are sent.
const COINS: f64 = 0.28;
/// No answer by then: the server's half counts.
const ANSWER: f64 = 2.0;
/// A little too early for the server: once more, this often, for the same offer only.
const AGAIN: f64 = 0.25;
const TRIES: u32 = 3;
/// A second press of the same thing, while the answer to the first is on its way, says nothing.
const ONCE: f64 = 0.7;
const SAY: f64 = 0.75;
const AWAKE: f64 = 20.0;
const TOO_FAST: f64 = 1.0;
/// Why something is over whose end we have not heard. The server never says that.
pub const UNSURE: &str = "unsure";

/// Our half as we left it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub items: Vec<Instance>,
    pub coins: i64,
}

impl Offer {
    fn of(half: &Half) -> Offer {
        Offer { items: half.items.clone(), coins: half.coins }
    }

    fn same(&self, half: &Half) -> bool {
        same(self.coins, &self.items, half)
    }
}

fn same(coins: i64, items: &[Instance], half: &Half) -> bool {
    coins == half.coins && items.len() == half.items.len() && items.iter().all(|i| has(&half.items, &i.uid))
}

fn has(items: &[Instance], uid: &str) -> bool {
    items.iter().any(|i| i.uid == uid)
}

/// What the other one did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theirs {
    In,
    Out,
    More,
    Less,
    Ready,
    Unready,
    Confirmed,
}

/// Something that happened once: a sound, a word at the edge, the end of a trade.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Ask(Box<Asks>),
    AskNo(AskNo),
    AskEnd { why: String, name: String, ours: bool },
    Open,
    Theirs(Theirs),
    Locked,
    Said(Side),
    No(TradeNo),
    End { end: Box<TradeEnd>, trade: Box<Trade> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    /// Another one each time, so that the same phrase twice is two.
    pub n: u32,
    pub phrase: String,
}

/// The offer we said Ready or Confirm to.
#[derive(Clone, Copy, Debug, Default)]
struct Yes {
    no: i64,
    tries: u32,
}

#[derive(Debug, Default)]
pub struct Talk {
    pub people: HashMap<Who, Person>,
    /// Others who want something of us; the oldest is shown.
    pub asks: Vec<Asks>,
    pub asked: Vec<Asked>,
    pub trade: Option<Box<Trade>>,
    /// Our half as we left it, until the server says the same.
    pub mine: Option<Offer>,
    /// Taken out by them with the last change …
    pub gone: Vec<Instance>,
    /// … and fewer coins than before it.
    pub fell: bool,
    pub said: [Option<Said>; 2],
    pub requests: From,
    pub events: Vec<Event>,
    pub says: Vec<Say>,
    now: f64,
    clock: f64,
    /// When something is due: our offer, giving up on its answer, and another yes.
    offer_at: Option<f64>,
    answer_at: Option<f64>,
    again_at: Option<(f64, bool)>,
    /// Our half has changed and isn't sent yet, or was sent and isn't said back yet.
    waiting: bool,
    flying: bool,
    /// We went back from the last page.
    backing: bool,
    yes: Yes,
    /// The last page we have confirmed: its trade, and its offer.
    sworn: Option<(i64, i64)>,
    /// Said and not answered yet: a yes to this offer (`true`: the last one), and whom we asked.
    agreed: Option<(i64, bool, f64)>,
    wanted: Option<(Who, f64)>,
    ready_at: f64,
    sent_at: Option<f64>,
    said_at: Option<f64>,
    awake_at: Option<f64>,
    n: u32,
}

impl Talk {
    /// Once a frame and before anything is heard. Seconds of this machine, milliseconds of the server.
    pub fn step(&mut self, now: f64, clock: f64) {
        (self.now, self.clock) = (now, clock);
        let due = |at: &mut Option<f64>| at.take_if(|at| now >= *at).is_some();
        if due(&mut self.offer_at) {
            self.flush();
        }
        if due(&mut self.answer_at) {
            self.flying = false;
            self.give_up();
        }
        if let Some((_, sure)) = self.again_at.take_if(|(at, _)| now >= *at)
            && self.trade.as_ref().is_some_and(|t| t.no == self.yes.no)
        {
            self.agree(sure);
        }
    }

    /// The line is lost: the server has ended everything by now, and only who was there is left.
    pub fn cut(&mut self) {
        let (people, requests) = (std::mem::take(&mut self.people), self.requests);
        self.leave_all();
        (self.people, self.requests) = (people, requests);
    }

    /// Out of the Drive-in, or into it once more.
    pub fn leave_all(&mut self) {
        let (trade, sworn) = (self.trade.take(), self.sworn);
        let (now, clock, n) = (self.now, self.clock, self.n);
        let events = std::mem::take(&mut self.events);
        *self = Talk { now, clock, n, events, ..Talk::default() };
        if let Some(trade) = trade {
            // Both may have confirmed, and only the word that it is done has not reached us.
            let unsure = trade.locked && sworn == Some((trade.id, trade.no));
            let end = TradeEnd {
                id: trade.id,
                why: if unsure { UNSURE } else { "left" }.into(),
                by: By::You,
                trade: None,
                gave: None,
                got: None,
                coins: None,
            };
            self.events.push(Event::End { end: Box::new(end), trade });
        }
    }

    pub fn meets(&mut self, people: Vec<Person>) {
        self.people = people.into_iter().map(|p| (p.id.clone(), p)).collect();
    }

    pub fn lost(&mut self, id: &str) {
        self.people.remove(id);
    }

    /// True: it was about this.
    pub fn hear(&mut self, heard: &Heard) -> bool {
        match heard {
            Heard::Asked(_) | Heard::AskNo(_) | Heard::AskEnd { .. } => self.wanted = None,
            Heard::Trade(_) | Heard::TradeNo(_) | Heard::TradeEnd(_) => self.agreed = None,
            _ => {}
        }
        match heard {
            Heard::Meta { players } => self.people.extend(players.iter().map(|p| (p.id.clone(), p.clone()))),
            Heard::Requests { from } => self.requests = *from,
            Heard::Ask(ask) => {
                self.asks.retain(|a| a.id != ask.id);
                self.asks.push(ask.clone());
                self.events.push(Event::Ask(Box::new(ask.clone())));
            }
            Heard::Asked(asked) => {
                self.asked.retain(|a| a.id != asked.id);
                self.asked.push(asked.clone());
            }
            Heard::AskNo(no) => self.events.push(Event::AskNo(no.clone())),
            Heard::AskEnd { id, why } => {
                let ours = self.asked.iter().find(|a| a.id == *id).map(|a| a.name.clone());
                let theirs = self.asks.iter().find(|a| a.id == *id).map(|a| a.from.name.clone());
                self.asks.retain(|a| a.id != *id);
                self.asked.retain(|a| a.id != *id);
                let is_ours = ours.is_some();
                if let Some(name) = ours.or(theirs) {
                    self.events.push(Event::AskEnd { why: why.clone(), name, ours: is_ours });
                }
            }
            Heard::Trade(trade) => self.hear_trade(trade),
            Heard::Said { id, from, phrase } => {
                if self.trade.as_ref().is_some_and(|t| t.id == *id) {
                    self.n += 1;
                    self.said[*from as usize] = Some(Said { n: self.n, phrase: phrase.clone() });
                    self.events.push(Event::Said(*from));
                }
            }
            Heard::TradeNo(no) => self.refused(no),
            Heard::TradeEnd(end) => {
                if let Some(trade) = self.trade.take_if(|t| t.id == end.id) {
                    self.stop();
                    self.clean();
                    self.events.push(Event::End { end: end.clone(), trade });
                }
            }
            _ => return false,
        }
        true
    }

    fn clean(&mut self) {
        (self.mine, self.fell, self.said) = (None, false, [None, None]);
        self.gone.clear();
    }

    fn tell(&mut self, what: Theirs) {
        self.events.push(Event::Theirs(what));
    }

    fn hear_trade(&mut self, new: &Trade) {
        let Some(was) = self.trade.take_if(|t| t.id == new.id) else {
            self.stop();
            self.ready_at = self.now;
            self.clean();
            self.asks.clear();
            self.asked.clear();
            self.trade = Some(Box::new(new.clone()));
            self.events.push(Event::Open);
            return;
        };
        if new.no < was.no {
            self.trade = Some(was);
            return;
        }
        // The wait begins when we see the change, whatever the clocks say: never too early.
        if new.ready_from > was.ready_from {
            self.ready_at = self.now + tables().trade.wait_ms / 1000.0;
        }
        let same_half = self.mine.as_ref().is_some_and(|m| m.same(&new.you));
        if same_half || new.locked {
            self.flying = false;
        }
        let ahead = self.mine.is_some() && !new.locked && (self.waiting || !same_half);
        if !ahead {
            self.still();
            self.mine = None;
        }
        let (a, b) = (&was.they, &new.they);
        let changed = new.no != was.no;
        if changed {
            self.gone = a.items.iter().filter(|i| !has(&b.items, &i.uid)).cloned().collect();
            self.fell = b.coins < a.coins;
        }
        if b.coins < a.coins {
            // As loud as a hat taken out.
            self.tell(Theirs::Less);
        } else if changed && !self.gone.is_empty() {
            self.tell(Theirs::Out);
        } else if changed && b.items.iter().any(|i| !has(&a.items, &i.uid)) {
            self.tell(Theirs::In);
        } else if a.coins < b.coins {
            self.tell(Theirs::More);
        }
        // Taken back by them: not because of a change, and not by us.
        let alone = || same(was.you.coins, &was.you.items, &new.you) && same(a.coins, &a.items, b);
        if !was.locked && new.locked {
            self.events.push(Event::Locked);
        } else if !a.ready && b.ready {
            self.tell(Theirs::Ready);
        } else if a.ready && !b.ready && (!changed || was.locked && alone() && !self.backing) {
            self.tell(Theirs::Unready);
        }
        if !a.confirmed && b.confirmed {
            self.tell(Theirs::Confirmed);
        }
        if changed {
            self.backing = false;
        }
        self.trade = Some(Box::new(new.clone()));
    }

    fn refused(&mut self, no: &TradeNo) {
        let Some(trade) = self.trade.as_ref().filter(|t| t.id == no.id) else { return };
        match no.why.as_str() {
            // The last page was not up long enough.
            "early" => {
                if self.yes.no == trade.no && self.yes.tries < TRIES {
                    self.yes.tries += 1;
                    self.again_at = Some((self.now + AGAIN, no.what == "confirm"));
                }
            }
            "too_fast" if no.what == "offer" && self.mine.is_some() => {
                self.waiting = true;
                self.offer_at = Some(self.now + TOO_FAST);
            }
            // What is true now is on its way.
            "old" => {}
            _ => {
                if no.what == "offer" {
                    self.still();
                    self.give_up();
                }
                self.events.push(Event::No(no.clone()));
            }
        }
    }

    /// The server's half counts. If that is another one, it has to be looked at before anybody is ready.
    fn give_up(&mut self) {
        let Some(mine) = self.mine.take() else { return };
        if self.trade.as_ref().is_some_and(|t| !mine.same(&t.you)) {
            self.ready_at = self.now + tables().trade.wait_ms / 1000.0;
        }
    }

    // --- asking

    /// `place`: at their car, wherever they are.
    pub fn ask(&mut self, to: &str, kind: Kind, place: Option<usize>) {
        if self.wanted.as_ref().is_some_and(|(who, at)| who == to && self.now < at + ONCE) {
            return;
        }
        self.wanted = Some((to.into(), self.now));
        let kind = (kind == Kind::Battle).then_some(kind);
        self.says.push(Say::Ask { to: to.into(), kind, place });
    }

    pub fn ask_back(&mut self, id: i64) {
        self.says.push(Say::AskBack { id });
    }

    pub fn answer(&mut self, id: i64, yes: bool) {
        let before = self.asks.len();
        self.asks.retain(|a| a.id != id);
        if self.asks.len() < before {
            self.says.push(Say::Answer { id, yes });
        }
    }

    pub fn take_requests(&mut self, from: From) {
        self.requests = from;
        self.says.push(Say::Requests { from });
    }

    // --- our half

    pub fn half(&self) -> (&[Instance], i64) {
        match (&self.mine, &self.trade) {
            (Some(m), _) => (&m.items, m.coins),
            (None, Some(t)) => (&t.you.items, t.you.coins),
            _ => (&[], 0),
        }
    }

    /// The most coins we can give now, and whether the day sets the limit.
    pub fn most(&self) -> (i64, bool) {
        let Some(t) = &self.trade else { return (0, false) };
        let day = (t.coins_max - t.they.coins).max(0);
        if day < t.purse { (day, true) } else { (t.purse, false) }
    }

    fn offer(&self) -> Option<Offer> {
        let trade = self.trade.as_ref().filter(|t| !t.locked)?;
        Some(self.mine.clone().unwrap_or_else(|| Offer::of(&trade.you)))
    }

    pub fn put(&mut self, item: &Instance) -> bool {
        let Some(mut mine) = self.offer() else { return false };
        if mine.items.len() >= tables().most_things || has(&mine.items, &item.uid) {
            return false;
        }
        mine.items.push(item.clone());
        self.change(mine, 0.0);
        true
    }

    pub fn take(&mut self, uid: &str) -> bool {
        let Some(mut mine) = self.offer().filter(|m| has(&m.items, uid)) else { return false };
        mine.items.retain(|i| i.uid != uid);
        self.change(mine, 0.0);
        true
    }

    pub fn coins(&mut self, coins: i64) -> bool {
        let coins = coins.clamp(0, self.most().0);
        let Some(mut mine) = self.offer().filter(|m| m.coins != coins) else { return false };
        mine.coins = coins;
        self.change(mine, COINS);
        true
    }

    fn change(&mut self, mine: Offer, wait: f64) {
        self.waiting = true;
        self.answer_at = None;
        self.mine = Some(mine);
        let free = self.sent_at.map_or(0.0, |at| at + GAP - self.now);
        self.offer_at = Some(self.now + wait.max(free));
        if self.offer_at <= Some(self.now) {
            self.offer_at = None;
            self.flush();
        }
    }

    fn flush(&mut self) {
        self.waiting = false;
        let (Some(trade), Some(mine)) = (&self.trade, &self.mine) else { return };
        if trade.locked {
            return;
        }
        if !self.flying && mine.same(&trade.you) {
            // There and back again.
            self.mine = None;
            return;
        }
        let items = mine.items.iter().map(|i| i.uid.clone()).collect();
        self.says.push(Say::Offer { id: trade.id, items, coins: mine.coins });
        self.flying = true;
        self.sent_at = Some(self.now);
        self.answer_at = Some(self.now + ANSWER);
    }

    // --- ready, and the last page

    /// How long until Ready counts, in seconds.
    pub fn until_ready(&self) -> f64 {
        (self.ready_at - self.now).max(0.0)
    }

    /// How long until a moment of the server's, in seconds.
    pub fn until(&self, server: f64) -> f64 {
        ((server - self.clock) / 1000.0).max(0.0)
    }

    /// Ready to what is on the page, never to what is still on its way.
    pub fn ready(&mut self, on: bool) {
        let Some(trade) = &self.trade else { return };
        if on && (self.mine.is_some() || trade.you.ready || self.now < self.ready_at) {
            return;
        }
        let (id, no, locked) = (trade.id, trade.no, trade.locked);
        if on && self.just_agreed(no, false) {
            return;
        }
        self.again_at = None;
        self.yes = Yes { no, tries: 0 };
        if on {
            return self.agree(false);
        }
        self.backing = locked;
        self.says.push(Say::Ready { id, no, on });
    }

    /// `no`: of the page it was held on. If the offer is another one by now, nothing happens.
    pub fn confirm(&mut self, no: i64) {
        let open = self.trade.as_ref().is_some_and(|t| t.locked && t.no == no && !t.you.confirmed);
        if open && !self.just_agreed(no, true) {
            self.yes = Yes { no, tries: 0 };
            self.agree(true);
        }
    }

    fn just_agreed(&self, no: i64, sure: bool) -> bool {
        self.agreed.is_some_and(|(n, s, at)| (n, s) == (no, sure) && self.now < at + ONCE)
    }

    fn agree(&mut self, sure: bool) {
        let Some(id) = self.trade.as_ref().map(|t| t.id) else { return };
        let no = self.yes.no;
        self.agreed = Some((no, sure, self.now));
        if sure {
            self.sworn = Some((id, no));
        }
        self.says.push(if sure { Say::Confirm { id, no } } else { Say::Ready { id, no, on: true } });
    }

    pub fn wish(&mut self, uid: &str) {
        if let Some(t) = &self.trade {
            let on = !t.they.wished.iter().any(|w| w == uid);
            self.says.push(Say::Wish { id: t.id, uid: uid.into(), on });
        }
    }

    pub fn say(&mut self, phrase: &str) -> bool {
        let Some(id) = self.trade.as_ref().map(|t| t.id) else { return false };
        if self.said_at.is_some_and(|at| self.now - at < SAY) {
            return false;
        }
        self.said_at = Some(self.now);
        self.says.push(Say::Phrase { id, phrase: phrase.into() });
        true
    }

    pub fn close(&mut self) {
        if let Some(t) = &self.trade {
            self.says.push(Say::Close { id: t.id });
        }
    }

    /// The mouse moves, a key was pressed.
    pub fn awake(&mut self) {
        if self.awake_at.is_none_or(|at| self.now - at >= AWAKE) {
            self.awake_at = Some(self.now);
            self.says.push(Say::Awake);
        }
    }

    fn still(&mut self) {
        (self.offer_at, self.answer_at, self.waiting, self.flying) = (None, None, false, false);
    }

    fn stop(&mut self) {
        self.still();
        (self.again_at, self.backing) = (None, false);
    }
}
