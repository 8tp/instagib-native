//! What of it lies on the page.

use aim_ui::input::{KeyPress, Modifiers, NamedKey};
use aim_ui::prelude::*;
use ig_shell::Cx;
use ig_shell::kit::signs;

use super::Inside;
use crate::pages::{Around, People};
use crate::view::pair::Room;

impl Inside {
    /// Over the world, while we are there.
    pub fn view(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if !self.there() {
            return;
        }
        let Inside { pages, talk, battle, cars, corner, guide, here, .. } = self;
        let boxes = self.ground.as_ref().map_or(&[][..], |g| &g.lot.boxes);
        let around = Around {
            talk,
            battle,
            cars,
            corner,
            guide,
            here,
            signs: self.signs,
            facing: self.facing.at.as_ref().filter(|(_, bot)| !bot).map(|(id, _)| id.as_str()),
            seat: self.seat_near,
            spot: self.spot_near,
            hands: self.pair.spots(Room { boxes, aspect: self.aspect }),
            me: &self.me,
            playing: self.playing,
            keys: [self.ask_key.1, self.fight_key.1],
            ends: self.ends || (signs::now().on && !self.grip),
        };
        pages.view(ui, cx, around);
        self.news(cx);
    }

    /// Who is there: in the scores' place, and beside the pause menu.
    pub fn people(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if !self.there() {
            return;
        }
        let Inside { pages, talk, battle, corner, guide, here, me, .. } = self;
        pages.list.view(ui, cx, People { me, talk, battle, corner, guide, here });
        self.news(cx);
    }

    /// Whom the list wants to report. Asked once.
    pub fn reported(&mut self) -> Option<String> {
        self.pages.list.reported.take()
    }

    /// A key, down or up. True: it was for us.
    pub fn press(&mut self, press: &KeyPress, cx: &mut Cx) -> bool {
        if !press.down {
            // That ends holding a button.
            self.ends |= press.is(NamedKey::Enter) || press.letter(" ");
            return false;
        }
        let held = press.mods.intersects(Modifiers::CONTROL | Modifiers::META);
        !press.repeat && !held && self.key(press.code, cx)
    }
}
