//! Every controller that is plugged in, and the one that was used last: `src/pad/read.ts` and
//! `src/pad/layer.ts` of the web game. It lives on the game thread; [`Controllers::hear`] comes first in
//! every frame, and what the frame is for, a match or a page, asks for the rest.

use serde_json::Value;

use crate::gyro::{Laid, Motion};
use crate::hands::{Did, Hands, Play, Stand, Step};
use crate::holds::{Rest, pressed};
use crate::kind::{Family, Kind, Make};
use crate::menu::{Menu, Said as Move};
use crate::reader::{Heard, Order, Pace, Reader, Said};
use crate::rumble::{Feel, Rumble};
use crate::setup::{Button, Setup, Symbols};
use crate::signs::{self, Now};

/// Further than this a stick was pushed, and not only trembles.
const PUSHED: f64 = 0.4;
/// Counts the mouse has to go; vibration on the same table is less. And seconds after which it begins anew.
const NUDGE: f64 = 8.0;
const NUDGE_ANEW: f64 = 0.3;
/// Nanoseconds of a frame in which a match goes on: what was held for longer than that while nothing was
/// drawn turns nobody further either.
const LONGEST: u64 = 100_000_000;
/// Seconds words stay.
const SAYS: f64 = 2.6;

/// One that is plugged in.
struct One {
    id: u32,
    make: Make,
    /// As they come, the rest not taken off.
    sticks: [[f64; 2]; 2],
    pulls: [f64; 2],
    down: u32,
    rest: [Rest; 2],
    far: f64,
    /// Where its triggers fire.
    point: f64,
    /// Each sensor is off in its own way.
    motion: Motion,
}

impl One {
    fn new(id: u32, make: Make, point: f64) -> One {
        let rest = [Rest::within(make.rests_within()); 2];
        let (sticks, pulls, motion) = ([[0.0; 2]; 2], [0.0; 2], Motion::default());
        One { id, make, sticks, pulls, down: 0, rest, far: 0.0, point, motion }
    }

    fn stick(&self, i: usize) -> [f64; 2] {
        [self.sticks[i][0] - self.rest[i].at[0], self.sticks[i][1] - self.rest[i].at[1]]
    }

    fn pushed(&self) -> f64 {
        let far = |i: usize| self.stick(i)[0].hypot(self.stick(i)[1]);
        far(0).max(far(1))
    }
}

/// How the one in use stands, for whoever draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// The left stick and the right one, to the right and down, where they rest taken off …
    pub sticks: [[f64; 2]; 2],
    /// … which is here.
    pub rest: [[f64; 2]; 2],
    /// How far the triggers are pulled, 0 to 1.
    pub pulls: [f64; 2],
    /// A bit for each button.
    pub down: u32,
}

/// What the game has to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The one somebody played with was pulled out: to the pause menu, and nothing is held any more.
    Gone,
    /// It is back, or another one, and something was pressed on it: on with the match. That press does
    /// nothing else.
    Again,
}

/// What a frame is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum For {
    /// Somebody plays: no page is open, nobody writes, and the window is in front.
    Play,
    #[default]
    Menus,
    /// Another window is in front.
    Nothing,
}

#[derive(Default)]
pub struct Controllers {
    reader: Option<Reader>,
    all: Vec<One>,
    using: Option<u32>,
    /// It was the last thing touched.
    on: bool,
    what: For,
    /// What is kept in the settings, and what it means for the one in use.
    saved: Value,
    setup: Setup,
    kind: Option<Kind>,
    /// What happened on the one in use since the last frame.
    steps: Vec<Step>,
    frame: (u64, u64),
    hands: Hands,
    menu: Menu,
    rumble: Rumble,
    /// Seconds, as of this frame.
    now: f64,
    sensors: Option<u32>,
    had: bool,
    /// It went away while they played: the first press of whatever comes next goes on.
    lost: bool,
    nudged: (f64, f64),
    /// The next button goes to whoever asked for it, up to that second.
    asks: Option<f64>,
    asked: Option<Button>,
    news: Option<News>,
    said: Option<(&'static str, f64)>,
}

impl Controllers {
    /// Starts to listen, on a thread of its own. Until then, and where SDL does not start, there is never
    /// one.
    pub fn listen(&mut self) {
        if self.reader.is_none() {
            self.reader = Reader::start();
        }
    }

    /// What the settings keep about controllers. Again whenever they have changed.
    pub fn set(&mut self, saved: &Value) {
        if *saved != self.saved {
            self.saved = saved.clone();
            self.read_setup();
        }
    }

