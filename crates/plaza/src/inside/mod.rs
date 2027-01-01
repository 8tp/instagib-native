//! Being there: everything the Drive-in knows while we are in it, and what follows from the news of its
//! parts for us and for the picture. The picture itself is made in [`frame`].

mod frame;
mod news;
mod over;
pub mod signs;
pub(crate) mod tags;

use std::collections::HashMap;

use aim_ui::input::Code;
use ig_shell::{Ask, Cx, Page};
use ig_sim::{Arena, Vec3};
use serde_json::Value;

use crate::battle::{Battle, stand};
use crate::cars::Cars;
use crate::corner::Corner;
use crate::folk::crowd::Crowd;
use crate::folk::greet::Greet;
use crate::guide::Guide;
use crate::here::Here;
use crate::lot::Lot;
use crate::pages::{State, data};
use crate::seam::{Left, Want};
use crate::tables::tables;
use crate::talk::Talk;
use crate::view::Shot;
use crate::view::car::CarView;
use crate::view::facing::Facing;
use crate::view::pair::Pair;
use crate::view::seat::{SeatView, Sitters};
use crate::view::shoulder::Shoulder;
use crate::wire::{Gate, Heard, Joined, Kind, Seen, Sold, Who, Win};
use signs::Signs;
use tags::Tags;

/// Asked at their car, somebody may be at the other end of the lot: nobody turns to anybody then.
const TOGETHER: f64 = 1.0;
/// The first of these that does nothing else asks for a trade, and of those for a battle.
const ASK: [(Code, char); 4] = [(Code::KeyE, 'E'), (Code::KeyX, 'X'), (Code::KeyT, 'T'), (Code::KeyG, 'G')];
const FIGHT: [(Code, char); 4] = [(Code::KeyB, 'B'), (Code::KeyG, 'G'), (Code::KeyT, 'T'), (Code::KeyX, 'X')];

/// Somebody else, as the game had them last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub feet: Vec3,
    pub yaw: f64,
    pub pitch: f64,
}

/// The place itself, once its map is there.
#[derive(Debug, Default)]
pub struct Ground {
    /// As it is now: with its shutters down if the hall is shut.
    pub lot: Lot,
    open: Lot,
    shut: Lot,
}

/// Seen by everybody near.
#[derive(Clone, Debug, PartialEq)]
pub enum Happened {
    /// `seller`: if they are here.
    Sold {
        sold: Box<Sold>,
        seller: Option<Who>,
    },
    Won {
        win: Win,
        ours: bool,
    },
}

#[derive(Debug)]
pub struct Inside {
    pub here: Here,
    pub talk: Talk,
    pub battle: Battle,
    pub cars: Cars,
    pub corner: Corner,
    pub guide: Guide,
    pub pages: State,

    /// Our own connection.
    pub me: Who,
    pub name: String,
    pub(crate) ground: Option<Ground>,
    /// The hall, as the map has it now. None: not looked yet.
    pub hall: Option<bool>,

