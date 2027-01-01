//! What of the pages is up, and what the news of the Drive-in does to them: `screens/plaza/Plaza.tsx`,
//! `Seat.tsx`, `Cars.tsx`.

use std::sync::LazyLock;

use aim_ui::prelude::*;
use ig_items::Loadout;
use ig_shell::kit::What;
use ig_shell::{Ask, Cx};
use serde::Deserialize;

use super::data::{self, Card};
use super::trade::Who;
use super::{booth, meet, people, show, terms, trade, traded};
use crate::battle::{self, Battle};
use crate::cars::Cars;
use crate::corner::Corner;
use crate::guide::Guide;
use crate::here::Here;
use crate::inside::signs::Signs;
use crate::tables::tables;
use crate::talk::{self, Said, Talk};
use crate::wire::Asks;
use crate::words;

/// Seconds a phrase stands over a head.
const SAYS: f64 = 3.2;
/// Seconds after the longest show by which its things are surely handed out.
const HANDED_OUT: f64 = 10.0;

/// Seconds after which a battle that begins now is over, whatever is heard of it.
fn longest_battle() -> f64 {
    let t = &tables().battle;
    let rounds = t.rounds.iter().max().map_or(0, |n| n.saturating_sub(1));
    (t.first_ms + f64::from(rounds) * t.round_ms + t.last_ms) / 1000.0 + HANDED_OUT
}

/// Somebody would like something: what came with it, and how long there was when it came.
#[derive(Debug)]
struct Asker {
    id: i64,
    card: Option<Card>,
    all: f64,
}

#[derive(Debug, Default)]
pub struct State {
    trade: Option<trade::Window>,
    terms: Option<terms::Window>,
    show: Option<show::Window>,
    booth: Option<booth::Window>,
    /// What a window at a car has sent, once that is closed.
    sent: Option<booth::Sent>,
    traded: Option<traded::Traded>,
    asker: Option<Asker>,
    /// Which phrase of each was seen first when.
    said: [Option<(u32, f64)>; 2],
    side: meet::Side,
    /// A car is just driving off there, until then.
    off: Vec<(usize, f64)>,
    /// A battle may be on whose end nobody will tell us: then the Locker is looked through once more.
    later: Option<f64>,
    pub list: people::List,
}

/// Everything else the pages look at and touch.
pub struct Around<'a> {
    pub talk: &'a mut Talk,
    pub battle: &'a mut Battle,
    pub cars: &'a mut Cars,
    pub corner: &'a Corner,
    pub guide: &'a mut Guide,
    pub here: &'a Here,
    pub signs: Signs,
    /// Whom we look at, and the seat and the spot before us.
    pub facing: Option<&'a str>,
    pub seat: Option<usize>,
    pub spot: Option<usize>,
    /// Where our hands and theirs will be when it is done, in parts of the picture.
    pub hands: Option<[[f64; 2]; 2]>,
    pub me: &'a str,
    /// Nobody writes, and the mouse turns us.
    pub playing: bool,
    pub keys: [char; 2],
    /// Nothing holds a button down but the mouse, if that.
    pub ends: bool,
}

fn bare() -> &'static Loadout {
    static BARE: LazyLock<Loadout> = LazyLock::new(Loadout::default);
    &BARE
}

fn game_name(id: &str) -> &str {
    #[derive(Deserialize)]
    struct Game {
        id: String,
        name: String,
    }
    #[derive(Deserialize)]
    struct Part {
        games: Vec<Game>,
    }
    static ALL: LazyLock<Vec<Game>> =
        LazyLock::new(|| ig_items::all().part::<Part>("casino").map(|p| p.games).unwrap_or_default());
    ALL.iter().find(|g| g.id == id).map_or(id, |g| &g.name)
}

impl State {
    pub fn leave(&mut self) {
        let sent = self.booth.take().and_then(|w| w.sent).or(self.sent.take());
        *self = State { sent, ..State::default() };
    }

    /// Something is up that is about us and one other.
    fn busy(talk: &Talk, battle: &Battle) -> bool {
        talk.trade.is_some() || battle.terms.is_some() || battle.fight.is_some()
    }

    // --- news

