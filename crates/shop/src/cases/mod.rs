//! Opening cases: the case beside our robot, one button, then the item beside it. What there is,
//! what it costs, how many are waiting and what was in it are all the server's word: nothing is
//! shown before it said so. `src/screens/case/{Cases,CaseScreen}.tsx`.

use std::sync::Arc;

use ig_desk::Trouble;
use ig_items::{Instance, Quality};
use ig_shell::{Ask, Cx, Page};

use crate::counter::Counter;
use crate::locker::wear::Wear;
use crate::reason::{reason, unsure};
use crate::thing::Thing;
use crate::till::{Done, Order, Pay};
use crate::wire::CASES;

mod air;
mod card;
mod chances;
mod count;
mod crates;
mod deck;
mod eye;
mod hero;
mod page;
mod plan;
mod purse;
mod rack;
mod ring;
mod robot;
mod solid;
mod sparks;
mod spin;
mod spring;
mod stage;

use count::Count;
use deck::{Card, DECK, Kind, draw};
use plan::Got;
use purse::{Cases as Told, Purse};
use stage::{Said, Stage};

/// The kind opened last is there first.
const LAST: &str = "case";
/// The third in a row goes fast.
const FAST_FROM: u32 = 3;
/// At once, at most.
const MANY: u32 = 12;
/// Seconds that what came out of a case is looked at before a match may take the page away.
const LOOKED: f64 = 3.0;
/// So long we wait for the pictures of the ring, for that of the thing itself, and for twelve.
const PICTURES: (f64, f64, f64) = (1.6, 5.0, 4.0);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Wait,
    Busy,
    Shown,
    Shelf,
}

/// What we are doing with the server.
#[derive(Clone, Debug, PartialEq)]
enum At {
    /// It is to be sent, as soon as the till is free.
    Send(Pay),
    Sent,
    /// It was refused.
    Refused(Pay, Trouble),
    /// Everything is said, since then. It is shown once the pictures are there.
    Said(Option<f64>),
}

struct Opening {
    at: At,
    /// How many more after this one.
    left: u32,
    /// Its own show, and not the shelf.
    alone: bool,
    got: Vec<Instance>,
}

#[derive(Default)]
pub struct Cases {
    stage: Stage,
    told: Option<Arc<Told>>,
    purse: Purse,
    /// Which kind is up. Empty: nobody knows yet.
    id: String,
    wanted: Option<String>,
    phase: Phase,
    opening: Option<Opening>,
    deck: Vec<Card>,
    got: Vec<Instance>,
    count: Count,
    /// How many were opened alone, one after another.
    streak: u32,
    equipped: bool,
    wear: Wear,
    chances: bool,
    /// Since when the words are there, and since when the coins shake.
    words: Option<f64>,
    shake: Option<f64>,
    /// When the last picture was made.
    before: Option<f64>,
    say: Vec<Said>,
    here: bool,
}

fn what(i: &Instance) -> Option<Got> {
    Some(Got { card: ig_items::item(&i.def)?, anomalous: i.quality.contains(&Quality::Unusual) })
}

impl Cases {
    pub fn opened(&mut self, cx: &mut Cx, kind: Option<String>) {
        *self = Cases { here: true, wanted: kind, ..Cases::default() };
        cx.desk.refresh(CASES);
    }

    /// Another page is shown. What is at the server stays there: it lands in the locker.
    pub fn left(&mut self) {
        if self.here {
            *self = Cases::default();
        }
    }

    /// Something is being opened, or is there to be looked at for a moment.
    pub fn holds(&self) -> bool {
        let seen = self.words.zip(self.before).is_none_or(|(since, now)| now - since > LOOKED);
        self.here && (self.opening.is_some() || self.phase == Phase::Busy || self.stage.busy() || !seen)
    }

    fn kind(&self) -> Option<&Kind> {
        self.told.as_ref()?.cases.iter().find(|k| k.id == self.id)
    }

