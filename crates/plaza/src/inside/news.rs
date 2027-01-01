//! What follows from the news of a trade, a battle, the cars and the corner.

use ig_shell::{Ask, Cx, Page};
use ig_sim::Vec3;

use super::{Happened, Inside, TOGETHER};
use crate::pages::data;
use crate::seam::Want;
use crate::tables::tables;
use crate::view::car::CarView;
use crate::view::{len, minus};
use crate::wire::Shown;
use crate::{battle, cars, corner, talk, words};

impl Inside {
    /// What has happened since the last time: for the picture, for the pages, and as a sound.
    pub(super) fn news(&mut self, cx: &mut Cx) {
        for e in std::mem::take(&mut self.talk.events) {
            self.talked(&e);
            self.pages.talked(&e, &self.talk, &self.guide, cx);
        }
        for e in std::mem::take(&mut self.battle.events) {
            self.battled(&e);
            self.pages.battled(&e, &self.battle, cx);
        }
        for e in std::mem::take(&mut self.cars.events) {
            self.parked(&e, cx);
        }
        for e in std::mem::take(&mut self.corner.events) {
            self.sat(&e, cx);
        }
        self.look_at_car();
        self.speak(cx);
    }

    fn talked(&mut self, e: &talk::Event) {
        match e {
            talk::Event::Open => {
                let id = self.talk.trade.as_ref().map(|t| t.with.id.clone());
                id.into_iter().for_each(|id| self.face(&id));
            }
            talk::Event::End { end, .. } if end.why == "done" => {
                let Inside { pair, ground, .. } = self;
                pair.shake(ground.as_ref().map_or(&[], |g| &g.lot.boxes));
            }
            talk::Event::End { .. } => self.pair.over(),
            _ => {}
        }
    }

    fn battled(&mut self, e: &battle::Event) {
        match e {
            battle::Event::Open => {
                let id = self.battle.terms.as_ref().map(|t| t.with.id.clone());
                id.into_iter().for_each(|id| self.face(&id));
            }
            battle::Event::End { .. } | battle::Event::Over => self.pair.over(),
            _ => {}
        }
    }

    /// We and somebody else turn to each other.
    fn face(&mut self, id: &str) {
        self.car_view = CarView::default();
        self.cars.open(None);
        self.wants.push(Want::Still);
        let ask = &tables().ask;
        let them = self.places.get(id).copied();
        if them.is_some_and(|t| len(minus(t.feet, self.feet)) > ask.reach + ask.slack + TOGETHER) {
            return;
        }
        self.pair.begin(id, [self.yaw, them.map_or(0.0, |t| t.yaw)]);
    }

    fn parked(&mut self, e: &cars::Event, cx: &mut Cx) {
        let (place, car) = match e {
            cars::Event::No(why) => {
                cx.ask(Ask::Tell(words::park_no(why, &self.gate())));
                cx.sound("uiError");
                return;
            }
            cars::Event::Parked(place) => (*place, self.cars.cars.get(place).cloned()),
            cars::Event::Left(car) => (car.place, Some((**car).clone())),
            cars::Event::Sold(sold) => (sold.place, None),
        };
        let Some(at) = spot(place) else { return };
        if let cars::Event::Sold(sold) = e {
            self.wants.push(Want::Cue { name: "carSold", at, detail: 0.0 });
            let seller = self.cars.cars.get(&place).map(|c| c.who.clone());
            let seller = seller.or_else(|| sold.got.map(|_| self.me.clone()));
            self.happened.push(Happened::Sold { sold: sold.clone(), seller });
            if sold.got.is_some() {
                // One of ours: it is not in the bag any more, and the coins are there.
                data::moved(cx.desk, std::iter::once(sold.thing.item.uid.as_str()));
            }
            return;
        }
        let Some(car) = car else { return };
        let detail = number_of(&car.car);
        let parked = matches!(e, cars::Event::Parked(_));
        if !parked {
            self.pages.left(place, cx.now);
        }
        if parked {
            self.honks.push((cx.now + tables().cars.in_ms / 1000.0, place, car.at));
        }
        self.wants.push(Want::Cue { name: if parked { "carIn" } else { "carOff" }, at, detail });
    }

    /// What one hears of a car that has just come to stand.
    pub(super) fn honk(&mut self, now: f64) {
        let Inside { honks, cars, wants, .. } = self;
        honks.retain(|(due, place, since)| {
            if now < *due {
                return true;
            }
            let car = cars.cars.get(place).filter(|c| c.at == *since);
            if let (Some(car), Some(at)) = (car, spot(*place)) {
                wants.push(Want::Cue { name: "carHonk", at, detail: number_of(&car.car) });
            }
            false
        });
    }

    /// The window at a car opens and closes, and the picture with it.
    fn look_at_car(&mut self) {
        let open = self.cars.look.as_ref().map(|l| l.place);
        if self.car_view.swing.on == open.is_some() {
            return;
        }
        match open {
            Some(place) => {
                self.wants.push(Want::Still);
                self.car_view.start(place);
            }
            None => self.car_view.swing.on = false,
        }
    }

    fn sat(&mut self, e: &corner::Event, cx: &mut Cx) {
        let seat = |n: usize| tables().places.seats.get(n);
        match e {
            corner::Event::No(why) => {
                cx.ask(Ask::Tell(words::sit_no(why, &self.gate())));
                cx.sound("uiError");
            }
            // With the hall shut there are no machines, and nobody wins at them.
            corner::Event::Win { .. } if self.hall == Some(false) => {}
            corner::Event::Win { win, ours } => {
                self.sitters.won(&win.who, win.what);
                if let Some(seat) = seat(win.seat).filter(|_| !ours) {
                    self.wants.push(Want::Won { what: win.what, game: &seat.game, at: seat.at });
                }
                if !ours && win.what == Shown::Jackpot {
                    cx.ask(Ask::Tell(words::won_big(win)));
                }
                self.happened.push(Happened::Won { win: win.clone(), ours: *ours });
            }
            corner::Event::Up(_) => {
                self.seat_view.swing.on = false;
                cx.open(Page::Plaza);
            }
            corner::Event::Sit(n) => {
                let Some(seat) = seat(*n).filter(|_| self.hall != Some(false)) else { return self.corner.stand() };
                self.sat_from = Some((self.feet, self.yaw));
                let Inside { seat_view, shot, ground, .. } = self;
                seat_view.start(seat, shot, ground.as_ref().map_or(&[], |g| &g.lot.boxes));
                self.wants.push(Want::Still);
                self.wants.push(Want::Stand { feet: seat.at, yaw: seat.yaw });
                cx.open(Page::Machine);
            }
        }
    }
}

/// Where one hears a car from.
fn spot(place: usize) -> Option<Vec3> {
    tables().places.stalls.get(place).map(|s| [s.at[0], 1.0, s.at[2]])
}

/// Which car, for its sound.
fn number_of(car: &str) -> f32 {
    tables().garage.iter().position(|c| c.id == car).unwrap_or(0) as f32
}
