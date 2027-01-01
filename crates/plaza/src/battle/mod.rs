//! The case battle as we see it: the terms page with one other person, the show after it, and the shows
//! of everybody else in the lot. Who gets what is the server's word, all of it at once, before the first
//! case falls.

pub mod beats;
pub mod fair;
pub mod reel;
pub mod spin;
pub mod stand;

use std::collections::BTreeMap;

use crate::tables::tables;
use crate::talk::UNSURE;
use crate::wire::{BattleEnd, BattleNo, BattleShow, By, Heard, Say, Seen, Side, Terms, With};
use beats::known_at;
use fair::Agreed;

/// A little too early for the server: once more, this often, for the same terms only.
const AGAIN: f64 = 0.25;
const TRIES: u32 = 3;
const AWAKE: f64 = 20.0;
/// Rounds: more than the server will ever have, and few enough to be drawn.
pub const MOST: u32 = 32;

/// Our own show.
#[derive(Clone, Debug, PartialEq)]
pub struct Fight {
    pub show: BattleShow,
    pub with: With,
    /// We are the `a` of it.
    pub first: bool,
    /// What we said yes to, in our own words, to work it all out again with.
    pub agreed: Option<Agreed>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Open,
    /// The other one changed the terms, agreed, or took it back.
    TheirTerms,
    TheyAgree,
    TheyBack,
    No(BattleNo),
    End {
        end: BattleEnd,
        name: String,
    },
    Show,
    Jump,
    /// The things are in the Locker.
    Got,
    /// The show is closed.
    Over,
}

#[derive(Clone, Debug)]
struct Yes {
    id: i64,
    no: i64,
    tries: u32,
    agreed: Agreed,
}

#[derive(Debug, Default)]
pub struct Battle {
    pub terms: Option<Box<Terms>>,
    /// Our own show, until we close it.
    pub fight: Option<Box<Fight>>,
    /// Its things are in the Locker.
    pub got: bool,
    /// Milliseconds our show is ahead of everybody's, after a skip.
    pub jump: f64,
    /// All that go on in the lot, by number.
    pub seen: BTreeMap<i64, Seen>,
    pub events: Vec<Event>,
    pub says: Vec<Say>,
    now: f64,
    clock: f64,
    again_at: Option<f64>,
    yes: Option<Yes>,
    from: f64,
    awake_at: Option<f64>,
}

/// 128 bits nobody can foretell, as 32 letters. The standard library seeds its hashers from the system.
fn random() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    let part = || RandomState::new().build_hasher().finish();
    let text: String = (0..4).map(|_| format!("{:016x}", part())).collect();
    fair::hash_of(&text)[..32].into()
}

/// We are not there to hear how it ends. Once we had agreed, the other one may have, too, and it has begun.
fn over(terms: Terms, yes: Option<&Yes>) -> Event {
    let unsure = yes.is_some_and(|y| (y.id, y.no) == (terms.id, terms.no));
    let end = BattleEnd { id: terms.id, why: if unsure { UNSURE } else { "left" }.into(), by: By::You };
    Event::End { end, name: terms.with.name }
}

impl Battle {
    /// Once a frame and before anything is heard. Seconds of this machine, milliseconds of the server.
    pub fn step(&mut self, now: f64, clock: f64) {
        (self.now, self.clock) = (now, clock);
        if self.again_at.take_if(|at| now >= *at).is_some()
            && let Some(no) = self.yes.as_ref().map(|y| y.no)
        {
            self.send(no);
        }
    }

    /// The line is lost: nothing more is agreed to. What was drawn by then goes on by itself.
    pub fn cut(&mut self) {
        let terms = self.terms.take();
        self.again_at = None;
        let yes = self.yes.take();
        self.events.extend(terms.map(|t| over(*t, yes.as_ref())));
    }

    /// Out of the Drive-in, or into it once more.
    pub fn leave_all(&mut self) {
        let (terms, fight) = (self.terms.take(), self.fight.take());
        let (yes, mut events) = (self.yes.take(), std::mem::take(&mut self.events));
        events.extend(terms.map(|t| over(*t, yes.as_ref())));
        *self = Battle { now: self.now, clock: self.clock, events, ..Battle::default() };
        if fight.is_some() {
            self.events.push(Event::Over);
        }
    }

    /// True: it was about this.
    pub fn hear(&mut self, heard: &Heard) -> bool {
        match heard {
            Heard::Battle(terms) => self.hear_terms(terms),
            Heard::BattleNo(no) => {
                if self.terms.as_ref().is_some_and(|t| t.id == no.id) {
                    self.refused(no);
                }
            }
            Heard::BattleEnd(end) => {
                if let Some(terms) = self.terms.take_if(|t| t.id == end.id) {
                    self.again_at = None;
                    self.events.push(Event::End { end: end.clone(), name: terms.with.name });
                }
            }
            Heard::BattleShow(show) => {
                self.again_at = None;
                // Without it the page is gone: the things come all the same.
                if let Some(terms) = self.terms.take_if(|t| t.id == show.id) {
                    if !(1..=MOST).contains(&(show.rounds.len() as u32)) {
                        eprintln!("battle {}: {} rounds", show.battle, show.rounds.len());
                        return true;
                    }
                    let agreed = self.yes.take_if(|y| y.id == show.id).map(|y| y.agreed);
                    let Terms { with, first, .. } = *terms;
                    self.fight = Some(Box::new(Fight { show: (**show).clone(), with, first, agreed }));
                    (self.got, self.jump) = (false, 0.0);
                    self.events.push(Event::Show);
                }
            }
            Heard::BattleDone { id, .. } => {
                if self.fight.as_ref().is_some_and(|f| f.show.id == *id) {
                    self.got = true;
                    // The winner had seen enough.
                    self.finish();
                }
                self.events.push(Event::Got);
            }
            Heard::Battles { battles, gone } => {
                // Nothing could be shown of any other.
                let fits = |b: &&Seen| (1..=MOST).contains(&b.rounds) && b.drops.len() <= b.rounds as usize;
                for b in battles.iter().filter(fits) {
                    let b = self.moved(b);
                    self.seen.insert(b.id, b);
                }
                gone.iter().for_each(|id| drop(self.seen.remove(id)));
            }
            _ => return false,
        }
        true
    }

