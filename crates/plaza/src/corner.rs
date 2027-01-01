//! The corner with the machines: who sits where, whose light is on, the jackpots.

use std::collections::{BTreeMap, HashMap};

use ig_sim::{Aabb, Vec3};

use crate::tables::{Seat, tables};
use crate::view::{PI, clear_line, flat, raised};
use crate::wire::{Heard, Last, Say, Who, Win};

/// Seconds: until then the key does nothing more.
const ANSWER: f64 = 1.5;

#[derive(Clone, Debug, PartialEq)]
pub struct Taken {
    pub who: Who,
    /// A round is being played.
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Sit(usize),
    Up(usize),
    No(String),
    /// When the one who plays sees it.
    Win {
        win: Win,
        ours: bool,
    },
}

#[derive(Debug, Default)]
pub struct Corner {
    /// Otherwise the shutters are down.
    pub open: bool,
    /// By their number; only those that are taken.
    pub seats: BTreeMap<usize, Taken>,
    pub pots: HashMap<String, f64>,
    /// The last large wins, the newest first: the board at the gate.
    pub last: Vec<Last>,
    /// Counts up with `last`.
    pub turn: u32,
    /// The seat we are on.
    pub mine: Option<usize>,
    pub events: Vec<Event>,
    pub says: Vec<Say>,
    me: Who,
    asked_at: Option<f64>,
}

impl Corner {
    pub fn enter(&mut self, me: &str) {
        self.leave_all();
        self.me = me.into();
    }

    /// Our own connection: whoever sits under it is us.
    pub fn know(&mut self, me: &str) {
        self.me = me.into();
        self.settle();
    }

    /// Every game somebody sits at.
    pub fn games(&self) -> impl Iterator<Item = &'static str> {
        let seats = &tables().places.seats;
        self.seats.keys().filter_map(|i| seats.get(*i)).map(|s| s.game.as_str())
    }

    /// Out of the Drive-in, or into it once more. Nobody gets up by that, and no page opens.
    pub fn leave_all(&mut self) {
        (self.asked_at, self.mine) = (None, None);
        self.me.clear();
        self.shut();
        self.events.retain(|e| !matches!(e, Event::Sit(_) | Event::Up(_)));
    }

    /// The line is lost: the seat is not ours any more.
    pub fn cut(&mut self) {
        self.asked_at = None;
        if let Some(seat) = self.mine {
            self.seats.remove(&seat);
        }
        self.settle();
    }

    fn shut(&mut self) {
        self.open = false;
        self.seats.clear();
        self.pots.clear();
        self.last.clear();
        self.turn += 1;
    }

    /// True: it was about this.
    pub fn hear(&mut self, heard: &Heard) -> bool {
        let c = match heard {
            Heard::SitNo { why, .. } => {
                self.asked_at = None;
                self.events.push(Event::No(why.clone()));
                return true;
            }
            Heard::Corner(c) => c,
            _ => return false,
        };
        if c.open.is_none() && !self.open {
            // It is shut here: nothing gets out, whatever is on elsewhere.
            return true;
        }
        if let Some(open) = c.open {
            self.shut();
            self.open = open;
        }
        for s in c.seats.iter().flatten() {
            match &s.who {
                Some(who) => drop(self.seats.insert(s.seat, Taken { who: who.clone(), on: s.on })),
                None => drop(self.seats.remove(&s.seat)),
            }
        }
        if let Some(pots) = &c.pots {
            self.pots.extend(pots.iter().map(|(k, v)| (k.clone(), *v)));
        }
        if let Some(last) = &c.last {
            self.last.clone_from(last);
            self.turn += 1;
        }
        self.settle();
        let wins = c.wins.iter().flatten();
        let me = &self.me;
        self.events.extend(wins.map(|win| Event::Win { win: win.clone(), ours: win.who == *me }));
        true
    }

    /// Somebody has left: the server says so too, a moment later.
    pub fn lost(&mut self, id: &str) {
        if let Some(seat) = self.seat_of(id) {
            self.seats.remove(&seat);
            self.settle();
        }
    }

    pub fn seat_of(&self, id: &str) -> Option<usize> {
        self.seats.iter().find(|(_, s)| s.who == id).map(|(n, _)| *n)
    }

    fn settle(&mut self) {
        let mine = if self.me.is_empty() { None } else { self.seat_of(&self.me) };
        let was = std::mem::replace(&mut self.mine, mine);
        if was == mine {
            return;
        }
        self.events.extend(was.map(Event::Up));
        if let Some(seat) = mine {
            self.asked_at = None;
            self.events.push(Event::Sit(seat));
        }
    }

    pub fn sit(&mut self, seat: usize, now: f64) {
        if self.mine.is_none() && self.asked_at.is_none_or(|at| now - at >= ANSWER) {
            self.asked_at = Some(now);
            self.says.push(Say::Sit { seat });
        }
    }

    pub fn stand(&mut self) {
        if self.mine.is_some() {
            self.says.push(Say::Stand);
        }
    }

    /// The seat we mean: near, before us, free, and nothing between. `was`: the one of the frame before.
    pub fn before(&self, me: Vec3, yaw: f64, boxes: &[Aabb], was: Option<usize>) -> Option<usize> {
        if !self.open {
            return None;
        }
        let reach = tables().corner.reach - 0.1;
        let mut best = None;
        let mut least = f64::INFINITY;
        for (n, s) in tables().places.seats.iter().enumerate() {
            let far = flat(s.at, me);
            let same = was == Some(n);
            if far > reach || (s.at[1] - me[1]).abs() > 0.6 || self.seats.contains_key(&n) {
                continue;
            }
            if off_machine(me, yaw, s) > VIEW * if same { 1.3 } else { 1.0 } {
                continue;
            }
            let cost = far + off_machine(me, yaw, s) * 2.0 - if same { BETTER } else { 0.0 };
            if cost < least && clear_line(boxes, raised(me, 1.6), raised(s.at, 1.2)) {
                (least, best) = (cost, Some(n));
            }
        }
        best
    }
}

/// From a seat to its machine, which is what one looks at.
const AHEAD: f64 = 0.75;
/// Radians off the middle, from the side.
const VIEW: f64 = 0.75;
/// The one we mean already stays, until another is this much better.
const BETTER: f64 = 0.3;

fn off_machine(me: Vec3, yaw: f64, s: &Seat) -> f64 {
    let x = s.at[0] - s.yaw.sin() * AHEAD - me[0];
    let z = s.at[2] - s.yaw.cos() * AHEAD - me[2];
    let far = x.hypot(z);
    if far == 0.0 {
        return PI / 2.0;
    }
    ((-yaw.sin() * x - yaw.cos() * z) / far).clamp(-1.0, 1.0).acos()
}
