//! The twelve spots of the market: a car on each, its signs, and the light under it. Whoever parked just now
//! rolls in, whoever goes drives off, and only then the spot shows what is next. Only at the nearest one the
//! things are there themselves. `hub/booths.ts`.

use std::rc::Rc;

use ig_items::Slot;
use ig_render::plaza::{Car, Files, Small, Town};
use ig_render::{Mat4, Paint, joined};

use super::boards::{self, Booth, booths_of};
use super::paper::Paper;
use super::space::{Eye, V3, light, long, sized, turned};
use super::things::Things;
use super::{Dresser, NONE};
use crate::inside::Inside;
use crate::pages::known::skin_hex;
use crate::tables::tables;

/// Metres: the things themselves from here, and until there.
const NEAR: [f32; 2] = [6.0, 8.0];
/// A car with all its parts.
const CLOSE: [f32; 2] = [13.0, 15.0];
/// How much farther away counts what one doesn't look at.
const BEHIND: f32 = 6.0;
/// That much nearer a booth has to be to take another's place, and seconds between two of them.
const SLACK: f32 = 1.5;
const REST: f32 = 0.4;
/// Seconds between two looks at which are near, and at who wears what.
const LOOK: f32 = 0.1;
const NEWS: f32 = 0.5;
const POP: f32 = 0.3;
/// From where it rolls in, and how far one sees it drive.
const ROLL: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    In,
    Off,
    Pop,
}

impl How {
    fn lasts(self) -> f32 {
        let c = &tables().cars;
        match self {
            How::In => c.in_ms as f32 / 1000.0,
            How::Off => c.off_ms as f32 / 1000.0,
            How::Pop => POP,
        }
    }

    /// How far off it is, and how large, this part of the way through.
    fn at(self, u: f32) -> [f32; 2] {
        match self {
            How::Off => [u * u, ((1.0 - u) * 6.0).min(1.0)],
            How::In => [(1.0 - u).powi(3), (u * 6.0).min(1.0)],
            How::Pop => [0.0, u],
        }
    }
}

struct Spot {
    at: Mat4,
    /// Where one looks for how near it is: at its things.
    eye: V3,
    now: Option<Rc<Booth>>,
    /// What it shows once its car has gone.
    after: Option<Rc<Booth>>,
    moves: Option<(How, f32)>,
    close: bool,
    /// Of the car there is now.
    kind: u8,
    paint: Paint,
    glow: Option<V3>,
}

impl Spot {
    fn show(&mut self, i: usize, b: Rc<Booth>, clock: f64, files: &Files, paper: &mut Paper) {
        let all = ig_render::all();
        let new = b.who.is_some() && self.now.as_ref().is_none_or(|was| was.who != b.who);
        self.kind = files.car(&b.car).or_else(|| files.car(&tables().first_car)).unwrap_or(0);
        let dye = b.looks.get(Slot::Dye).and_then(|d| ig_render::people().paint(&d.id));
        self.paint = dye.copied().unwrap_or_else(|| Paint::plain(light(&b.plain)));
        self.glow = b.looks.get(Slot::Beam).and_then(|l| all.rail(&l.id)).map(|r| r.glow);
        boards::put(paper, i, &b);
        let sec = (clock - b.at) / 1000.0;
        if new && sec < f64::from(How::In.lasts()) {
            self.moves = Some((How::In, sec.max(0.0) as f32));
        }
        self.now = Some(b);
    }

    /// Where its car is just now.
    fn car(&self) -> Mat4 {
        let Some((how, sec)) = self.moves else { return self.at };
        let [away, size] = how.at((sec / how.lasts()).min(1.0));
        joined(&self.at, &sized([0.0, 0.0, -ROLL * away], [size.max(0.001); 3]))
    }
}

pub struct Market {
    spots: Vec<Spot>,
    turns: [u32; 2],
    news: f32,
    look: f32,
    rest: f32,
    things: Option<(usize, Things)>,
    /// The light under a car.
    under: u8,
}

impl Market {
    pub fn new(files: &Files) -> Market {
        let spot = |s: &crate::tables::Stand| Spot {
            at: turned([s.x as f32, 0.0, s.z as f32], if s.nose == 1.0 { std::f32::consts::PI } else { 0.0 }, 1.0),
            eye: [s.x as f32, 1.4, (s.z - s.nose * 1.7) as f32],
            now: None,
            after: None,
            moves: None,
            close: false,
            kind: 0,
            paint: Paint::plain([1.0; 3]),
            glow: None,
        };
        Market {
            spots: tables().market.spots.iter().map(spot).collect(),
            turns: [NONE; 2],
            news: 0.0,
            look: 0.0,
            rest: 0.0,
            things: None,
            under: files.small("underglow").unwrap_or(0),
        }
    }