    pub pair: Pair,
    pub seat_view: SeatView,
    pub car_view: CarView,
    pub shoulder: Shoulder,
    pub facing: Facing,
    pub sitters: Sitters,
    stands: stand::Stands,
    grounds: stand::Grounds,
    crowd: Crowd,
    greets: Vec<Greet>,
    /// For whoever shows what stands in the lot.
    pub happened: Vec<Happened>,
    /// What the show of our own battle sounds like: as on a page, and not from where it is.
    sounds: Vec<(&'static str, f32)>,

    /// The free seat and the spot of the market before us.
    pub seat_near: Option<usize>,
    pub spot_near: Option<usize>,
    pub signs: Signs,
    pub tags: Tags,
    /// Where everybody else is, and who has left in the middle of a battle.
    pub places: HashMap<Who, Place>,
    left: HashMap<Who, Left>,
    /// Where we stood when we were put on a seat.
    sat_from: Option<(Vec3, f64)>,
    /// Our feet, our turn and the picture of the frame before.
    feet: Vec3,
    yaw: f64,
    shot: Shot,
    /// The mouse turns us, and the picture's shape: as the game said it last.
    pub playing: bool,
    aspect: f64,
    /// A controller's button for it is down.
    pub grip: bool,
    wants: Vec<Want>,
    /// A car that came just now honks when it stands: when, its spot, and its time.
    honks: Vec<(f64, usize, f64)>,
    pub ask_key: (Code, char),
    pub fight_key: (Code, char),
}

impl Default for Inside {
    fn default() -> Inside {
        Inside {
            here: Here::default(),
            talk: Talk::default(),
            battle: Battle::default(),
            cars: Cars::default(),
            corner: Corner::default(),
            guide: Guide::default(),
            pages: State::default(),
            me: Who::new(),
            name: String::new(),
            ground: None,
            hall: None,
            pair: Pair::default(),
            seat_view: SeatView::default(),
            car_view: CarView::default(),
            shoulder: Shoulder::default(),
            facing: Facing::default(),
            sitters: Sitters::default(),
            stands: stand::Stands::default(),
            grounds: stand::Grounds::default(),
            crowd: Crowd::default(),
            greets: Vec::new(),
            happened: Vec::new(),
            sounds: Vec::new(),
            seat_near: None,
            spot_near: None,
            signs: Signs::default(),
            tags: Tags::default(),
            places: HashMap::new(),
            left: HashMap::new(),
            sat_from: None,
            feet: [0.0; 3],
            yaw: 0.0,
            shot: Shot::default(),
            playing: false,
            aspect: 1.6,
            grip: false,
            wants: Vec::new(),
            honks: Vec::new(),
            ask_key: ASK[0],
            fight_key: FIGHT[0],
        }
    }
}

impl Inside {
    /// We are in it.
    pub fn there(&self) -> bool {
        self.here.joined.is_some()
    }

    pub fn gate(&self) -> Gate {
        self.here.joined.as_ref().map_or_else(Gate::default, |j| j.gate.clone())
    }

    pub fn walls(&self) -> &Lot {
        static NONE: Lot = Lot::NONE;
        self.ground.as_ref().map_or(&NONE, |g| &g.lot)
    }

    /// The map of it is there. `me`: our connection.
    pub fn arrive(&mut self, arena: &Arena, me: &str) {
        let open = Lot::new(arena);
        let shut = open.with(&tables().places.casino.shutters);
        self.ground = Some(Ground { lot: open.clone(), open, shut });
        self.me = me.into();
        self.corner.know(me);
        self.cars.know(me);
        self.reset();
    }

    fn reset(&mut self) {
        (self.pair, self.seat_view, self.car_view) = (Pair::default(), SeatView::default(), CarView::default());
        (self.seat_near, self.spot_near, self.hall) = (None, None, None);
        self.facing.clear();
        self.shoulder.reset();
        self.places.clear();
        self.greets.clear();
        self.signs = Signs::default();
        self.crowd = Crowd::default();
        self.quiet();
    }

    /// What goes on in the lot is over.
    fn quiet(&mut self) {
        self.stands.clear();
        self.grounds.clear();
        self.left.clear();
        self.honks.clear();
        self.happened.clear();
        self.sounds.clear();
        self.sitters = Sitters::default();
    }

    /// The line has let us in.
    fn enter(&mut self, joined: Joined) {
        self.out();
        self.talk.requests = joined.requests;
        self.here.enter(joined);
        let me = self.me.clone();
        self.corner.enter(&me);
        self.cars.enter(&me);
    }

    /// The line is lost: whatever we did with somebody is over, and we get up. The lot stays as it was
    /// seen last, until we are back or have left.
    pub fn lost(&mut self) {
        self.car_view.swing.on = false;
        self.seat_view.swing.on = false;
        self.talk.cut();
        self.battle.cut();
        self.cars.look = None;
        self.corner.cut();
        self.guide.lead(None, 0.0);
        self.pair.over();
    }