    pub fn talked(&mut self, e: &talk::Event, talk: &Talk, guide: &Guide, cx: &mut Cx) {
        use talk::Event;
        let no = |cx: &mut Cx, line: String| {
            cx.ask(Ask::Tell(line));
            cx.sound("uiError");
        };
        match e {
            Event::Ask(_) | Event::Locked => cx.sound("modalOpen"),
            Event::Open => {
                cx.sound("modalOpen");
                self.traded = None;
                self.said = [None; 2];
                // What the two have may be another thing than the last time we looked.
                data::look_again(cx.desk, None);
                if let Some(t) = &talk.trade {
                    data::look_again(cx.desk, Some(&t.with.name));
                }
            }
            Event::AskNo(n) if n.why == "far" && guide.to.as_ref() == Some(&n.to) => {}
            Event::AskNo(n) => {
                let name = talk.people.get(&n.to).map_or("They", |p| p.name.as_str());
                let left = n.until.map_or(0.0, |u| talk.until(u));
                no(cx, words::ask_no(n, name, left));
            }
            Event::AskEnd { why, name, ours: true } if why == "no" => cx.ask(Ask::Tell(format!("{name}: no thanks"))),
            Event::AskEnd { why, name, ours: true } if why == "late" => {
                cx.ask(Ask::Tell(format!("{name} didn’t answer")));
            }
            Event::AskEnd { .. } | Event::Said(_) => {}
            Event::Theirs(what) => {
                if let Some(w) = &mut self.trade {
                    w.theirs(*what, cx);
                }
            }
            Event::No(n) => {
                let name = talk.trade.as_ref().map_or("", |t| t.with.name.as_str());
                no(cx, words::trade_no(n, name));
                if n.why == "item_unavailable" {
                    let they = n.whose == Some(crate::wire::Side::They);
                    data::look_again(cx.desk, they.then_some(name));
                }
            }
            Event::End { end, trade } if end.why == "done" => {
                let things = [&end.gave, &end.got].into_iter().flatten().flat_map(|g| &g.items);
                data::moved(cx.desk, things.map(|i| i.uid.as_str()));
                data::look_again(cx.desk, Some(&trade.with.name));
                self.traded = Some(traded::Traded::new(cx.now, end.gave.as_ref(), end.got.as_ref()));
                cx.ask(Ask::Tell(format!("Traded with {}", trade.with.name)));
                cx.sound("purchase");
            }
            Event::End { end, trade } => {
                if end.why == talk::UNSURE {
                    let things = trade.you.items.iter().chain(&trade.they.items);
                    data::moved(cx.desk, things.map(|i| i.uid.as_str()));
                }
                cx.ask(Ask::Tell(words::ended(end, &trade.with.name)));
            }
        }
    }

    pub fn battled(&mut self, e: &battle::Event, battle: &Battle, cx: &mut Cx) {
        use battle::Event;
        match e {
            Event::Open => {
                cx.sound("modalOpen");
                self.traded = None;
            }
            Event::No(no) => {
                let name = battle.terms.as_ref().map_or("", |t| t.with.name.as_str());
                cx.ask(Ask::Tell(words::battle_no(no, name)));
                cx.sound("uiError");
            }
            Event::End { end, name } => {
                if end.why == talk::UNSURE {
                    data::spent(cx.desk);
                    self.later = Some(cx.now + longest_battle());
                }
                cx.ask(Ask::Tell(words::battle_ended(end, name)));
            }
            Event::Show => {
                data::spent(cx.desk);
                self.later = Some(cx.now + longest_battle());
            }
            Event::Got => {
                data::spent(cx.desk);
                self.later = None;
            }
            Event::TheirTerms | Event::TheyAgree | Event::TheyBack => {
                if let Some(w) = &mut self.terms {
                    w.theirs(e, cx);
                }
            }
            Event::Jump | Event::Over => {}
        }
    }

    /// A car has left its spot.
    pub fn left(&mut self, place: usize, now: f64) {
        self.off.push((place, now + tables().cars.off_ms / 1000.0));
    }

    /// The key at a spot of the market.
    pub fn at_spot(&mut self, spot: usize, cars: &mut Cars, cx: &mut Cx) {
        if self.off.iter().any(|(p, _)| *p == spot) {
            return;
        }
        if cars.cars.contains_key(&spot) {
            cars.open(Some(spot));
        } else {
            cx.sound("uiClick");
            cars.park(spot);
        }
    }