    /// What is known now. An answer is the trouble that keeps us from it.
    fn look(&mut self, cx: &mut Cx) -> Option<Trouble> {
        let seen = cx.desk.get::<Told>(CASES);
        let new = match (&seen.now, &self.told) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
            (now, _) => now.is_some(),
        };
        // While something is opened we count ourselves, from answer to answer.
        if new && self.opening.is_none() && !seen.busy {
            self.told = seen.now;
            self.purse = self.told.as_deref().map(Purse::of).unwrap_or_default();
        }
        let Some(told) = &self.told else { return seen.trouble };
        if self.kind().is_none() {
            let last: Option<String> = cx.keep.read(LAST);
            let has = |id: &String| told.cases.iter().any(|k| k.id == *id);
            let first = told.cases.first().map(|k| k.id.clone());
            if let Some(id) = self.wanted.take().filter(has).or(last.filter(has)).or(first) {
                self.up(id);
            }
        }
        None
    }

    /// Another kind: it falls in where the last one stood.
    fn up(&mut self, id: String) {
        self.id = id;
        (self.phase, self.words, self.equipped) = (Phase::Wait, None, false);
        self.got.clear();
        self.deal();
        self.stage.bring(&self.id, false);
    }

    /// Another ring, before anything is opened: it cannot depend on what will be in it.
    fn deal(&mut self) {
        let kind = self.told.as_ref().and_then(|t| t.cases.iter().find(|k| k.id == self.id));
        if let Some(kind) = kind {
            self.deck = draw(kind, DECK, &mut self.stage.dice);
        }
    }

    // --- with the server

    fn open(&mut self, cx: &mut Cx, all: bool) {
        let Some(kind) = self.kind().filter(|_| self.opening.is_none() && self.phase != Phase::Busy) else { return };
        let (pay, cost) = (self.purse.pays(kind), u64::from(kind.cost));
        let left = if all { self.purse.waiting(kind).min(MANY).saturating_sub(1) } else { 0 };
        if self.stage.busy() {
            // The last one is still being put in its place: that ends here.
            self.stage.skip(&mut Vec::new());
            self.deal();
        }
        let again = self.phase != Phase::Wait;
        cx.keep.write(LAST, &self.id);
        (self.phase, self.words, self.equipped) = (Phase::Busy, None, false);
        self.count.hold();
        self.opening = Some(Opening { at: At::Send(pay), left, alone: !all, got: Vec::new() });
        if all {
            return;
        }
        if again {
            self.stage.bring(&self.id, false);
        }
        let (costs, short) = (pay == Pay::Credits, self.purse.coins < cost);
        if costs && !short && !cx.calm {
            // The coins fly; the number waits for the server.
            self.stage.pay(cost, self.count.at);
        } else if !again && !(costs && short) {
            self.stage.knock(&mut self.say);
        }
    }

    /// From the till. False: it was not ours.
    pub fn done(&mut self, done: &Done) -> bool {
        let Order::Open { pay, .. } = &done.order else { return false };
        let cost = self.kind().map_or(0, |k| k.cost);
        let Some(o) = self.opening.as_mut().filter(|o| o.at == At::Sent) else { return false };
        match &done.result {
            Ok(r) => {
                if *pay == Pay::Credits {
                    self.count.spend(cost.into());
                }
                self.purse.coins = r.credits.unwrap_or(self.purse.coins);
                self.purse.rolls = r.free_rolls.unwrap_or(self.purse.rolls);
                self.purse.daily &= *pay != Pay::Daily;
                o.got.extend(r.item.clone());
                // Never more than what is free: the next one is asked for only while there is one.
                o.at = match (o.left.checked_sub(1), self.purse.rolls > 0) {
                    (Some(left), true) => {
                        o.left = left;
                        At::Send(Pay::Roll)
                    }
                    _ => At::Said(None),
                };
            }
            Err(t) => o.at = At::Refused(*pay, t.clone()),
        }
        true
    }

    /// Once a frame. `seen`: this picture is there, or never will be.
    fn work(&mut self, cx: &mut Cx, counter: &mut Counter, mut seen: impl FnMut(Card) -> bool) {
        let Some(o) = &mut self.opening else { return };
        match o.at.clone() {
            At::Send(pay) => {
                if counter.till.send(cx.desk, Order::Open { case: self.id.clone(), pay }) {
                    o.at = At::Sent;
                } else if let (None, Some(t)) = (&counter.inv, counter.trouble.clone()) {
                    self.over(cx, &t);
                }
            }
            At::Sent => {}
            At::Refused(pay, t) => {
                // The page may know less than the server: then what there is, is asked for again.
                let less = matches!(t.error.as_str(), "daily_used" | "no_rolls");
                let now = cx.desk.get::<Told>(CASES);
                let asked = self.told.as_ref().zip(now.now.as_ref()).is_some_and(|(a, b)| !Arc::ptr_eq(a, b));
                if less && !asked && now.trouble.is_none() {
                    if !now.busy {
                        cx.desk.refresh(CASES);
                    }
                    return;
                }
                let kind = self.kind().filter(|_| less).cloned();
                let next = kind.and_then(|k| self.purse.instead(now.now.as_deref(), &k, pay, &t.error));
                self.told = now.now.or(self.told.take());
                match (next, &mut self.opening) {
                    (Some(next), Some(o)) => o.at = At::Send(next),
                    _ => self.over(cx, &t),
                }
            }
            At::Said(since) => {
                let Some(since) = since else { return o.at = At::Said(Some(cx.now)) };
                let waited = cx.now - since;
                let got: Vec<Got> = o.got.iter().filter_map(what).collect();
                // Every one is asked about, or its picture would not be fetched.
                let mine = got.iter().filter(|g| !seen(g.card)).count() == 0;
                let deck = self.deck.iter().filter(|c| !seen(c)).count() == 0;
                let (ring, own, many) = PICTURES;
                let ready = if o.alone {
                    (mine || waited > own) && (deck || waited > ring) && self.stage.ready()
                } else {
                    (mine && deck) || waited > many
                };
                if ready && !self.stage.sparks.paying() {
                    self.begin(got);
                }
            }
        }
    }

    /// It was refused, and there is nothing else to try.
    fn over(&mut self, cx: &mut Cx, t: &Trouble) {
        let Some(mut o) = self.opening.take() else { return };
        // Nobody knows whether it was opened, and another press would open another one.
        let words = if unsure(t) { "No answer. If it was opened, it is in your locker".into() } else { reason(t) };
        cx.ask(Ask::Tell(words));
        cx.sound("coinNo");
        self.shake = Some(cx.now);
        if o.got.is_empty() {
            self.phase = Phase::Wait;
            self.count.free();
            self.stage.sparks.clear();
            return;
        }
        // Some of them were opened: those are shown.
        o.at = At::Said(None);
        self.opening = Some(o);
    }

    fn begin(&mut self, got: Vec<Got>) {
        let Some(o) = self.opening.take() else { return };
        self.got = o.got;
        let deck = self.deck.clone();
        match (o.alone, got.first()) {
            (_, None) => {
                // Nobody knows this thing: it is in the locker all the same.
                (self.phase, self.words) = (Phase::Wait, None);
                self.count.free();
            }
            (true, Some(one)) => {
                self.streak += 1;
                self.stage.open(*one, deck, self.streak >= FAST_FROM);
            }
            (false, _) => self.stage.open_all(got, deck),
        }
    }

    // --- what came of it

    /// What was seen and heard on the street.
    fn told(&mut self, cx: &mut Cx) {
        for one in std::mem::take(&mut self.say) {
            match one {
                Said::Sound(name, detail) => cx.sound_of(name, detail),
                Said::Words => {
                    self.phase = Phase::Shown;
                    self.words = Some(cx.now);
                }
                Said::Done => {
                    self.phase = if self.stage.shelved() { Phase::Shelf } else { Phase::Shown };
                    self.count.free();
                    self.deal();
                }
            }
        }
    }

    fn equip(&mut self, cx: &mut Cx) {
        let Some(item) = self.got.first().filter(|_| !self.equipped) else { return };
        self.wear.put(cx.desk, &Thing::copy(item), Some(&item.uid));
        self.equipped = true;
    }

    pub fn step(&mut self, cx: &mut Cx) {
        let Some(answer) = self.wear.step(cx.desk) else { return };
        match answer {
            Ok(()) => cx.ask(Ask::Loadout),
            Err(t) if t.error == "guest" || t.status == 401 => cx.open(Page::Account),
            Err(_) => {
                self.equipped = false;
                crate::counter::refuse(cx, "Could not equip it");
            }
        }
    }
}