    fn read_setup(&mut self) {
        self.setup = Setup::of(&self.saved, self.kind());
        // Left from another one: it could not be turned off here, and it takes the aim assist away.
        if self.make().is_some_and(|m| !m.gyro) {
            self.setup.gyro = false;
        }
        for one in &mut self.all {
            one.point = Setup::of(&self.saved, one.make.kind).trigger;
        }
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    /// Whose setup that is: the one in the hands, or the last one there was.
    pub fn kind(&self) -> Kind {
        self.kind.unwrap_or_else(|| Setup::last(&self.saved))
    }

    /// The first thing in a frame. `now` is on the clock of `aim_rt`. `what`: what the frame is for.
    pub fn hear(&mut self, now: u64, what: For) {
        let from = if self.frame.1 == 0 { now } else { self.frame.1.max(now.saturating_sub(LONGEST)) };
        self.frame = (from, now);
        self.now = now as f64 / 1e9;
        let dt = now.saturating_sub(from) as f64 / 1e9;
        self.steps.clear();
        self.menu.said.clear();
        self.asks = self.asks.filter(|until| self.now < *until && what == For::Menus);
        if what != self.what {
            if self.what == For::Play {
                self.hands.sleep();
            }
            self.menu.sleep();
            self.what = what;
        }
        let Some(mut reader) = self.reader.take() else { return };
        let mut used = false;
        while let Some(heard) = reader.next() {
            used |= self.take_in(heard);
        }
        for one in &mut self.all {
            for i in 0..2 {
                one.rest[i].see(one.sticks[i], dt);
            }
        }
        // Whoever uses it in another window does not mean us.
        if used && self.what != For::Nothing {
            self.touched();
        }
        self.away();
        self.follow(&mut reader);
        self.reader = Some(reader);
        if self.what == For::Menus && self.on {
            let stand = self.stand();
            self.menu.step(stand, &self.steps, self.family(), dt);
        }
        signs::set(self.signs());
    }

    /// True: somebody pressed something on it, or pushed a stick.
    fn take_in(&mut self, heard: Heard) -> bool {
        let Heard { at, pad, what } = heard;
        let place = self.all.iter().position(|o| o.id == pad);
        let i = match (what, place) {
            (Said::Here(make), None) => {
                self.all.push(One::new(pad, make, Setup::of(&self.saved, make.kind).trigger));
                return false;
            }
            (Said::Here(make), Some(i)) => {
                let one = &mut self.all[i];
                if one.make != make {
                    (one.make, one.point) = (make, Setup::of(&self.saved, make.kind).trigger);
                    one.rest = [Rest::within(make.rests_within()); 2];
                }
                if self.using == Some(pad) {
                    self.use_this(pad);
                }
                return false;
            }
            (Said::Gone, Some(i)) => {
                self.all.remove(i);
                if self.using == Some(pad) {
                    self.using = None;
                    self.steps.clear();
                }
                return false;
            }
            (_, None) => return false,
            (_, Some(i)) => i,
        };
        let one = &mut self.all[i];
        let point = one.point;
        let was = one.down;
        let mut stick = false;
        match what {
            Said::Button(button, true) => one.down |= button.bit(),
            Said::Button(button, false) => one.down &= !button.bit(),
            Said::Axis(n @ 0..4, v) => {
                one.sticks[usize::from(n) / 2][usize::from(n) % 2] = f64::from(v);
                stick = n >= 2;
            }
            Said::Axis(n, v) => one.pull(usize::from(n) - 4, f64::from(v), point),
            Said::All { down, axes } => {
                let axes = axes.map(f64::from);
                one.sticks = [[axes[0], axes[1]], [axes[2], axes[3]]];
                one.down = down | one.down & (Button::Lt.bit() | Button::Rt.bit());
                one.pull(0, axes[4], point);
                one.pull(1, axes[5], point);
                stick = true;
            }
            Said::Turned { .. } | Said::Here(_) | Said::Gone => {}
        }
        let (news, gone) = (one.down & !was, was & !one.down);
        let far = one.pushed();
        let used = news != 0 || (far > PUSHED && one.far <= PUSHED);
        one.far = far;
        if (used || self.using.is_none()) && self.using != Some(pad) {
            // What was held on the other one is let go.
            self.steps.clear();
            self.hands.sleep();
            self.use_this(pad);
        }
        if self.using != Some(pad) {
            return used;
        }
        if let Said::Turned { gyro, accel, dt } = what {
            let turned = self.all[i].motion.see(gyro.map(f64::from), accel.map(f64::from), f64::from(dt));
            self.steps.push(Step { at, what: Did::Turned(turned) });
        }
        if stick {
            self.steps.push(Step { at, what: Did::Stick(self.all[i].stick(1)) });
        }
        for button in Button::ALL {
            if gone & button.bit() != 0 {
                self.steps.push(Step { at, what: Did::Release(button) });
            } else if news & button.bit() != 0 {
                self.steps.push(Step { at, what: Did::Press(button) });
            }
        }
        used
    }

    fn use_this(&mut self, pad: u32) {
        self.using = Some(pad);
        self.kind = self.make().map(|m| m.kind);
        self.read_setup();
    }

    /// Something was pressed or pushed: it is what they have in their hands.
    fn touched(&mut self) {
        let news = !std::mem::replace(&mut self.on, true);
        if news {
            self.said = None;
        }
        if std::mem::take(&mut self.lost) {
            self.news = Some(News::Again);
            self.menu.sleep();
        } else if news && self.what == For::Menus && self.asks.is_none() {
            self.menu.wake(self.stand());
        }
        if self.asks.is_some()
            && let Some(button) = self.steps.iter().find_map(|s| match s.what {
                Did::Press(button) => Some(button),
                _ => None,
            })
        {
            (self.asks, self.asked) = (None, Some(button));
            self.menu.sleep();
        }
    }

    /// Plugged out, or in again.
    fn away(&mut self) {
        if self.using.is_none()
            && let Some(other) = self.all.first().map(|o| o.id)
            && self.had
        {
            // Another one is still there. What was held on this one is let go.
            self.hands.sleep();
            self.use_this(other);
        }
        let here = self.using.is_some() || !self.all.is_empty();
        if here == std::mem::replace(&mut self.had, here) {
            return;
        }
        if here {
            if self.lost {
                self.say("Press a button", f64::INFINITY);
            }
        } else if self.on {
            self.lost = self.what == For::Play;
            self.say("Controller disconnected", if self.lost { f64::INFINITY } else { SAYS });
            self.news = self.lost.then_some(News::Gone);
            self.on = false;
            self.hands.sleep();
            self.menu.sleep();
        }
    }

    /// The reader goes as fast as it has to, and the sensor sends while somebody aims with it.
    fn follow(&mut self, reader: &mut Reader) {
        reader.pace(match self.what {
            For::Play if self.on => Pace::Play,
            For::Menus if self.on => Pace::Menus,
            _ => Pace::Beside,
        });
        let wants = self.using.filter(|_| self.setup.gyro && self.what != For::Nothing);
        if wants != self.sensors {
            if let Some(old) = self.sensors {
                reader.order(Order::Sensors(old, false));
            }
            if let Some(new) = wants {
                reader.order(Order::Sensors(new, true));
            }
            self.sensors = wants;
        }
    }

    fn stand(&self) -> Stand {
        let one = self.one();
        let stick = |i: usize| one.map_or([0.0; 2], |o| o.stick(i));
        Stand { left: stick(0), right: stick(1), down: one.map_or(0, |o| o.down) }
    }

    fn one(&self) -> Option<&One> {
        let using = self.using?;
        self.all.iter().find(|o| o.id == using)
    }

    fn say(&mut self, words: &'static str, seconds: f64) {
        self.said = Some((words, self.now + seconds));
    }

    // --- what the game asks

    /// The one in use, whether it was the last thing touched or not.
    pub fn make(&self) -> Option<Make> {
        self.one().map(|o| o.make)
    }

    /// It was the last thing touched: the signs are its buttons, and nobody has to hold the mouse.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Whose signs are shown.
    pub fn family(&self) -> Family {
        match self.setup.symbols {
            Symbols::Auto => self.make().map_or(Family::Xbox, |m| m.family),
            Symbols::Xbox => Family::Xbox,
            Symbols::PlayStation => Family::PlayStation,
            Symbols::Nintendo => Family::Nintendo,
        }
    }

    pub fn reading(&self) -> Option<Reading> {
        self.one().map(|o| Reading {
            sticks: [o.stick(0), o.stick(1)],
            rest: o.rest.map(|r| r.at),
            pulls: o.pulls,
            down: o.down,
        })
    }

    pub fn news(&mut self) -> Option<News> {
        self.news.take()
    }

    /// Words for the player, and whether they stand big in the middle of a match.
    pub fn words(&self) -> Option<(&'static str, bool)> {
        self.said.filter(|s| self.now < s.1).map(|s| (s.0, self.lost))
    }

    /// The mouse went so many counts. True: it takes over, and the pointer is back.
    pub fn mouse(&mut self, counts: f64) -> bool {
        if !self.on {
            return false;
        }
        if self.now - self.nudged.1 > NUDGE_ANEW {
            self.nudged.0 = 0.0;
        }
        self.nudged = (self.nudged.0 + counts.abs(), self.now);
        self.nudged.0 >= NUDGE && self.other()
    }

    /// A key or a click takes over at once, and the wheel.
    pub fn other(&mut self) -> bool {
        if std::mem::take(&mut self.lost) {
            self.said = None;
        }
        self.nudged.0 = 0.0;
        let was = std::mem::take(&mut self.on);
        if was {
            self.menu.sleep();
            self.hands.sleep();
            signs::set(self.signs());
        }
        was
    }

    /// The next button that goes down within `seconds` is told ([`Controllers::asked`]) and does nothing else.
    /// None: never mind.
    pub fn ask(&mut self, seconds: Option<f64>) {
        (self.asks, self.asked) = (seconds.map(|s| self.now + s), None);
    }

    pub fn asks(&self) -> bool {
        self.asks.is_some()
    }

    pub fn asked(&mut self) -> Option<Button> {
        self.asked.take()
    }

    /// In a match, right before the frame's look goes out. While it is not in use it holds nothing.
    pub fn play(&mut self, game: &mut dyn Play) {
        if !self.on || self.what != For::Play {
            game.let_go();
            return game.walk([0.0; 2]);
        }
        let (stand, shown) = (self.stand(), signs::shown());
        self.hands.play(&self.setup, &self.steps, stand, shown, self.frame, game);
    }

    /// The same on the page where it is tried out, with a pair of hands of its own.
    pub fn try_out(&self, hands: &mut Hands, game: &mut dyn Play) {
        if self.asks.is_some() || self.using.is_none() {
            return;
        }
        hands.play(&self.setup, &self.steps, self.stand(), signs::Shown::default(), self.frame, game);
    }

    /// What it does to a page in this frame, in its order.
    pub fn moves(&mut self) -> std::vec::Drain<'_, Move> {
        if self.asks.is_some() {
            self.menu.said.clear();
        }
        self.menu.said.drain(..)
    }

