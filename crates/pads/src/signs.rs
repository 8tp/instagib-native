//! What a sign on the screen stands for, for every page that names a key. Like the web game's `padNow`
//! there is one of it, on the game thread: [`crate::Controllers::hear`] says once a frame how it stands,
//! and a page asks here instead of being handed a controller.

use std::cell::{Cell, RefCell};

use aim_ui::prelude::*;

use crate::glyphs::{self, Sign, Way};
use crate::kind::{Family, Model};
use crate::setup::{Binds, Button, Does};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    /// It was the last thing touched: signs are its buttons.
    pub on: bool,
    pub family: Family,
    pub model: Model,
    pub binds: Binds,
    /// In a match a key is something you do there, in a menu it is yes or no.
    pub plays: bool,
    /// Our keyboard is open: nothing else has signs.
    pub typing: bool,
}

/// What a key in a text stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// Something you do in a match: the button follows what they chose.
    Do(Does),
    Yes,
    No,
    LeftStick,
    RightStick,
    Enter,
    Esc,
    Space,
    Tab,
    /// 1 to 4: on the cross, left, up, right, down.
    Nth(u8),
    /// A letter that has no action: for as long as the sign is there, the button of this action presses it.
    Letter(Does),
}

impl What {
    /// What the key that is called so means wherever it is written.
    pub fn named(key: &str) -> Option<What> {
        Some(match key {
            "Enter" => What::Enter,
            "Esc" => What::Esc,
            "Space" => What::Space,
            "Tab" => What::Tab,
            "1" => What::Nth(1),
            "2" => What::Nth(2),
            "3" => What::Nth(3),
            "4" => What::Nth(4),
            _ => return None,
        })
    }
}

/// The keys that signs on the screen stand for right now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shown(u32);

const ENTER: u32 = 1 << 31;

impl Shown {
    pub fn nth(self, n: u8) -> bool {
        (1..=4).contains(&n) && self.0 & (1 << n) != 0
    }
    pub fn enter(self) -> bool {
        self.0 & ENTER != 0
    }
    pub fn letter(self, does: Does) -> bool {
        self.0 & (1 << (8 + does as u32)) != 0
    }
}

thread_local! {
    static NOW: RefCell<Now> = const {
        RefCell::new(Now {
            on: false,
            family: Family::Xbox,
            model: Model::Plain,
            binds: Binds::DEFAULT,
            plays: false,
            typing: false,
        })
    };
    /// Drawn in this frame, and in the one before: what one sees.
    static SHOWN: Cell<[Shown; 2]> = const { Cell::new([Shown(0); 2]) };
}

/// Once a frame.
pub(crate) fn set(now: Now) {
    NOW.set(now);
}

pub fn now() -> Now {
    NOW.with_borrow(|n| *n)
}

/// The signs of the last frame stand, and those of this one are collected. Before the pages are built.
pub fn begin() {
    if crate::place::begin() {
        let [_, collected] = SHOWN.get();
        SHOWN.set([collected, Shown(0)]);
    }
}

pub(crate) fn shown() -> Shown {
    SHOWN.get()[0]
}

impl Now {
    /// The button a sign shows. None: none does it, or no controller is in use.
    pub fn sign(&self, what: What) -> Option<Sign> {
        if !self.on {
            return None;
        }
        let does = match what {
            What::LeftStick => return Some(Sign::LeftStick),
            What::RightStick => return Some(Sign::RightStick),
            What::Yes | What::Space => return Some(Sign::Button(glyphs::yes(self.family))),
            What::No => return Some(Sign::Button(glyphs::no(self.family))),
            What::Nth(n) => {
                let cross = [Button::Left, Button::Up, Button::Right, Button::Down];
                let button = cross.get(usize::from(n).wrapping_sub(1)).filter(|_| self.plays)?;
                return Some(Sign::Button(*button));
            }
            What::Esc if !self.plays => return Some(Sign::Button(glyphs::no(self.family))),
            // The frame is on it, or its slab has a sign.
            What::Enter if !self.plays => return None,
            What::Esc => Does::Pause,
            What::Enter => Does::Inspect,
            What::Tab => Does::Scores,
            What::Do(does) | What::Letter(does) => does,
        };
        let own = self.binds.of(does).into_iter().flatten().next();
        let menu = || (self.binds.table()[Button::Menu as usize] == Some(Does::Pause)).then_some(Button::Menu);
        own.or_else(|| if does == Does::Pause { menu() } else { None }).map(Sign::Button)
    }
}

/// Whether a page shows a controller's button for this. What it stands for is pressed by that button as
/// long as the page says so, every frame.
pub fn shows(what: What) -> Option<Sign> {
    let sign = now().sign(what)?;
    let bit = match what {
        What::Nth(n) => 1 << n,
        What::Enter => ENTER,
        What::Letter(does) => 1 << (8 + does as u32),
        _ => 0,
    };
    SHOWN.set({
        let [seen, Shown(new)] = SHOWN.get();
        [seen, Shown(new | bit)]
    });
    Some(sign)
}

/// A button's sign in a box of `size`, where a key's name would stand. False: no controller is in use, or
/// none of its buttons does it, and the page writes the key.
#[track_caller]
pub fn sign(ui: &mut Ui, what: What, size: f32) -> bool {
    let Some(sign) = shows(what) else { return false };
    let now = now();
    button(ui, sign, (now.family, now.model), size, Way { edge: true, lit: false });
    true
}

/// In the place of a key. True: a controller is in use, and there stands its button, or nothing where none
/// does it.
#[track_caller]
pub fn instead(ui: &mut Ui, what: Option<What>, size: f32) -> bool {
    what.is_some_and(|what| sign(ui, what, size)) || now().on
}

/// Any button of any controller.
#[track_caller]
pub fn button(ui: &mut Ui, sign: Sign, whose: (Family, Model), size: f32, way: Way) {
    ui.canvas(block().size(size, size).rigid().inert(), |p, at| glyphs::paint(p, sign, whose, at.to_rect(), way));
}

const PAPER: Color = Color::hex(0xFBF0DC);

/// What there is to say about a controller, over everything: [`crate::Controllers::words`].
pub fn say(ui: &mut Ui, (words, large): (&str, bool)) {
    ui.float("controller says", Level::Toast, Place::Window, false, |ui| {
        let (size, up, pads) = if large { (38.0, 112.0, [26.0, 14.0, 16.0]) } else { (22.0, 34.0, [16.0, 9.0, 10.0]) };
        row().inset(0.0, Len::Auto, 0.0, up).justify(Justify::Center).show(ui, |ui| {
            let el = row().pads(pads[0], pads[1], pads[0], pads[2]).round(5.0).fill(glyphs::INK);
            el.enter(Transition::slide(0.0, 8.0, 160.0)).show(ui, |ui| {
                line(words, TextStyle::new(Face::Body, size, 800.0).line_height(1.0)).color(PAPER).show(ui);
            });
        });
    });
}