    // --- each frame

    /// Which windows there are now. Whatever page is shown: a battle goes on without us looking.
    pub fn step(&mut self, cx: &mut Cx, talk: &mut Talk, battle: &mut Battle, cars: &Cars) {
        self.off.retain(|(_, until)| cx.now < *until);
        if self.later.take_if(|at| cx.now >= *at).is_some() {
            data::spent(cx.desk);
        }
        if self.traded.as_ref().is_some_and(|t| t.over(cx.now)) {
            self.traded = None;
        }
        keep(&mut self.trade, talk.trade.as_ref().map(|t| t.id), |w| w.id, |id| trade::Window::new(id, cx.now));
        keep(&mut self.terms, battle.terms.as_ref().map(|t| t.id), |w| w.id, |id| terms::Window::new(id, cx.now));
        let fight = battle.fight.as_ref().map(|f| f.show.battle);
        keep(&mut self.show, fight, |w| w.id, |id| show::Window::new(id, cx.now, battle));
        let look = cars.look.as_ref().map(|l| l.place);
        if self.booth.as_ref().map(|w| w.place) != look {
            // What is on its way goes on without the window, and into the next one: a thing with a new price
            // is taken off first, and has to go up again whatever is shown by then.
            let sent = self.booth.take().and_then(|w| w.sent).or(self.sent.take());
            match look {
                Some(place) => {
                    self.booth = Some(booth::Window::new(place, cx.now, sent));
                    data::look_again(cx.desk, None);
                }
                None => self.sent = sent,
            }
        }
        match &mut self.booth {
            Some(w) => w.answers(cx),
            None => _ = booth::answers(&mut self.sent, cx),
        }
        if self.show.as_mut().is_some_and(|w| w.step(cx, battle)) {
            battle.leave();
        }
        let first = talk.asks.first();
        if self.asker.as_ref().map(|a| a.id) != first.map(|a| a.id) {
            self.asker = first.map(|a| self.asks(a, talk));
        }
    }

    fn asks(&self, a: &Asks, talk: &Talk) -> Asker {
        Asker { id: a.id, card: Card::of(a.from.card.as_ref()), all: talk.until(a.until) }
    }

    /// The Drive-in's own page: everything there lies over the world.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx, a: Around) {
        let Around { talk, battle, cars, signs, guide, .. } = a;
        let busy = State::busy(talk, battle);
        let [ask, fight] = a.keys;
        if let Some(id) = a.facing.filter(|_| !busy && self.traded.is_none() && cars.look.is_none()) {
            let fight = a.corner.open.then_some(fight);
            meet::near(ui, cx, talk, meet::Near { id, place: signs.near, ask, fight });
        }
        if a.playing && !busy {
            self.way(ui, talk, guide, cx.now);
        }
        if let (false, Some(first), Some(asker)) = (busy, talk.asks.first(), &self.asker) {
            meet::asked(ui, cx, talk, first, asker.card.as_ref(), asker.all);
        }
        self.places(ui, &a.playing, (cars, a.corner), (signs, a.seat, a.spot), ask);

