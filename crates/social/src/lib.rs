//! Home, and everything about people: accounts, friends, ranked, boards, goals, mail.

use aim_ui::prelude::*;
use ig_shell::{Cx, Page, Pages};

#[derive(Default)]
pub struct Social {}

impl Pages for Social {
    fn has(&self, _page: Page) -> bool {
        false
    }

    fn view(&mut self, _page: Page, _ui: &mut Ui, _cx: &mut Cx) {}
}
