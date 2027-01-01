//! The Drive-in: who is there, what stands there, and what one does there.

use aim_ui::prelude::*;
use ig_shell::{Cx, Page, Pages};

#[derive(Default)]
pub struct Plaza {}

impl Pages for Plaza {
    fn has(&self, _page: Page) -> bool {
        false
    }

    fn view(&mut self, _page: Page, _ui: &mut Ui, _cx: &mut Cx) {}
}
