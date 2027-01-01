//! The Drive-in: who is there, what stands there, and what one does there. Half of it is a match, half
//! of it is a page, so there are two sides to it, and [`Plaza`] is a handle for both: clones of one are
//! the same Drive-in. One goes among the pages, the other stays with whoever draws the world.
//!
//! # As a page
//!
//! [`Page::Plaza`] is being there: the world fills the window, and what the Drive-in has to say lies over
//! it. Like in a match the mouse is caught and turns us, except while [`Plaza::points`] says that there
//! is something to click. [`Page::Machine`] belongs to the games; the Drive-in opens it once the server
//! has given us the seat, and opens [`Page::Plaza`] again when we have got up.
//!
//! - `heard` takes `joined` and everything that begins with `hub-`. `joined` is the way in: the gate, the
//!   phrases, how often we send where we are.
//! - `step` once a frame, whatever page is shown: a battle we are in goes on behind the pause menu.
//! - `key` gets every key while nothing of ours needs the mouse, before the match does, and tells whether
//!   it was ours. With a window open all of them go to the page, up as well as down: a button is held with
//!   Enter or Space for as long as that is down. A controller has no such keys: [`Plaza::grips`], once a frame.
//!   In the lot its signs say `What::Letter(Does::Inspect)` and `(Does::Center)` for [`Plaza::keys`], and
//!   `What::Nth` for the answers 1 and 2: whoever hears those presses the keys here.
//! - `view(Page::Plaza)` builds what lies over the world.
//! - [`Plaza::names`] builds the names over everybody. They belong to the world: under whatever page is
//!   open, and nothing else writes names there.
//! - [`Plaza::people`] builds who is there, in the place of the scores: on the key for those, and beside
//!   the pause menu. [`Plaza::reported`] then says whom the game's own question about reporting is for.
//!
//! What is to be said to the server goes out as `Ask::Say`. Nothing here is believed before the server
//! has said it, and nothing that moves things or coins is said twice: every yes carries the number of the
//! very offer that was on the page.
//!
//! # As a place
//!
//! - [`Plaza::taken`] with the player's keys, whenever those change: the Drive-in's own keep off them.
//! - [`Plaza::arrive`] once the map is loaded, with our own connection as the server calls it.
//! - [`Plaza::frame`] once a frame, after the line has been read and before anything is drawn. In goes
//!   where we and the others are ([`seam::Frame`]), out comes how all of it is drawn ([`seam::Drawn`]):
//!   the camera, whether we are in the picture, everybody's feet and pose, the residents, the name plates,
//!   and what stands in the lot. Its `wants` are to be done once, in their order: put us somewhere, end a
//!   taunt, shut the hall, a sound from a place.
//! - [`Plaza::holds`]: the keys for walking do nothing now, and neither does the gun's. One who presses
//!   them all the same tells [`Plaza::walks`]: after a handshake that ends it.
//! - [`Plaza::switch`] on the key for the other view: over the shoulder, and back.
//! - [`Plaza::lost`] once when the line is lost: what we did with somebody is over, and the lot stays as it
//!   was seen last. Go on with the frames; `joined` and [`Plaza::arrive`] begin it all anew.
//! - [`Plaza::leave`] when the place is left, by whatever way.
//!
//! Everything in [`seam`] is plain data: who draws the picture puts the people into it.
//!
//! # What stands in the lot
//!
//! With the feature `world` there is `world::World`, one beside the one `Drawn`. It has the films, the cars
//! and their signs, the machines' lights, sales and case battles in it, and tells `ig_render::plaza`:
//!
//! - `World::new` with the program's reader of files and its own way to dress somebody; `fetch` as soon as
//!   it is clear that we go there, `close` when we have left.
//! - `World::show` once a frame, after [`Plaza::frame`], when everybody is where they are drawn: who may
//!   stand in the light of the film goes in as well.
//! - `world::Poses`: the game draws us and the others itself, as in a match, and keeps one of these for
//!   each: it puts their figure into the pose that `Drawn` has for them. The robots who live there, and
//!   whoever has left in the middle of a battle, are drawn here.

pub mod battle;
pub mod cars;
pub mod corner;
pub mod folk;
pub mod guide;
pub mod here;
pub mod inside;
pub mod lot;
pub mod pages;
pub mod pose;
pub mod seam;
pub mod tables;
pub mod talk;
pub mod view;
pub mod wire;
pub mod words;
#[cfg(feature = "world")]
pub mod world;

use std::cell::{RefCell, RefMut};
use std::rc::Rc;

use aim_ui::input::{Code, KeyPress};
use aim_ui::prelude::*;
use ig_shell::{Cx, Page, Pages};
use ig_sim::Arena;
use serde_json::Value;

use inside::Inside;
use seam::{Drawn, Frame};

#[derive(Clone, Debug, Default)]
pub struct Plaza(Rc<RefCell<Inside>>);

impl Plaza {
    /// Everything it knows. Not to be kept: whoever holds it keeps the pages out.
    pub fn inside(&self) -> RefMut<'_, Inside> {
        self.0.borrow_mut()
    }

    pub fn arrive(&self, arena: &Arena, me: &str) {
        self.inside().arrive(arena, me);
    }

    pub fn lost(&self) {
        self.inside().lost();
    }

    pub fn leave(&self) {
        self.inside().leave();
    }

    pub fn taken(&self, used: &[Code]) {
        self.inside().taken(used);
    }

    pub fn frame(&self, frame: &Frame, drawn: &mut Drawn) {
        self.inside().frame(frame, drawn);
    }

    /// Once a frame, whether the controller's button that presses what one is on is down: one that is to be
    /// held counts for so long. Nobody says it: a controller can't hold anything.
    pub fn grips(&self, down: bool) {
        self.inside().grip = down;
    }

    /// The keys that ask somebody, sit down and park, and the one that asks for a battle.
    pub fn keys(&self) -> [Code; 2] {
        self.inside().keys()
    }

    /// The mouse is for something on the page.
    pub fn points(&self) -> bool {
        self.inside().points()
    }

    /// We stay where we are, whatever is pressed.
    pub fn holds(&self) -> bool {
        self.inside().holds()
    }

    /// A key for walking is down.
    pub fn walks(&self) {
        self.inside().walks();
    }

    /// The other view. True: it is that now.
    pub fn switch(&self) -> bool {
        self.inside().switch()
    }

    pub fn names(&self, ui: &mut Ui) {
        pages::tags::view(ui, &mut self.inside());
    }

    pub fn people(&self, ui: &mut Ui, cx: &mut Cx) {
        self.inside().people(ui, cx);
    }

    /// So many are there that the list lies over the row of keys: that one is not written then.
    pub fn full(&self) -> bool {
        pages::people::full(self.inside().talk.people.len())
    }

    /// Somebody of the list is to be reported: their connection. Told once.
    pub fn reported(&self) -> Option<String> {
        self.inside().reported()
    }
}

impl Pages for Plaza {
    fn has(&self, page: Page) -> bool {
        page == Page::Plaza
    }

    fn view(&mut self, _page: Page, ui: &mut Ui, cx: &mut Cx) {
        self.inside().view(ui, cx);
    }

    fn heard(&mut self, kind: &str, message: &Value, cx: &mut Cx) {
        if kind == "joined" || kind.starts_with("hub-") {
            self.inside().heard(kind, message, cx);
        }
    }

    fn key(&mut self, press: &KeyPress, cx: &mut Cx) -> bool {
        self.inside().press(press, cx)
    }

    fn step(&mut self, _dt: f32, cx: &mut Cx) {
        self.inside().step(cx);
    }
}