    /// All twelve, whenever there may be something new; only what changed is drawn anew.
    fn set(&mut self, inside: &Inside, clock: f64, files: &Files, paper: &mut Paper) {
        let owner = |who: &str| {
            let (name, looks) = match inside.talk.people.get(who) {
                Some(p) => (p.name.clone(), p.looks.clone().unwrap_or_default()),
                None => return None,
            };
            let plain = skin_hex(&name, &ig_items::Loadout::default()).to_owned();
            Some((name, plain, looks))
        };
        for (i, next) in booths_of(&inside.cars, &inside.here, owner).into_iter().enumerate() {
            let Some(spot) = self.spots.get_mut(i) else { return };
            if matches!(spot.moves, Some((How::Off, _))) {
                spot.after = Some(Rc::new(next));
                continue;
            }
            let was = spot.now.as_deref();
            if was.is_some_and(|was| was.same(&next)) {
                continue;
            }
            if self.things.as_ref().is_some_and(|(at, _)| *at == i) {
                self.things = None;
            }
            if was.is_some_and(|was| was.who.is_some() && was.who != next.who) {
                spot.after = Some(Rc::new(next));
                spot.moves = Some((How::Off, 0.0));
            } else {
                spot.show(i, Rc::new(next), clock, files, paper);
            }
        }
    }

    fn roll(&mut self, dt: f32, files: &Files, paper: &mut Paper) {
        for (i, spot) in self.spots.iter_mut().enumerate() {
            let Some((how, sec)) = &mut spot.moves else { continue };
            *sec += dt;
            if *sec < how.lasts() {
                continue;
            }
            spot.moves = None;
            if let Some(next) = spot.after.take() {
                let how = if next.who.is_some() { How::In } else { How::Pop };
                spot.show(i, next, f64::INFINITY, files, paper);
                spot.moves = Some((how, 0.0));
            }
        }
    }

    /// Which cars have all their parts, and which booth its things.
    fn near(&mut self, eye: &Eye, fine: bool, files: &Files, dress: Dresser) {
        let mut away: Vec<(usize, f32, f32)> = Vec::with_capacity(self.spots.len());
        for (i, s) in self.spots.iter_mut().enumerate() {
            let d: V3 = std::array::from_fn(|k| s.eye[k] - eye.at[k]);
            let far = long(d);
            let ahead = d[0] * eye.ahead[0] + d[1] * eye.ahead[1] + d[2] * eye.ahead[2];
            s.close = far < CLOSE[usize::from(s.close)];
            away.push((i, far, far + if ahead < far * 0.4 { BEHIND } else { 0.0 }));
        }
        let at = |i: usize| away.iter().find(|a| a.0 == i);
        if self.things.as_ref().and_then(|(i, _)| at(*i)).is_some_and(|a| a.1 > NEAR[1]) {
            self.things = None;
        }
        // On a slow machine they stay pictures.
        let first = away.iter().min_by(|a, b| a.2.total_cmp(&b.2)).filter(|_| fine && self.rest <= 0.0);
        let Some(&(i, far, by)) = first else { return };
        let last = self.things.as_ref().map(|(i, _)| *i);
        if far >= NEAR[0] || last == Some(i) || last.and_then(at).is_some_and(|l| l.2 <= by + SLACK) {
            return;
        }
        let spot = &self.spots[i];
        if let Some(booth) = spot.now.as_ref().filter(|b| spot.moves.is_none() && !b.show.is_empty()) {
            self.things = Some((i, Things::new(booth, &spot.at, files, dress)));
            self.rest = REST;
        }
    }

    #[expect(clippy::too_many_arguments, reason = "a place where everything meets")]
    pub fn step(
        &mut self,
        inside: &Inside,
        eye: &Eye,
        (dt, clock, fine, calm): (f32, f64, bool, bool),
        files: &Files,
        dress: Dresser,
        paper: &mut Paper,
        town: &mut Town,
    ) {
        let turns = [inside.cars.turn, inside.here.turn];
        self.news -= dt;
        if self.news <= 0.0 || self.turns != turns {
            (self.news, self.turns) = (NEWS, turns);
            self.set(inside, clock, files, paper);
        }
        self.roll(dt, files, paper);
        self.rest -= dt;
        self.look -= dt;
        if self.look <= 0.0 {
            self.look = LOOK;
            self.near(eye, fine, files, dress);
        }
        match &mut self.things {
            Some((_, things)) => things.step(dt, calm, files, town),
            None => town.statues.clear(),
        }
        for (i, spot) in self.spots.iter().enumerate() {
            let Some(booth) = &spot.now else { continue };
            let at = spot.car();
            town.cars.push(Car { kind: spot.kind, at, near: spot.close && fine, paint: spot.paint });
            let real = self.things.as_ref().filter(|(at, _)| *at == i).map(|(_, t)| t);
            boards::hang(&mut town.flats, i, booth, &at, |n| real.is_none_or(|t| !t.real(n)));
            if let Some(color) = spot.glow {
                let at = joined(&at, &sized([0.0, 0.05, 0.0], [1.0; 3]));
                town.small.push(Small { shape: self.under, at, color, light: true });
            }
        }
    }
}
