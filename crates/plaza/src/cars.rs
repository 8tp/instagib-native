//! The cars people have parked and sell from: which stand where, the one whose window we have open, and
//! what was sold just now. What is bought or put on sale goes through the Market.

use std::collections::BTreeMap;

use crate::tables::tables;
use crate::wire::{Car, ForSale, Heard, Say, Sold, Who};

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Just now, not one that stood there when we came.
    Parked(usize),
    Left(Box<Car>),
    Sold(Box<Sold>),
    No(String),
}

/// An open window. None: its things are on their way.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub place: usize,
    pub things: Option<Vec<ForSale>>,
}

#[derive(Debug, Default)]
pub struct Cars {
    /// By the spot.
    pub cars: BTreeMap<usize, Car>,
    /// The spot of our own.
    pub mine: Option<usize>,
    pub look: Option<Look>,
    /// The three we picked, for the next time too.
    pub picks: Vec<String>,
    /// Counts up whenever a car comes, goes or shows something else.
    pub turn: u32,
    pub events: Vec<Event>,
    pub says: Vec<Say>,
    me: Who,
    /// The first list has come.
    there: bool,
}

impl Cars {
    pub fn enter(&mut self, me: &str) {
        self.leave_all();
        self.me = me.into();
    }

    /// Our own connection: its car is ours.
    pub fn know(&mut self, me: &str) {
        self.me = me.into();
        self.find_ours();
    }

    fn find_ours(&mut self) {
        self.mine = self.cars.values().find(|c| c.who == self.me).map(|c| c.place);
    }

    pub fn leave_all(&mut self) {
        self.cars.clear();
        (self.mine, self.look, self.there) = (None, None, false);
        self.turn += 1;
    }

    /// True: it was about this.
    pub fn hear(&mut self, heard: &Heard) -> bool {
        match heard {
            Heard::Cars { cars, gone } => self.hear_cars(cars, gone),
            Heard::CarList { place, things, .. } => {
                if let Some(look) = self.look.as_mut().filter(|l| l.place == *place) {
                    look.things = Some(things.clone());
                }
            }
            Heard::ParkNo { why, .. } => self.events.push(Event::No(why.clone())),
            Heard::Sold(sold) => self.events.push(Event::Sold(sold.clone())),
            _ => return false,
        }
        true
    }

    fn hear_cars(&mut self, fresh: &[Car], gone: &[usize]) {
        if !self.there {
            self.cars.clear();
        }
        let left = gone.iter().filter_map(|place| self.cars.remove(place)).map(|c| Event::Left(Box::new(c)));
        self.events.extend(left);
        for car in fresh {
            let old = self.cars.insert(car.place, car.clone());
            if self.there && old.is_none_or(|o| o.at != car.at) {
                self.events.push(Event::Parked(car.place));
            }
        }
        self.find_ours();
        if self.look.as_ref().is_some_and(|l| !self.cars.contains_key(&l.place)) {
            self.look = None;
        }
        self.there = true;
        self.turn += 1;
    }

    pub fn park(&mut self, place: usize) {
        self.says.push(Say::Park { place, show: self.picks.clone() });
    }

    pub fn drive_off(&mut self) {
        self.says.push(Say::Unpark);
    }

    /// Which three stand on it, in this order.
    pub fn show(&mut self, mut uids: Vec<String>) {
        uids.truncate(tables().cars.show);
        if self.mine.is_some() {
            self.says.push(Say::Show { show: uids.clone() });
        }
        self.picks = uids;
    }

    /// The window of the car on that spot. None: closed.
    pub fn open(&mut self, place: Option<usize>) {
        if place.is_some_and(|p| !self.cars.contains_key(&p)) || place == self.look.as_ref().map(|l| l.place) {
            return;
        }
        self.look = place.map(|place| Look { place, things: None });
        self.says.push(Say::CarLook { place });
    }
}