    /// The server has let us go.
    fn out(&mut self) {
        self.car_view.swing.on = false;
        self.seat_view.swing.on = false;
        self.talk.leave_all();
        self.battle.leave_all();
        self.cars.leave_all();
        self.corner.leave_all();
        self.guide.lead(None, 0.0);
        self.here.leave();
        self.pair.over();
        self.quiet();
    }

    /// Out of it, map and all.
    pub fn leave(&mut self) {
        self.out();
        self.reset();
        self.ground = None;
        self.pages.leave();
    }

    /// Keys that do something else already.
    pub fn taken(&mut self, used: &[Code]) {
        let first = |of: &[(Code, char)], not: Option<Code>| {
            let free = |k: &&(Code, char)| !used.contains(&k.0) && Some(k.0) != not;
            of.iter().find(free).copied().unwrap_or(of[0])
        };
        self.ask_key = first(&ASK, None);
        self.fight_key = first(&FIGHT, Some(self.ask_key.0));
    }

    /// The pointer is for something of ours: no mouse turns us.
    pub fn points(&self) -> bool {
        self.talk.trade.is_some()
            || self.battle.terms.is_some()
            || self.battle.fight.is_some()
            || self.cars.look.is_some()
            || self.corner.mine.is_some()
    }

    /// We stand or sit, whatever is pressed.
    pub fn holds(&self) -> bool {
        self.pair.busy() || self.seat_view.swing.on || self.car_view.swing.on
    }

    /// Our own body is in a picture from beside us.
    pub fn posing(&self) -> bool {
        self.pair.active() || self.seat_view.swing.active() || self.car_view.swing.active()
    }

    /// Somebody wants to walk off while two still shake hands.
    pub fn walks(&mut self) {
        if self.pair.may_go() {
            self.pair.over();
        }
    }

    /// Over the shoulder, or back into our own eyes.
    pub fn switch(&mut self) -> bool {
        let may = self.ground.is_some() && !self.posing() && !self.points();
        if may {
            self.shoulder.on = !self.shoulder.on;
        }
        may
    }

    // --- for whoever shows what stands in the lot

    /// Where the two of a battle and their cases are.
    #[cfg_attr(not(feature = "world"), allow(dead_code))]
    pub(crate) fn ground_of(&mut self, b: &Seen) -> Option<stand::Ground> {
        let Inside { grounds, ground, .. } = self;
        grounds.of(b, &ground.as_ref()?.lot)
    }

    #[cfg_attr(not(feature = "world"), allow(dead_code))]
    pub(crate) fn name_of(&self, id: &str) -> Option<&str> {
        let name = if id == self.me { &self.name } else { &self.talk.people.get(id)?.name };
        Some(name.as_str()).filter(|n| !n.is_empty())
    }

    /// `at`: None as on a page, for what is our own.
    #[cfg_attr(not(feature = "world"), allow(dead_code))]
    pub(crate) fn sounds(&mut self, name: &'static str, at: Option<Vec3>, detail: f32) {
        match at {
            Some(at) => self.wants.push(Want::Cue { name, at, detail }),
            None => self.sounds.push((name, detail)),
        }
    }

    // --- what comes over the line