        let with = talk.trade.as_ref().map(|t| &t.with);
        let with = with.or(battle.terms.as_ref().map(|t| &t.with));
        let with = with.or(battle.fight.as_ref().map(|f| &f.with)).cloned();
        let ours = data::ours(cx.desk);
        let worn = talk.people.get(a.me).and_then(|p| p.looks.clone());
        let worn = worn.or_else(|| ours.map(|i| i.looks.clone())).unwrap_or_default();
        let name = cx.name.to_owned();
        let us = Who { name: &name, looks: &worn };
        if let Some(with) = with {
            let looks = talk.people.get(&with.id).and_then(|p| p.looks.clone()).unwrap_or_default();
            let them = Who { name: &with.name, looks: &looks };
            if let Some(w) = &mut self.trade {
                bubbles(ui, talk, &mut self.said, signs, cx.now);
                w.view(ui, cx, talk, (us, them), a.ends);
            }
            if let Some(w) = &mut self.terms {
                w.view(ui, cx, battle, (us, them), a.ends);
            }
            if let Some(w) = &mut self.show {
                w.view(ui, cx, battle, &signs, us);
            }
        }
        if let (Some(w), Some(look)) = (&mut self.booth, cars.look.as_ref()) {
            let owner = cars.cars.get(&look.place).map(|c| c.who.clone());
            let owner = owner.and_then(|id| talk.people.get(&id)).cloned();
            let them = Who {
                name: owner.as_ref().map_or("They", |p| &p.name),
                looks: owner.as_ref().and_then(|p| p.looks.as_ref()).unwrap_or(bare()),
            };
            let gate = a.here.joined.as_ref().map(|j| j.gate.clone()).unwrap_or_default();
            w.view(ui, cx, (cars, talk), (us, &gate), them);
        }
        if let Some(t) = &self.traded {
            let window = ui.window();
            let on = |p: [f64; 2]| Some([p[0] as f32 * window.x, p[1] as f32 * window.y]);
            t.view(ui, cx.now, a.hands.map_or([None; 2], |h| h.map(on)), &name);
        }
    }

    /// The chip that leads to somebody. Once they have left, or are asked, it is done.
    fn way(&mut self, ui: &mut Ui, talk: &Talk, guide: &mut Guide, now: f64) {
        let Some(to) = guide.to.clone() else { return };
        let person = talk.people.get(&to).filter(|_| !talk.asked.iter().any(|a| a.to == to));
        let Some(p) = person else { return guide.lead(None, now) };
        if let Some(way) = guide.way {
            meet::way(ui, &p.name, p.looks.as_ref().unwrap_or(bare()), way, &mut self.side);
        }
    }

    /// The keys at a machine and at a spot of the market.
    fn places(
        &mut self,
        ui: &mut Ui,
        playing: &bool,
        (cars, corner): (&Cars, &Corner),
        (signs, seat, spot): (Signs, Option<usize>, Option<usize>),
        key: char,
    ) {
        let window = ui.window();
        if corner.mine.is_some() {
            let at = vec2(window.x / 2.0, window.y - 86.0);
            return meet::prompt(ui, Id::global("get-up"), at, What::No, key, "Get up");
        }
        if !*playing || cars.look.is_some() {
            return;
        }
        if let Some((n, seat)) = seat.and_then(|n| Some((n, tables().places.seats.get(n)?))) {
            let at = meet::at(ui, signs.seat, (0.5, 0.58));
            meet::prompt(ui, Id::global(("seat", n)), at, meet::ASK, key, game_name(&seat.game));
        }
        if let Some(n) = spot.filter(|n| !self.off.iter().any(|(p, _)| p == n)) {
            let word = match () {
                () if cars.mine == Some(n) => "Your car",
                () if cars.cars.contains_key(&n) => "Look",
                () => "Park",
            };
            let at = vec2(window.x / 2.0, 0.66 * window.y);
            meet::prompt(ui, Id::global(("spot", n, word)), at, meet::ASK, key, word);
        }
    }
}

/// The window of whatever is on now: a fresh one if it is another.
fn keep<W, I: PartialEq>(window: &mut Option<W>, now: Option<I>, of: impl Fn(&W) -> I, new: impl FnOnce(I) -> W) {
    if window.as_ref().map(of) != now {
        *window = now.map(new);
    }
}

/// Over the two heads: that they are ready, or what they said last.
fn bubbles(ui: &mut Ui, talk: &Talk, seen: &mut [Option<(u32, f64)>; 2], signs: Signs, now: f64) {
    let Some(t) = talk.trade.as_ref().filter(|t| !t.locked) else { return };
    let sides = [(t.you.ready, (0.309, 0.126)), (t.they.ready, (0.714, 0.15))];
    for (i, (ready, or)) in sides.into_iter().enumerate() {
        let at = meet::at(ui, signs.heads[i], or);
        if ready {
            meet::bubble(ui, Id::global(("is-ready", i)), at, "", true);
            continue;
        }
        let Some(Said { n, phrase }) = &talk.said[i] else { continue };
        if seen[i].is_none_or(|(old, _)| old != *n) {
            seen[i] = Some((*n, now));
        }
        let fresh = seen[i].is_some_and(|(_, since)| now - since < SAYS);
        if let Some(p) = tables().phrases.iter().find(|p| fresh && p.id == *phrase) {
            ui.wake_at(now + SAYS);
            meet::bubble(ui, Id::global(("says", i, n)), at, &p.text, false);
        }
    }
}