    /// The left stick is busy on this page: only the cross goes on, and the right one scrolls nothing.
    pub fn sticks_are_busy(&mut self, left: bool, right: bool) {
        self.menu.busy = [left, right];
    }

    /// Somebody writes: X takes a letter away, Y is the space, and Menu is "done".
    pub fn typing(&mut self, on: bool) {
        if self.menu.typing != on {
            self.menu.typing = on;
            signs::set(self.signs());
        }
    }

    /// The mouse, a door or a new spawn turned the view: until the next upload nothing is said about the
    /// stick.
    pub fn turned_otherwise(&mut self) {
        self.hands.turned_otherwise();
    }

    /// Where the stick was since the last upload. None while something else may have turned the view.
    pub fn took(&mut self) -> Option<crate::Sample> {
        self.hands.took()
    }

    pub fn helped(&self) -> f64 {
        self.hands.helped()
    }

    pub fn feel(&mut self, what: Feel, much: f32) {
        if !self.on || !self.setup.rumble {
            return;
        }
        if let (Some(pad), Some(shake)) = (self.using, self.rumble.feel(what, much, self.now))
            && let Some(reader) = &mut self.reader
        {
            reader.order(Order::Shake(pad, shake));
        }
    }

    /// Lay it down for a second, and what it says then is nothing.
    pub fn calibrate(&mut self) {
        let using = self.using;
        if let Some(one) = self.all.iter_mut().find(|o| Some(o.id) == using) {
            one.motion.calibrate();
        }
    }

    pub fn laid(&self) -> Laid {
        self.one().map_or(Laid::No, |o| o.motion.laid)
    }

    fn signs(&self) -> Now {
        Now {
            on: self.on,
            family: self.family(),
            model: self.make().map(|m| m.model).unwrap_or_default(),
            binds: self.setup.binds,
            plays: self.what == For::Play,
            typing: self.menu.typing,
        }
    }
}

impl One {
    fn pull(&mut self, side: usize, v: f64, point: f64) {
        let bit = [Button::Lt, Button::Rt][side].bit();
        self.pulls[side] = v.clamp(0.0, 1.0);
        if pressed(v, self.down & bit != 0, point) { self.down |= bit } else { self.down &= !bit }
    }
}
