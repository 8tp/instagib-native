//! What one owns and buys: the locker, the market, cases, the Top Shelf, trades.

use aim_ui::prelude::*;
use ig_shell::{Cx, Page, Pages};

#[derive(Default)]
pub struct Shop {}

impl Pages for Shop {
    fn has(&self, _page: Page) -> bool {
        false
    }

    fn view(&mut self, _page: Page, _ui: &mut Ui, _cx: &mut Cx) {}
}