    pub fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        if kind == "joined" {
            let Some(hub) = message.get("hub").filter(|_| message["mode"] == tables().mode.as_str()) else { return };
            let sat = self.corner.mine.is_some();
            match serde::Deserialize::deserialize(hub) {
                Ok(joined) => self.enter(joined),
                Err(e) => return eprintln!("joined: {e}"),
            }
            if sat {
                // Nobody keeps a seat over that.
                cx.open(Page::Plaza);
            }
            // What was done while we were away, or in the moment the line was lost.
            return data::spent(cx.desk);
        }
        let Some(heard) = Heard::read(kind, message) else { return };
        if let Heard::Left { id } = &heard {
            // Whoever stands somewhere is missed by the next picture, which has to know who they were.
            if !self.places.contains_key(id) {
                self.talk.lost(id);
                self.corner.lost(id);
            }
            return;
        }
        self.talk.step(cx.now, cx.clock);
        self.battle.step(cx.now, cx.clock);
        let taken =
            self.talk.hear(&heard) || self.battle.hear(&heard) || self.corner.hear(&heard) || self.cars.hear(&heard);
        if !taken {
            self.here.hear(&heard);
        }
        self.news(cx);
        if let Heard::Out { .. } = heard {
            self.out();
            self.news(cx);
        }
    }

    /// Once a frame, whatever is shown.
    pub fn step(&mut self, cx: &mut Cx) {
        if self.name != cx.name {
            cx.name.clone_into(&mut self.name);
        }
        self.talk.step(cx.now, cx.clock);
        self.battle.step(cx.now, cx.clock);
        self.news(cx);
        let Inside { pages, talk, battle, cars, .. } = self;
        pages.step(cx, talk, battle, cars);
        self.news(cx);
        self.sounds.drain(..).for_each(|(name, detail)| cx.ask(Ask::Sound(name, detail)));
    }

    /// Everything that is to be said goes over the line.
    pub fn speak(&mut self, cx: &mut Cx) {
        let Inside { talk, battle, cars, corner, .. } = self;
        for says in [&mut talk.says, &mut battle.says, &mut cars.says, &mut corner.says] {
            for say in says.drain(..) {
                match serde_json::to_value(&say) {
                    Ok(message) => cx.ask(Ask::Say(message)),
                    Err(e) => eprintln!("{say:?}: {e}"),
                }
            }
        }
    }

    // --- keys, while the mouse is held

    /// For somebody, a seat or a spot; and for a battle.
    pub fn keys(&self) -> [Code; 2] {
        [self.ask_key.0, self.fight_key.0]
    }

    /// True: it was for us.
    pub fn key(&mut self, code: Code, cx: &mut Cx) -> bool {
        if !self.there() || self.points() {
            return false;
        }
        self.talk.awake();
        if code == self.ask_key.0 || code == self.fight_key.0 {
            let fights = code == self.fight_key.0;
            if let Some((id, false)) = self.facing.at.clone() {
                return self.ask(&id, if fights { Kind::Battle } else { Kind::Trade }, cx);
            }
            return !fights && self.use_place(cx);
        }
        let yes = match code {
            Code::Digit1 => true,
            Code::Digit2 => false,
            _ => return false,
        };
        let Some(id) = self.talk.asks.first().map(|a| a.id) else { return false };
        cx.sound(if yes { "uiConfirm" } else { "uiBack" });
        self.talk.answer(id, yes);
        self.speak(cx);
        true
    }

    fn ask(&mut self, id: &str, kind: Kind, cx: &mut Cx) -> bool {
        let Some(p) = self.talk.people.get(id).filter(|p| p.trades && !p.busy) else { return false };
        let fights = kind == Kind::Battle;
        if fights && (p.no_battles || !self.corner.open) || self.talk.asked.iter().any(|a| a.to == *id) {
            return fights;
        }
        cx.sound("uiClick");
        self.talk.ask(id, kind, None);
        self.speak(cx);
        true
    }

    /// The seat or the spot before us.
    fn use_place(&mut self, cx: &mut Cx) -> bool {
        if let Some(seat) = self.seat_near {
            cx.sound("uiClick");
            self.corner.sit(seat, cx.now);
        } else if let Some(spot) = self.spot_near {
            self.pages.at_spot(spot, &mut self.cars, cx);
        } else {
            return false;
        }
        self.news(cx);
        true
    }
}