    /// The winner had seen enough: for whoever looks on, the last round is known now.
    fn moved(&self, b: &Seen) -> Seen {
        let mut b = b.clone();
        if b.won.is_none() {
            return b;
        }
        b.start_at = match self.seen.get(&b.id) {
            Some(was) if was.won.is_some() => was.start_at,
            _ => b.start_at.min(b.start_at + self.clock - known_at(b.start_at, b.rounds - 1)),
        };
        b
    }

    fn hear_terms(&mut self, new: &Terms) {
        let was = self.terms.as_ref().filter(|t| t.id == new.id).map(|t| (t.no, t.they));
        if was.is_some_and(|(no, _)| new.no < no) {
            return;
        }
        // The wait begins when we see the change, whatever the clocks say.
        if was.is_none_or(|(no, _)| new.no > no) {
            self.from = self.now + tables().battle.wait_ms / 1000.0;
        }
        self.terms = Some(Box::new(new.clone()));
        let Some((no, they)) = was else {
            (self.fight, self.got, self.jump) = (None, false, 0.0);
            return self.events.push(Event::Open);
        };
        if new.no > no {
            if new.by == Some(Side::They) {
                self.events.push(Event::TheirTerms);
            }
        } else if new.they != they {
            self.events.push(if new.they { Event::TheyAgree } else { Event::TheyBack });
        }
    }

    fn refused(&mut self, no: &BattleNo) {
        let Some(terms) = &self.terms else { return };
        match no.why.as_str() {
            "early" => {
                let same = |y: &&mut Yes| y.id == terms.id && y.no == terms.no && y.tries < TRIES;
                if let Some(yes) = self.yes.as_mut().filter(same) {
                    yes.tries += 1;
                    self.again_at = Some(self.now + AGAIN);
                }
            }
            // What stands is on its way.
            "old" | "too_fast" => {}
            _ => self.events.push(Event::No(no.clone())),
        }
    }

    // --- the terms

    /// How long until Agree counts, in seconds.
    pub fn until_agree(&self) -> f64 {
        (self.from - self.now).max(0.0)
    }

    pub fn change(&mut self, case: &str, rounds: u32) {
        if let Some(t) = self.terms.as_ref().filter(|t| t.case_id != case || t.rounds != rounds) {
            self.says.push(Say::BattleTerms { id: t.id, case_id: case.into(), rounds });
        }
    }

    /// `no`: of the terms it was held on. If they are others by now, nothing happens.
    pub fn agree(&mut self, no: i64) {
        let Some(t) = &self.terms else { return };
        if t.no != no || t.you || t.stopped.is_some() || self.now < self.from {
            return;
        }
        // One number for the same terms, however often we agree to them: the server may have drawn with the
        // first when we took it back.
        match self.yes.as_mut().filter(|y| (y.id, y.no) == (t.id, no)) {
            Some(yes) => yes.tries = 0,
            None => {
                let agreed = Agreed {
                    case_id: t.case_id.clone(),
                    rounds: t.rounds,
                    first: t.first,
                    hash: t.hash.clone(),
                    mine: random(),
                };
                self.yes = Some(Yes { id: t.id, no, tries: 0, agreed });
            }
        }
        self.send(no);
    }

    fn send(&mut self, no: i64) {
        let (Some(yes), Some(t)) = (&self.yes, self.terms.as_ref().filter(|t| t.no == no)) else { return };
        if yes.id == t.id {
            self.says.push(Say::BattleAgree { id: t.id, no, mine: yes.agreed.mine.clone() });
        }
    }

    pub fn back(&mut self) {
        if let Some(t) = self.terms.as_ref().filter(|t| t.you) {
            self.says.push(Say::BattleBack { id: t.id });
        }
    }

    pub fn close(&mut self) {
        if let Some(t) = &self.terms {
            self.says.push(Say::BattleClose { id: t.id });
        }
    }

    /// The mouse moves, a key was pressed.
    pub fn awake(&mut self) {
        if self.awake_at.is_none_or(|at| self.now - at >= AWAKE) {
            self.awake_at = Some(self.now);
            self.says.push(Say::Awake);
        }
    }

    // --- the show

    /// Of our own show, on the server's clock.
    pub fn time(&self) -> f64 {
        self.clock + self.jump
    }

    /// Enough seen: ours goes on where its last round is known. For everybody else it ends when the winner
    /// says so, which is the server's to know: the button is the same for both, so it gives nothing away.
    pub fn skip(&mut self) {
        if let Some(f) = &self.fight {
            self.says.push(Say::BattleSkip { id: f.show.id });
            self.finish();
        }
    }

    fn finish(&mut self) {
        let Some(show) = self.fight.as_ref().map(|f| &f.show) else { return };
        let left = known_at(show.start_at, show.rounds.len() as u32 - 1) - self.time();
        if left > 0.0 {
            self.jump += left;
            self.events.push(Event::Jump);
        }
    }

    /// The end was seen.
    pub fn leave(&mut self) {
        let Some(fight) = self.fight.take() else { return };
        if !self.got {
            self.says.push(Say::BattleSkip { id: fight.show.id });
        }
        self.events.push(Event::Over);
    }
}
