//! What of it lies on the page.

use aim_ui::input::{KeyPress, Modifiers};
use aim_ui::prelude::*;
use ig_shell::kit::signs;
use ig_shell::{Cx, Page};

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
            ends: if signs::now().on { !self.grip } else { !ui.key_is_down() },
        };
        pages.view(ui, cx, around);
        self.news(cx);
        // Whoever sits has the machine before them, also when they come back from some other page: here
        // there would be no way to get up.
        if self.corner.mine.is_some() {
            cx.open(Page::Machine);
        }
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

    /// A key. True: it was for us.
    pub fn press(&mut self, press: &KeyPress, cx: &mut Cx) -> bool {
        let held = press.mods.intersects(Modifiers::CONTROL | Modifiers::META);
        press.down && !press.repeat && !held && self.key(press.code, cx)
    }
}
