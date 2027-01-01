//! What one has done: progress, the weekly challenge, the boards, ranked, somebody's card, and the
//! page after a match.

use aim_ui::prelude::*;
use ig_shell::{Cx, Page, Pages};

#[derive(Default)]
pub struct Career {}

impl Pages for Career {
    fn has(&self, _page: Page) -> bool {
        false
    }

    fn view(&mut self, _page: Page, _ui: &mut Ui, _cx: &mut Cx) {}
}
